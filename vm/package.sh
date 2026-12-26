#!/usr/bin/env bash
# Package the private VM kit. Generated profiles and any downloaded Fedora media stay local.
set -euo pipefail
cd "$(dirname "$0")/.."
dest="$PWD/out/WeenOS-0.1.0-VM.zip"
work=$(mktemp -d "$PWD/out/bundle.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
kit="$work/WeenOS"
mkdir -p "$kit"
install -m755 vm/Live.sh vm/Desktop.sh "$kit/"
install -m644 out/WeenOS-{0.1.0-Live-x86_64,Setup}.iso "$kit/"
install -m644 docs/INDITAS.txt "$kit/"
(cd "$kit"; sha256sum *.iso *.sh >SHA256SUMS)
(cd "$work"; zip -q -r -6 -X kit.zip WeenOS)
mv "$work/kit.zip" "$dest"
unzip -t "$dest"
sha256sum "$dest"
