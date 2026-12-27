#!/bin/bash
# Builds Ween OS without root: build.sh [apps] [art] [rpms] [base] [image] [iso]   (nothing = everything)
# Needs podman and about 40 GB of disk. Results land in out/.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
here=$PWD
cache=${WEEN_CACHE:-$HOME/.cache/ween-build}
key=${WEEN_KEY:-$HOME/.local/share/ween-signing}
version=$(sed -n 's/^%global ween //p' os/ween.spec)
rel=${REL:-$(git rev-list --count HEAD)}
umu=1.4.4
mkdir -p out "$cache"/{src,cargo,target}
[ $# -gt 0 ] || set -- apps art rpms image iso

box() { podman run --rm --security-opt label=disable -v "$here:/w" -v "$cache:/c" -w /w \
    -e CARGO_HOME=/c/cargo -e RUSTC_BOOTSTRAP=1 "$@" < /dev/null; }

podman image exists ween-builder || podman build -t ween-builder os/builder

apps() {
    while read -r name repo commit args; do
        # Keep the upstream checkout (which may contain edits) intact. A new
        # patch gets a fresh source directory even on a warm build machine.
        mirror=$cache/src/$name
        [ -d "$mirror/.git" ] || git clone -q "$repo" "$mirror"
        git -C "$mirror" cat-file -e "$commit^{commit}" 2>/dev/null || git -C "$mirror" fetch -q origin "$commit"
        patch=$here/patches/$name.patch
        revision=$name-$commit-$(git hash-object "$patch")
        mkdir -p "$cache/patched"
        dir=$cache/patched/$revision
        if [ ! -e "$dir/.applied" ]; then
            temp=$(mktemp -d "$cache/patched/build.XXXXXX")
            git clone -q --no-checkout --no-hardlinks "$mirror" "$temp"
            git -C "$temp" -c advice.detachedHead=false checkout -q "$commit"
            git -C "$temp" apply --whitespace=error "$patch"
            rm -f "$temp"/rust-toolchain{,.toml}
            touch "$temp/.applied"
            mv -T "$temp" "$dir"
        fi
        box -w "/c/patched/$revision" -e "CARGO_TARGET_DIR=/c/target/$name" ween-builder cargo build --locked --release $args
        ln -sfn "$revision" "$cache/patched/$name"
    done < patches/sources
    box -w /w/apps/ween -e CARGO_TARGET_DIR=/c/target/ween -e RUSTFLAGS=-Clink-arg=-fuse-ld=mold ween-builder cargo build --locked --release
}

art() {
    box -w /w/art ween-builder python3 draw.py out
    [ -e art/wallpapers/aurora.jpg ] || box -w /w/art ween-builder python3 wallpapers.py wallpapers ../apps/ween/thumbs
}

signing_key() {
    mkdir -p "$key" && chmod 700 "$key"
    [ -e "$key/public.asc" ] || podman run --rm --security-opt label=disable -v "$key:/k" ween-builder bash -c '
        export GNUPGHOME=/k
        gpg --batch --passphrase "" --quick-gen-key "Ween OS packages" rsa4096 sign never
        gpg --armor --export "Ween OS packages" > /k/public.asc' < /dev/null
}

rpms() {
    while read -r name repo commit args; do
        revision=$name-$commit-$(git hash-object "patches/$name.patch")
        if [ "$(readlink "$cache/patched/$name" || true)" != "$revision" ]; then
            echo "Rebuild $name with ./build.sh apps before packaging." >&2
            exit 1
        fi
    done < patches/sources
    signing_key
    if [ ! -e "$cache/umu-run" ]; then
        curl -fL "https://github.com/Open-Wine-Components/umu-launcher/releases/download/$umu/umu-launcher-$umu-zipapp.tar" \
            | tar -xO --wildcards '*umu-run' > "$cache/umu-run"
    fi
    if [ ! -d "$cache/prizma/prizma" ]; then
        mkdir -p "$cache/prizma"
        curl -fL https://github.com/greggiee/prizma/releases/latest/download/prizma-linux-x64.tar.xz | tar -xJ -C "$cache/prizma"
    fi
    if [ ! -e "$cache/prizma/version" ]; then
        curl -fsIL -o /dev/null -w '%{url_effective}' https://github.com/greggiee/prizma/releases/latest | sed 's|.*/v||' > "$cache/prizma/version"
    fi
    # the files around the patched programs come from Fedora's own packages
    [ -d "$cache/fedora" ] || box ween-builder dnf -y download --destdir /c/fedora 'cosmic-files-1.12.0*' 'cosmic-greeter-1.12.0*' 'xdg-desktop-portal-cosmic-1.12.0*'
    box -v "$key:/k" -e "REL=$rel" -e "VERSION=$version" ween-builder bash /w/os/rpms.sh
}

base() {
    podman build --security-opt label=disable --target base -t ween-base os < /dev/null
}

image() {
    podman image exists ween-base || base
    podman build --security-opt label=disable -f os/system.Containerfile --ignorefile os/ignore -t ween-live . < /dev/null
}

iso() {
    # the file system is made inside the user namespace, so every file keeps its owner and capabilities
    podman run --rm --security-opt label=disable -v "$here:/w" -v "$cache:/c" \
        --mount type=image,src=localhost/ween-live,dst=/system,rw=true -e "VERSION=$version" -e LEVEL -e KEEP_ROOT ween-builder bash /w/os/iso.sh < /dev/null
}

for step in "$@"; do echo "== $step"; "$step"; done
