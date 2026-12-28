//! Works out what a downloaded file is, and turns it into an app that can be started and removed.
//!
//! Everything is unpacked with bsdtar, which refuses paths that leave the folder. Nothing from
//! the file is run before the user presses Install.

use std::{
    ffi::OsStr,
    fs, io,
    io::Read,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    AppImage,
    /// An unpacked Linux program, whatever it came in.
    App,
    /// A Linux program that lies ready to start, with what it needs around it.
    Program,
    Rpm,
    Flatpak,
    Windows,
    Fonts,
    /// Icon or cursor themes.
    Icons,
    Source,
    /// Nothing to install, just files.
    Files,
}

#[derive(Clone, Debug)]
pub struct Found {
    pub file: PathBuf,
    pub kind: Kind,
    pub name: String,
    /// Where the contents were unpacked for a look, removed once installed.
    unpacked: Option<PathBuf>,
    /// What to start, relative to the unpacked folder.
    program: Option<PathBuf>,
    pub icon: Option<PathBuf>,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub struct Done {
    pub name: String,
    /// The desktop entry to start, or the folder to show.
    pub opens: Option<PathBuf>,
}

type Result<T> = std::result::Result<T, String>;

fn data() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::home().join(".local/share"))
}

fn apps() -> PathBuf {
    data().join("ween/apps")
}

fn entries() -> PathBuf {
    data().join("applications")
}

fn run(command: &mut Command) -> Result<String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("{name}: {err}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let text = String::from_utf8_lossy(&output.stderr);
    let last = text.lines().rev().find(|line| !line.trim().is_empty());
    Err(last.unwrap_or(&name).trim().to_string())
}

fn fail(err: io::Error) -> String {
    err.to_string()
}

fn head(path: &Path) -> Vec<u8> {
    let mut bytes = Vec::new();
    if let Ok(file) = fs::File::open(path) {
        let _ = file.take(4096).read_to_end(&mut bytes);
    }
    bytes
}

fn windows_header(path: &Path, bytes: &[u8]) -> bool {
    if has_ending(path, &["msi"]) {
        return bytes.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1");
    }
    has_ending(path, &["exe"]) && bytes.starts_with(b"MZ")
}

fn is_elf_program(path: &Path) -> bool {
    let bytes = head(path);
    // 2 is a plain executable, 3 a position independent one, which libraries are too
    bytes.starts_with(b"\x7fELF")
        && matches!(bytes.get(16), Some(2 | 3))
        && !path.file_name().is_some_and(|name| {
            let name = name.to_string_lossy();
            name.ends_with(".so") || name.contains(".so.")
        })
}

/// `some-app_1.2.3-linux-x64.tar.gz` is called `Some App`.
pub fn pretty_name(file: &Path) -> String {
    let full = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut stem = full.as_str();
    while let Some((rest, end)) = stem.rsplit_once('.') {
        let known = [
            "tar", "gz", "tgz", "xz", "txz", "bz2", "tbz", "zst", "tzst", "zip", "7z", "rar", "deb",
            "rpm", "appimage", "exe", "msi", "flatpak", "flatpakref", "run", "lz4",
        ];
        if !known.contains(&end.to_ascii_lowercase().as_str()) || rest.is_empty() {
            break;
        }
        stem = rest;
    }
    let noise = [
        "linux", "linux64", "x86", "64", "x64", "amd64", "x86_64", "win", "win64", "win32", "setup",
        "installer", "stable", "release", "portable", "gnu", "musl", "unknown", "glibc", "bin",
    ];
    let mut words = Vec::new();
    for word in stem.split(['-', '_', ' ', '+']).filter(|word| !word.is_empty()) {
        let lower = word.to_ascii_lowercase();
        let version = lower.strip_prefix('v').unwrap_or(&lower);
        if !words.is_empty()
            && (noise.contains(&lower.as_str()) || version.starts_with(|c: char| c.is_ascii_digit()))
        {
            break;
        }
        let mut letters = word.chars();
        words.push(match letters.next() {
            Some(first) => first.to_uppercase().chain(letters).collect::<String>(),
            None => continue,
        });
    }
    if words.is_empty() { stem.to_string() } else { words.join(" ") }
}

fn id_of(name: &str) -> String {
    let id: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let id = id.trim_matches('-').to_string();
    if id.is_empty() { "app".into() } else { id }
}

fn walk(folder: &Path, depth: usize, each: &mut dyn FnMut(&Path)) {
    let Ok(list) = fs::read_dir(folder) else { return };
    let mut list: Vec<_> = list.flatten().collect();
    list.sort_by_key(|entry| entry.file_name());
    for entry in list {
        // links are not followed, they may lead out of the folder
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() && depth > 0 {
            walk(&entry.path(), depth - 1, each);
        } else if kind.is_file() {
            each(&entry.path());
        }
    }
}

fn has_ending(path: &Path, endings: &[&str]) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ending| endings.contains(&ending.to_ascii_lowercase().as_str()))
}

