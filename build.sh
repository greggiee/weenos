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
        dir=$cache/src/$name
        if [ ! -d "$dir" ]; then
            git clone -q "$repo" "$dir"
            git -C "$dir" checkout -q "$commit"
            git -C "$dir" apply "$here/patches/$name.patch"
            rm -f "$dir"/rust-toolchain{,.toml}
        fi
        box -w "/c/src/$name" -e "CARGO_TARGET_DIR=/c/target/$name" ween-builder cargo build --release $args
    done < patches/sources
    box -w /w/apps/ween -e CARGO_TARGET_DIR=/c/target/ween -e RUSTFLAGS=-Clink-arg=-fuse-ld=mold ween-builder cargo build --release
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
