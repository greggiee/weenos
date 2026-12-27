//! Store the photo where COSMIC's greeter and lock screen look for it.
//! AccountsService validates the caller, owns the copy and notifies other desktops.
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, imageops::FilterType};
use std::{
    fs::{self, File},
    io::{Cursor, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const SIZE: u32 = 256;
const MAX_INPUT: u64 = 24 * 1024 * 1024;

fn portrait(data: Vec<u8>) -> Result<image::RgbaImage> {
    if data.len() as u64 > MAX_INPUT {
        return Err("24 MiB maximum".into());
    }
    let mut reader = ImageReader::new(Cursor::new(data)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let orientation = decoder.orientation()?;
    let (w,h) = decoder.dimensions();
    let side = w.min(h);
    if side == 0 || decoder.total_bytes() > 144 * 1024 * 1024 {
        return Err("Image too large or empty".into());
    }
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    let mut icon = image.crop_imm((image.width()-side)/2, (image.height()-side)/2, side, side)
        .resize_exact(SIZE, SIZE, FilterType::Lanczos3).into_rgba8();
    let r = SIZE as f32 * 0.5;
    for (x,y,pixel) in icon.enumerate_pixels_mut() {
        let d = (x as f32 + 0.5 - r).hypot(y as f32 + 0.5 - r);
        pixel[3] = (pixel[3] as f32 * (r + 0.5 - d).clamp(0.0,1.0)).round() as u8;
    }
    Ok(icon)
}

pub fn preview() -> Option<cosmic::widget::image::Handle> {
    let output = Command::new("/usr/bin/id").arg("-un").output().ok()?;
    let name = std::str::from_utf8(&output.stdout).ok()?.trim();
    if !output.status.success() || name.contains('/') || name.is_empty() {return None;}
    let path = Path::new("/var/lib/AccountsService/icons").join(name);
    let data = fs::read(path).ok()?;
    Some(cosmic::widget::image::Handle::from_bytes(data))
}

pub fn set(path: Option<PathBuf>) -> Result<()> {
    let uid = fs::metadata("/proc/self")?.uid();
    let file = crate::home().join(format!(".ween-avatar-{}.png", std::process::id()));
    let mut data = Vec::new();
    if let Some(path) = &path {
        if !path.is_file() {return Err("PNG / JPEG / WebP".into());}
        File::open(path)?.take(MAX_INPUT+1).read_to_end(&mut data)?;
        let icon = portrait(data)?;
        let mut out = File::options().create_new(true).write(true).mode(0o600).open(&file)?;
        if let Err(e) = icon.write_to(&mut out, ImageFormat::Png) {
            let _ = fs::remove_file(&file);
            return Err(e.into());
        }
    }
    let result = Command::new("/usr/bin/busctl")
        .args(["--system", "--allow-interactive-authorization=yes", "call", "org.freedesktop.Accounts",
            &format!("/org/freedesktop/Accounts/User{uid}"), "org.freedesktop.Accounts.User", "SetIconFile", "s"])
        .arg(if path.is_some() { file.as_path() } else { Path::new("") })
        .output();
    if path.is_some() { let _ = fs::remove_file(&file); }
    let output = result?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned().into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crop_is_centred_and_has_round_transparent_corners() {
        for (w,h) in [(90,30), (30,90)] {
            let img = image::RgbImage::from_fn(w,h,|x,y| image::Rgb(if (x/30,y/30)==(w/60,h/60) {[20,40,60]} else {[220,0,0]}));
            let mut buf = Cursor::new(Vec::new());
            img.write_to(&mut buf,ImageFormat::Png).unwrap();
            let avatar = portrait(buf.into_inner()).unwrap();
            assert_eq!(avatar.dimensions(),(256,256));
            assert_eq!(avatar[(0,0)][3],0);
            assert_eq!(avatar[(20,128)].0,[20,40,60,255]);
            assert_eq!(avatar[(128,222)].0,[20,40,60,255]);
        }
        assert!(portrait(vec![0;30]).is_err());
        assert!(portrait(vec![0;MAX_INPUT as usize+1]).is_err());
    }
}