fn scratch() -> Result<PathBuf> {
    // next to the apps, so that moving there is instant even for a huge game
    let folder = data().join("ween/unpacking").join(format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos())
    ));
    fs::create_dir_all(&folder).map_err(fail)?;
    Ok(folder)
}

fn unpack(file: &Path, into: &Path) -> Result<()> {
    fs::create_dir_all(into).map_err(fail)?;
    run(Command::new("bsdtar")
        .args(["--no-same-owner", "--no-xattrs", "-xf"])
        .arg(file)
        .arg("-C")
        .arg(into))
    .map(drop)
}

pub fn recognise(file: &Path) -> Result<Found> {
    let file = file.canonicalize().map_err(fail)?;
    let bytes = head(&file);
    let mut found = Found {
        name: pretty_name(&file),
        size: fs::metadata(&file).map_or(0, |meta| meta.len()),
        file: file.clone(),
        kind: Kind::Files,
        unpacked: None,
        program: None,
        icon: None,
    };
    if bytes.starts_with(b"\x7fELF") && bytes.get(8..10) == Some(b"AI") {
        found.kind = Kind::AppImage;
        look_into_appimage(&mut found);
    } else if bytes.starts_with(b"\xed\xab\xee\xdb") {
        found.kind = Kind::Rpm;
        if let Ok(name) = run(Command::new("rpm")
            .args(["-qp", "--nosignature", "--qf", "%{NAME}"])
            .arg(&file))
        {
            found.name = pretty_name(Path::new(name.trim()));
        }
    } else if has_ending(&file, &["flatpakref", "flatpak", "flatpakrepo"]) {
        found.kind = Kind::Flatpak;
    } else if has_ending(&file, &["exe", "msi"]) {
        if !windows_header(&file, &bytes) {
            return Err(crate::text::t("This Windows file is incomplete or invalid.").into());
        }
        found.kind = Kind::Windows;
    } else if has_ending(&file, &["ttf", "otf", "ttc"]) {
        found.kind = Kind::Fonts;
    } else if is_elf_program(&file) || bytes.starts_with(b"#!") {
        found.kind = Kind::Program;
        // bin/tool and share/icons belong together
        let near = file.parent().unwrap_or(Path::new("/"));
        let near = if near.ends_with("bin") { near.parent().unwrap_or(near) } else { near };
        if near != crate::home() && !near.ends_with("Downloads") {
            found.icon = find_icon(near, file.file_stem().and_then(OsStr::to_str));
        }
    } else {
        let folder = scratch()?;
        if let Err(err) = open_archive(&file, &folder) {
            let _ = fs::remove_dir_all(&folder);
            return Err(err);
        }
        found.unpacked = Some(folder);
        look_into_folder(&mut found)?;
    }
    Ok(found)
}

fn open_archive(file: &Path, folder: &Path) -> Result<()> {
    unpack(file, folder)?;
    // a .deb is an archive of archives
    let mut inner = None;
    if folder.join("debian-binary").exists() {
        walk(folder, 0, &mut |path| {
            if path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("data.tar")) {
                inner = Some(path.to_path_buf());
            }
        });
    }
    if let Some(inner) = inner {
        unpack(&inner, folder)?;
        let _ = fs::remove_file(inner);
    }
    Ok(())
}

/// The icon and the real name sit in the squashfs behind the runtime.
fn look_into_appimage(found: &mut Found) {
    let bytes = head(&found.file);
    let word = |at: usize, len: usize| {
        bytes.get(at..at + len).map(|b| b.iter().rev().fold(0u64, |sum, b| sum << 8 | *b as u64))
    };
    let (Some(table), Some(size), Some(count)) = (word(40, 8), word(58, 2), word(60, 2)) else {
        return;
    };
    let Ok(folder) = scratch() else { return };
    let inside = folder.join("inside");
    let _ = run(Command::new("unsquashfs")
        .args(["-q", "-n", "-no-xattrs", "-o", &(table + size * count).to_string(), "-d"])
        .arg(&inside)
        .arg(&found.file)
        .args(["*.desktop", "*.png", "*.svg", ".DirIcon", "usr/share/icons"]));
    if let Some(entry) = find_entry(&inside) {
        if let Some(name) = entry_value(&entry, "Name") {
            found.name = name;
        }
        found.icon = find_icon(&inside, entry_value(&entry, "Icon").as_deref());
    }
    found.unpacked = Some(folder);
}

fn find_entry(folder: &Path) -> Option<PathBuf> {
    let mut entry = None;
    walk(folder, 5, &mut |path| {
        if entry.is_none()
            && has_ending(path, &["desktop"])
            && entry_value(path, "Exec").is_some()
            && entry_value(path, "NoDisplay").as_deref() != Some("true")
        {
            entry = Some(path.to_path_buf());
        }
    });
    entry
}

fn entry_value(entry: &Path, key: &str) -> Option<String> {
    let text = fs::read_to_string(entry).ok()?;
    let main = text.split("\n[").next()?;
    main.lines()
        .find_map(|line| line.strip_prefix(key)?.trim_start().strip_prefix('='))
        .map(|value| value.trim().to_string())
}

