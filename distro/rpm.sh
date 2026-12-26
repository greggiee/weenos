#!/usr/bin/env bash
# Build as a normal user. This does not install or activate anything on the build host.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --offline --locked --release --features desktop
base="$PWD/out/rpmbuild"
mkdir -p "$base"/{SOURCES,BUILD,RPMS,SRPMS,SPECS}
install -m755 target/release/ween "$base/SOURCES/ween"
(cd "$base/SOURCES"; ./ween --cursor)
tar -cf "$base/SOURCES/ween-assets.tar" assets/*.png distro/{apps,systemd,ween.svg,zz-ween.gschema.override}
rpmbuild -bb --define "_buildhost builder.weenos.local" --define "_tmppath $base" --define "_topdir $base" distro/weenos.spec
cp "$base"/RPMS/x86_64/weenos-desktop-0.1.1-*.rpm out/
# Local development RPM is unsigned. Verify its internal digests only.
rpm -K --nosignature out/weenos-desktop-0.1.1-*.rpm
