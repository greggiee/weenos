#!/usr/bin/env bash
# Make a companion optical disk for Fedora Everything netinst.
set -euo pipefail
cd "$(dirname "$0")/.."
bash distro/rpm.sh
tmp=$(mktemp -d "$PWD/out/setup.XXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
mkdir "$tmp"/{tree,iso}
rpm2cpio out/weenos-desktop-0.1.1-*.rpm | (cd "$tmp/tree"; cpio -idmu --quiet)
tar --owner=0 --group=0 -cf "$tmp/iso/ween.tar" -C "$tmp/tree" usr
digest=$(sha256sum "$tmp/iso/ween.tar" | cut -d' ' -f1)
sed "s/@CHECKSUM@/$digest/g" distro/ween.ks > "$tmp/iso/ks.cfg"
python3 - "$tmp/iso/ks.cfg" <<'PY'
import sys
from pykickstart.parser import KickstartParser
from pykickstart.version import makeVersion
ks=KickstartParser(makeVersion("F45"))
ks.readKickstart(sys.argv[1])
PY
genisoimage -quiet -R -J -V OEMDRV -o out/WeenOS-Setup.iso "$tmp/iso"
isoinfo -i out/WeenOS-Setup.iso -R -f