fn find_icon(folder: &Path, name: Option<&str>) -> Option<PathBuf> {
    let wanted = name.map(|name| {
        let name = name.rsplit('/').next().unwrap_or(name);
        name.strip_suffix(".png").or(name.strip_suffix(".svg")).unwrap_or(name).to_lowercase()
    });
    let mut best: Option<(u64, PathBuf)> = None;
    walk(folder, 8, &mut |path| {
        if !has_ending(path, &["png", "svg"]) {
            return;
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
        let fits = match &wanted {
            Some(wanted) => stem == *wanted,
            None => ["icon", "logo", "app"].iter().any(|word| stem.contains(word)),
        };
        if fits {
            // a vector is as sharp as it gets, otherwise the largest picture
            let worth = if has_ending(path, &["svg"]) {
                u64::MAX
            } else {
                fs::metadata(path).map_or(0, |meta| meta.len())
            };
            if best.as_ref().is_none_or(|(old, _)| worth > *old) {
                best = Some((worth, path.to_path_buf()));
            }
        }
    });
    best.map(|(_, path)| path)
}

fn look_into_folder(found: &mut Found) -> Result<()> {
    let folder = found.unpacked.clone().unwrap();
    let (mut packed, mut exes, mut fonts, mut programs) = (vec![], vec![], 0, vec![]);
    let (mut themes, mut source, mut files) = (false, false, 0);
    walk(&folder, 6, &mut |path| {
        files += 1;
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let depth = path.strip_prefix(&folder).map_or(0, |path| path.components().count());
        let bytes = head(path);
        if bytes.starts_with(b"\x7fELF") && bytes.get(8..10) == Some(b"AI")
            || bytes.starts_with(b"\xed\xab\xee\xdb")
            || has_ending(path, &["deb", "flatpakref"])
        {
            packed.push(path.to_path_buf());
        } else if is_elf_program(path) {
            programs.push(path.to_path_buf());
        } else if windows_header(path, &bytes) && has_ending(path, &["exe"]) {
            exes.push(path.to_path_buf());
        }
        fonts += has_ending(path, &["ttf", "otf", "ttc"]) as usize;
        themes |= name == "index.theme";
        source |= depth <= 2
            && ["cargo.toml", "configure", "cmakelists.txt", "makefile", "meson.build", "setup.py",
                "package.json", "pyproject.toml", "go.mod"]
            .contains(&name.as_str());
    });

    // an installer that was only wrapped up
    if let [only] = &packed[..] {
        let inner = recognise(only)?;
        // the wrapped file has to outlive its folder
        let kept = scratch()?.join(only.file_name().unwrap_or_default());
        fs::rename(only, &kept).map_err(fail)?;
        let _ = fs::remove_dir_all(&folder);
        *found = Found { file: kept, size: found.size, ..inner };
        return Ok(());
    }

    let entry = find_entry(&folder);
    if let Some(entry) = &entry {
        if let Some(name) = entry_value(entry, "Name") {
            found.name = name;
        }
        let wanted = entry_value(entry, "Exec").and_then(|exec| {
            let first = exec.split_whitespace().next()?.trim_matches('"').to_string();
            Some(first.rsplit('/').next()?.to_string())
        });
        found.icon = find_icon(&folder, entry_value(entry, "Icon").as_deref());
        found.program = wanted.and_then(|wanted| find_program(&folder, &wanted));
    }
    if found.program.is_none() {
        let hint = id_of(&found.name).replace('-', "");
        found.program = pick_program(&folder, &programs, &hint)
            .or_else(|| find_program(&folder, &hint))
            .or_else(|| find_program(&folder, &format!("{hint}.sh")))
            .or_else(|| find_program(&folder, "start.sh"))
            .or_else(|| find_program(&folder, "run.sh"));
    }
    let own = found.program.as_deref().and_then(Path::file_stem).and_then(OsStr::to_str);
    found.icon = found.icon.take().or_else(|| find_icon(&folder, own)).or_else(|| find_icon(&folder, None));
    found.kind = if themes && programs.is_empty() {
        Kind::Icons
    } else if source && entry.is_none() && programs.is_empty() && exes.is_empty() {
        Kind::Source
    } else if found.program.is_some()
        && (!programs.is_empty() || entry.is_some() || exes.is_empty())
    {
        Kind::App
    } else if !exes.is_empty() {
        let hint = id_of(&found.name).replace('-', "");
        found.program = pick_program(&folder, &exes, &hint);
        Kind::Windows
    } else if fonts > 0 && fonts * 3 >= files {
        Kind::Fonts
    } else {
        Kind::Files
    };
    Ok(())
}

fn find_program(folder: &Path, name: &str) -> Option<PathBuf> {
    let mut hit = None;
    walk(folder, 6, &mut |path| {
        let same = path.file_name().is_some_and(|file| file.eq_ignore_ascii_case(name));
        if hit.is_none() && same && (is_elf_program(path) || head(path).starts_with(b"#!")) {
            hit = path.strip_prefix(folder).ok().map(Path::to_path_buf);
        }
    });
    hit
}

/// The program named like the app, near the top, and big.
fn pick_program(folder: &Path, programs: &[PathBuf], hint: &str) -> Option<PathBuf> {
    let helper = [
        "crashpad", "helper", "sandbox", "unins", "crash", "vcredist", "vc_redist", "dxsetup",
        "updater", "7z", "redist",
    ];
    programs
        .iter()
        .max_by_key(|path| {
            let inside = path.strip_prefix(folder).unwrap_or(path);
            let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            let plain: String = stem.chars().filter(char::is_ascii_alphanumeric).collect();
            let mut worth = -(inside.components().count() as i64) * 10;
            if plain == hint {
                worth += 100;
            } else if plain.len() > 2 && (plain.contains(hint) || hint.contains(&plain)) {
                worth += 50;
            }
            if helper.iter().any(|word| stem.contains(word)) {
                worth -= 200;
            }
            (worth, fs::metadata(path).map_or(0, |meta| meta.len()))
        })
        .and_then(|path| path.strip_prefix(folder).ok())
        .map(Path::to_path_buf)
}

pub fn forget(found: &Found) {
    if let Some(folder) = &found.unpacked {
        let _ = fs::remove_dir_all(folder);
    }
    if let Some(folder) = found.file.parent().filter(|path| path.starts_with(data().join("ween/unpacking"))) {
        let _ = fs::remove_dir_all(folder);
    }
}

pub fn install(found: &Found) -> Result<Done> {
    install_with(found, Engine::Wine)
}

pub fn install_with(found: &Found, engine: Engine) -> Result<Done> {
    let done = |opens| {
        Ok(Done {
            name: found.name.clone(),
            opens,
        })
    };
    let id = id_of(&found.name);
    let result = match found.kind {
        Kind::Rpm => run(Command::new("pkexec").args(["dnf", "-y", "install"]).arg(&found.file))
            .and_then(|_| done(None)),
        Kind::Flatpak => {
            let from = if has_ending(&found.file, &["flatpakref"]) { "--from" } else { "--bundle" };
            run(Command::new("flatpak")
                .args(["install", "--user", "-y", "--noninteractive", from])
                .arg(&found.file))
            .and_then(|_| done(None))
        }
        Kind::AppImage => {
            let folder = fresh_app(&id)?;
            let program = folder.join(format!("{id}.AppImage"));
            fs::copy(&found.file, &program).map_err(fail)?;
            make_runnable(&program)?;
            let icon = keep_icon(found, &folder);
            write_entry(&id, &found.name, &quote(&program), &folder, icon.as_deref())
                .and_then(|entry| done(Some(entry)))
        }
        Kind::App => {
            let folder = fresh_app(&id)?;
            let unpacked = found.unpacked.as_ref().ok_or("nothing unpacked")?;
            fs::remove_dir(&folder).map_err(fail)?;
            fs::rename(unpacked, &folder).map_err(fail)?;
            let program = folder.join(found.program.as_ref().ok_or("no program")?);
            make_runnable(&program)?;
            let icon = found
                .icon
                .as_ref()
                .and_then(|icon| icon.strip_prefix(unpacked).ok())
                .map(|icon| folder.join(icon));
            write_entry(&id, &found.name, &quote(&program), &folder, icon.as_deref())
                .and_then(|entry| done(Some(entry)))
        }
        Kind::Program => pin(found).and_then(|entry| done(Some(entry))),
        Kind::Windows => install_windows(found, &id, engine).and_then(done),
        Kind::Fonts => {
            let folder = data().join("fonts").join(&id);
            fs::create_dir_all(&folder).map_err(fail)?;
            let mut copied = Ok(());
            let mut copy = |path: &Path| {
                if has_ending(path, &["ttf", "otf", "ttc"]) {
                    let to = folder.join(path.file_name().unwrap_or_default());
                    if let Err(err) = fs::copy(path, to) {
                        copied = Err(fail(err));
                    }
                }
            };
            match &found.unpacked {
                Some(unpacked) => walk(unpacked, 6, &mut copy),
                None => copy(&found.file),
            }
            let _ = run(&mut Command::new("fc-cache"));
            copied.and_then(|_| done(Some(folder)))
        }
        Kind::Icons => {
            let unpacked = found.unpacked.as_ref().ok_or("nothing unpacked")?;
            let mut themes = Vec::new();
            walk(unpacked, 3, &mut |path| {
                if path.file_name() == Some(OsStr::new("index.theme")) {
                    themes.extend(path.parent().map(Path::to_path_buf));
                }
            });
            for theme in themes {
                let name = if theme == *unpacked { OsStr::new(&id) } else { theme.file_name().unwrap() };
                let to = data().join("icons").join(name);
                fs::create_dir_all(to.parent().unwrap()).map_err(fail)?;
                if to.exists() {
                    fs::remove_dir_all(&to).map_err(fail)?;
                }
                fs::rename(&theme, &to).map_err(fail)?;
                if theme == *unpacked {
                    break;
                }
            }
            done(None)
        }
        Kind::Source | Kind::Files => {
            // next to the download, under a name that is still free
            let unpacked = found.unpacked.as_ref().ok_or("nothing unpacked")?;
            let near = found.file.parent().unwrap_or(Path::new("/"));
            let mut to = near.join(&found.name);
            let mut number = 2;
            while to.exists() {
                to = near.join(format!("{} {number}", found.name));
                number += 1;
            }
            run(Command::new("mv").arg("-T").arg(unpacked).arg(&to))?;
            done(Some(to))
        }
    };
    if result.is_ok() {
        forget(found);
        let _ = run(Command::new("update-desktop-database").arg(entries()));
    }
    result
}

/// An empty folder for the app; a previous version steps aside.
fn fresh_app(id: &str) -> Result<PathBuf> {
    let folder = apps().join(id);
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(fail)?;
    }
    fs::create_dir_all(&folder).map_err(fail)?;
    Ok(folder)
}

fn make_runnable(program: &Path) -> Result<()> {
    let mut rights = fs::metadata(program).map_err(fail)?.permissions();
    rights.set_mode(rights.mode() | 0o755);
    fs::set_permissions(program, rights).map_err(fail)
}

fn keep_icon(found: &Found, folder: &Path) -> Option<PathBuf> {
    let icon = found.icon.as_ref()?;
    let to = folder.join("icon").with_extension(icon.extension()?);
    fs::copy(icon, &to).ok()?;
    Some(to)
}

/// Quotes a path for the Exec line of a desktop entry.
fn quote(path: &Path) -> String {
    let mut text = String::from("\"");
    for c in path.to_string_lossy().chars() {
        match c {
            '"' | '`' | '$' => text.extend(["\\\\", &c.to_string()]),
            '\\' => text.push_str("\\\\\\\\"),
            '%' => text.push_str("%%"),
            '\n' | '\r' => {}
            c => text.push(c),
        }
    }
    text.push('"');
    text
}

fn write_entry(id: &str, name: &str, exec: &str, path: &Path, icon: Option<&Path>) -> Result<PathBuf> {
    let icon = icon.map_or("application-x-executable".into(), |icon| icon.to_string_lossy().into_owned());
    let line = |text: &str| text.replace(['\n', '\r'], " ");
    if exec.contains(['\n', '\r']) || path.as_os_str().as_encoded_bytes().iter().any(|c| matches!(c, b'\r' | b'\n')) {
        return Err("Invalid application path".into());
    }
    let urls = if exec.starts_with("ween run ") || exec.starts_with("ween wine ") { "" } else { " %U" };
    let entry = entries().join(format!("ween-{id}.desktop"));
    fs::create_dir_all(entries()).map_err(fail)?;
    fs::write(
        &entry,
        format!(
            "[Desktop Entry]\nType=Application\nName={}\nExec={exec}{urls}\nPath={}\nIcon={}\n\
             Categories=Utility;\nX-Ween-Installed={id}\n",
            line(name),
            line(&path.to_string_lossy()),
            line(&icon),
        ),
    )
    .map_err(fail)?;
    Ok(entry)
}

// ---------------------------------------------------------------- Windows programs

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Engine {
    #[default]
    Wine,
    Proton,
}

impl Engine {
    fn prefix(self) -> PathBuf {
        // Keep 1.1 games and their saves in the original Proton prefix.
        data().join(match self {
            Self::Wine => "ween/wine",
            Self::Proton => "ween/windows",
        })
    }

    fn command(self, target: &Path) -> Command {
        let mut cmd = Command::new(match self {
            Self::Wine => "wine",
            Self::Proton => "umu-run",
        });
        crate::system::apart(&mut cmd)
            .env("WINEPREFIX", self.prefix())
            .env_remove("WINEARCH")
            .stdin(Stdio::null());
        if let Some(folder) = target.parent() {
            cmd.current_dir(folder);
        }
        match self {
            Self::Wine => {
                // Ween imports Start Menu links itself; avoid duplicate menu entries.
                cmd.env("WINEDLLOVERRIDES", "winemenubuilder.exe=d");
            }
            Self::Proton => {
                cmd.env("GAMEID", "0").env("PROTONPATH", "UMU-Latest");
            }
        }
        if has_ending(target, &["msi"]) {
            cmd.args(["msiexec.exe", "/i"]);
        } else if has_ending(target, &["lnk"]) {
            cmd.args(["start.exe", "/wait", "/unix"]);
        }
        cmd.arg(target);
        cmd
    }

    pub fn run(self, file: &Path) -> Result<()> {
        let file = file.canonicalize().map_err(fail)?;
        if !file.is_file() || !has_ending(&file, &["exe", "msi", "lnk"]) {
            return Err(format!("{}: EXE, MSI, LNK", file.display()));
        }
        fs::create_dir_all(self.prefix()).map_err(fail)?;
        // A game can log for hours. Don't collect all output in the Center's memory.
        let mut command = self.command(&file);
        let name = command.get_program().to_string_lossy().into_owned();
        let status = command.status().map_err(|err| format!("{name}: {err}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("{name} · {} · {status}", file.file_name().unwrap_or_default().to_string_lossy()))
        }
    }

    fn exec(self, file: &Path) -> String {
        let verb = if self == Self::Wine { "wine" } else { "run" };
        format!("ween {verb} {}", quote(file))
    }

    fn shortcuts(self) -> Vec<PathBuf> {
        let mut list = Vec::new();
        let drive = self.prefix().join("drive_c");
        let mut collect = |path: &Path| {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            if has_ending(path, &["lnk"]) && !name.contains("uninstall") && !name.starts_with("unins") {
                list.push(path.to_path_buf());
            }
        };
        walk(&drive.join("ProgramData/Microsoft/Windows/Start Menu"), 8, &mut collect);
        if let Ok(users) = fs::read_dir(drive.join("users")) {
            for user in users.flatten().filter(|u| u.file_type().is_ok_and(|t| t.is_dir())) {
                for place in ["AppData/Roaming/Microsoft/Windows/Start Menu", "Desktop"] {
                    let dir = user.path().join(place);
                    if dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                        walk(&dir, 8, &mut collect);
                    }
                }
            }
        }
        list
    }
}

impl Found {
    pub fn direct_exe(&self) -> bool {
        self.kind == Kind::Windows && self.unpacked.is_none() && has_ending(&self.file, &["exe"])
    }
}

/// The program stays where it is, only the menu learns about it.
fn pin(found: &Found) -> Result<PathBuf> {
    make_runnable(&found.file)?;
    trust(&found.file)?;
    let folder = found.file.parent().unwrap_or(Path::new("/"));
    let id = format!("program-{}-{:x}", id_of(&found.name), number_of(&found.file));
    write_entry(&id, &found.name, &quote(&found.file), folder, found.icon.as_deref())
}

/// How this very file looks; another one under the same name asks again.
fn mark_of(file: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::metadata(file).ok()?;
    let path = file.to_str().filter(|path| !path.contains(['\n', '\t']))?;
    Some(format!("{path}\t{}\t{}\t{}", meta.len(), meta.mtime(), meta.ino()))
}

fn trust(file: &Path) -> Result<()> {
    let Some(mark) = mark_of(file) else { return Ok(()) };
    let path = mark.split('\t').next().unwrap_or_default();
    let old = crate::look::remembered("programs").unwrap_or_default();
    let others = old.lines().filter(|line| line.split('\t').next() != Some(path));
    let all: Vec<&str> = others.chain([mark.as_str()]).collect();
    crate::look::remember("programs", &all.join("\n")).map_err(fail)
}

/// Whether the user has started this program before and nobody has touched it since.
pub fn trusted(file: &Path) -> bool {
    let Ok(file) = file.canonicalize() else { return false };
    let known = crate::look::remembered("programs").unwrap_or_default();
    mark_of(&file).is_some_and(|mark| known.lines().any(|line| line == mark))
}

/// Starts a Linux program where it lies. One that gives up at once says why.
pub fn start(file: &Path, terminal: bool) -> Result<()> {
    let file = file.canonicalize().map_err(fail)?;
    make_runnable(&file)?;
    trust(&file)?;
    let folder = file.parent().unwrap_or(Path::new("/"));
    let mut command = Command::new("setsid");
    command.current_dir(folder).stdin(Stdio::null()).stdout(Stdio::null());
    if terminal {
        // the shell keeps the window until the text is read
        command.args(["cosmic-term", "--", "sh", "-c", "\"$0\"; echo; read -r _"]).arg(&file);
        return command.stderr(Stdio::null()).spawn().map(drop).map_err(fail);
    }
    let said = scratch()?.join("said");
    command.arg(&file).stderr(fs::File::create(&said).map_err(fail)?);
    let mut child = command.spawn().map_err(fail)?;
    let mut result = Ok(());
    for _ in 0..25 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if let Some(status) = child.try_wait().map_err(fail)? {
            if !status.success() {
                let text = fs::read_to_string(&said).unwrap_or_default();
                let line = text.lines().rev().find(|line| !line.trim().is_empty()).map(str::to_string);
                result = Err(line.unwrap_or_else(|| status.to_string()));
            }
            break;
        }
    }
    // it goes on writing into the file nobody sees any more
    let _ = fs::remove_dir_all(said.parent().unwrap_or(&said));
    result
}

fn number_of(path: &Path) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    path.hash(&mut hash);
    hash.finish()
}

/// Portable programs often need DLLs next to the executable. Leave the whole
/// directory in place and create a launcher without running an installer.
pub fn pin_windows(found: &Found, engine: Engine) -> Result<Done> {
    if !found.direct_exe() || !found.file.is_file() {
        return Err(format!("{}: EXE", found.file.display()));
    }
    let folder = found.file.parent().ok_or("EXE")?;
    let id = windows_id(&found.name, &found.file, engine);
    let entry = write_entry(&id, &found.name, &engine.exec(&found.file), folder, None)?;
    Ok(Done { name: found.name.clone(), opens: Some(entry) })
}

fn windows_id(name: &str, path: &Path, engine: Engine) -> String {
    let engine = if engine == Engine::Wine { "wine" } else { "proton" };
    format!("link-{engine}-{}-{:x}", id_of(name), number_of(path))
}

fn install_windows(found: &Found, id: &str, engine: Engine) -> Result<Option<PathBuf>> {
    if let (Some(unpacked), Some(program)) = (&found.unpacked, &found.program) {
        let folder = fresh_app(id)?;
        fs::remove_dir(&folder).map_err(fail)?;
        fs::rename(unpacked, &folder).map_err(fail)?;
        let exec = engine.exec(&folder.join(program));
        return write_entry(id, &found.name, &exec, &folder, None).map(Some);
    }
    let before = engine.shortcuts();
    engine.run(&found.file)?;
    let mut first = None;
    for link in engine.shortcuts().into_iter().filter(|link| !before.contains(link)) {
        let name = link.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let id = windows_id(&name, &link, engine);
        let entry = write_entry(&id, &name, &engine.exec(&link), &engine.prefix(), None)?;
        first.get_or_insert(entry);
    }
    Ok(first)
}

// ---------------------------------------------------------------- what is installed

#[derive(Clone, Debug)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub icon: Option<PathBuf>,
    pub entry: PathBuf,
}

pub fn installed() -> Vec<Installed> {
    let mut list = Vec::new();
    walk(&entries(), 0, &mut |entry| {
        if let Some(id) = entry_value(entry, "X-Ween-Installed") {
            list.push(Installed {
                id,
                name: entry_value(entry, "Name").unwrap_or_default(),
                icon: entry_value(entry, "Icon").map(PathBuf::from).filter(|icon| icon.is_absolute()),
                entry: entry.to_path_buf(),
            });
        }
    });
    list
}

pub fn remove(app: &Installed) -> Result<()> {
    // the id comes from a file anyone could have edited
    if app.id != id_of(&app.id) {
        return Err(format!("{}: ?", app.id));
    }
    let folder = apps().join(&app.id);
    if folder.exists() {
        fs::remove_dir_all(folder).map_err(fail)?;
    }
    fs::remove_file(&app.entry).map_err(fail)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn elf(kind: u8, len: usize) -> Vec<u8> {
        let mut bytes = vec![0; len.max(64)];
        bytes[..4].copy_from_slice(b"\x7fELF");
        bytes[16] = kind;
        bytes
    }

    #[test]
    fn windows_headers_and_arguments() {
        let exe = Path::new("/My games/50% $ fun/game.EXE");
        let msi = Path::new("/My apps/test.MSI");
        let link = Path::new("/Game folder/test.lnk");
        assert!(windows_header(exe, b"MZ.."));
        assert!(!windows_header(exe, b"<html>not an app</html>"));
        assert!(!windows_header(Path::new("x.dll"), b"MZ.."));
        assert!(!windows_header(msi, b"wrong"));
        assert!(windows_header(msi, b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"));
        assert_ne!(windows_id("Game", exe, Engine::Wine), windows_id("Game", link, Engine::Wine));
        assert_ne!(windows_id("Game", exe, Engine::Wine), windows_id("Game", exe, Engine::Proton));
    }

    #[test]
    fn names() {
        for (file, name) in [
            ("some-app_1.2.3-linux-x64.tar.gz", "Some App"),
            ("Obsidian-1.8.AppImage", "Obsidian"),
            ("blender-5.0-linux-x64.tar.xz", "Blender"),
            ("7zip.zip", "7zip"),
            ("SetupGame.exe", "SetupGame"),
        ] {
            assert_eq!(pretty_name(Path::new(file)), name);
        }
        assert_eq!(quote(Path::new("/a b/$x%")), "\"/a b/\\\\$x%%\"");
    }

    #[test]
    fn archives_are_recognised_installed_and_removed() {
        let root = std::env::temp_dir().join(format!("ween-install-{}", std::process::id()));
        // SAFETY: no other test reads XDG_DATA_HOME
        unsafe { std::env::set_var("XDG_DATA_HOME", root.join("data")) };
        let pack = |name: &str, files: &[(&str, Vec<u8>)]| {
            let folder = root.join(format!("{name}.src"));
            for (path, bytes) in files {
                let path = folder.join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, bytes).unwrap();
            }
            let file = root.join(name);
            run(Command::new("bsdtar").arg("-acf").arg(&file).arg("-C").arg(&folder).arg(".")).unwrap();
            recognise(&file).unwrap()
        };

        let app = pack(
            "cool-app-2.1-linux-x64.tar.gz",
            &[
                ("cool-app/cool-app", elf(3, 900)),
                ("cool-app/chrome-sandbox", elf(3, 5000)),
                ("cool-app/lib/libbig.so.1", elf(3, 9000)),
                ("cool-app/icon.png", vec![1; 10]),
            ],
        );
        assert_eq!((app.kind, app.name.as_str()), (Kind::App, "Cool App"));
        assert_eq!(app.program.as_deref(), Some(Path::new("cool-app/cool-app")));
        let done = install(&app).unwrap();
        let entry = fs::read_to_string(done.opens.unwrap()).unwrap();
        assert!(entry.contains("Name=Cool App") && entry.contains("icon.png"));
        let list = installed();
        assert_eq!(list.len(), 1);
        assert!(apps().join("cool-app/cool-app/cool-app").exists());
        remove(&list[0]).unwrap();
        assert!(installed().is_empty() && !apps().join("cool-app").exists());

        assert_eq!(pack("src.tar.xz", &[("p/Cargo.toml", vec![]), ("p/a.rs", vec![])]).kind, Kind::Source);
        assert_eq!(pack("letters.zip", &[("a.ttf", vec![1])]).kind, Kind::Fonts);
        assert_eq!(pack("cur.tar.gz", &[("Cur/index.theme", vec![1])]).kind, Kind::Icons);
        assert_eq!(pack("game.zip", &[("Game/game.exe", b"MZ..".to_vec())]).kind, Kind::Windows);
        let script = pack("tool-1.2.tgz", &[("tool/bin/tool", b"#!/bin/sh".to_vec()), ("tool/a.jar", vec![1]), ("tool/tool.png", vec![1])]);
        assert!(script.icon.is_some_and(|icon| icon.ends_with("tool/tool.png")));
        assert_eq!((script.kind, script.program), (Kind::App, Some("tool/bin/tool".into())));
        let both = [("g/start.sh", b"#!/bin/sh".to_vec()), ("g/g.exe", b"MZ..".to_vec())];
        assert_eq!(pack("both.zip", &both).kind, Kind::Windows);
        assert_eq!(pack("photos.zip", &[("a.jpg", vec![1])]).kind, Kind::Files);
        let tool = root.join("tool");
        fs::write(&tool, b"#!/bin/sh\necho no luck >&2; exit 3").unwrap();
        let found = recognise(&tool).unwrap();
        assert!(found.kind == Kind::Program && !trusted(&tool));
        assert_eq!(start(&tool, false), Err("no luck".into()));
        assert!(trusted(&tool));
        fs::write(&tool, b"#!/bin/sh\nexit 0 # another one").unwrap();
        assert!(!trusted(&tool));
        assert_eq!(start(&tool, false), Ok(()));
        let entry = install(&found).unwrap().opens.unwrap();
        assert!(fs::read_to_string(&entry).unwrap().contains(&format!("Exec=\"{}\"", tool.display())) && tool.exists());
        remove(installed().iter().find(|app| app.entry == entry).unwrap()).unwrap();
        let exe = root.join("Portable demo 50%.EXE");
        fs::write(&exe, b"MZ..").unwrap();
        let demo = recognise(&exe).unwrap();
        assert!(demo.direct_exe());
        for (engine, command, verb) in [(Engine::Wine, "wine", "wine"), (Engine::Proton, "umu-run", "run")] {
            let cmd = engine.command(&exe);
            assert_eq!(cmd.get_program(), command);
            assert_eq!(cmd.get_args().collect::<Vec<_>>(), vec![exe.as_os_str()]);
            assert_eq!(cmd.get_current_dir(), Some(root.as_path()));
            let link = root.join("My App.lnk");
            let args = |file: &Path| engine.command(file).get_args().map(|arg| arg.to_owned()).collect::<Vec<_>>();
            assert_eq!(args(&link)[..3], ["start.exe", "/wait", "/unix"]);
            assert_eq!(args(&root.join("Setup.MSI"))[..2], ["msiexec.exe", "/i"]);
            let entry = pin_windows(&demo, engine).unwrap().opens.unwrap();
            let text = fs::read_to_string(&entry).unwrap();
            assert!(text.contains(&format!("Exec=ween {verb} ")) && text.contains("50%%.EXE"));
            run(Command::new("desktop-file-validate").arg(entry)).unwrap();
            remove(&installed()[0]).unwrap();
            assert!(exe.is_file() && installed().is_empty());
        }
        assert_ne!(Engine::Wine.prefix(), Engine::Proton.prefix());
        assert!(Engine::Proton.prefix().ends_with("ween/windows"));
        let start = Engine::Wine.prefix().join("drive_c/users/user/AppData/Roaming/Microsoft/Windows/Start Menu");
        fs::create_dir_all(&start).unwrap();
        fs::write(start.join("App.LNK"), b"").unwrap();
        fs::write(start.join("Uninstall App.lnk"), b"").unwrap();
        assert_eq!(Engine::Wine.shortcuts(), vec![start.join("App.LNK")]);
        assert!(Engine::Proton.shortcuts().is_empty());
        fs::remove_dir_all(root).unwrap();
    }
}
