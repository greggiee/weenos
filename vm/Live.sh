#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ ! -f WeenOS-0.1.1-Live-x86_64.iso ]]; then cd ../out; fi
if [[ -f SHA256SUMS ]]; then sha256sum --ignore-missing -c SHA256SUMS; fi
iso=WeenOS-0.1.1-Live-x86_64.iso
[[ -f $iso ]] || { echo "Hiányzik a Live ISO."; exit 1; }
command -v qemu-system-x86_64 >/dev/null || { echo "A QEMU hiányzik. Fedorán futtasd: sudo dnf install qemu-system-x86 qemu-ui-gtk"; exit 1; }
case "${1:---virtio}" in
  --virtio) pointer=(-device virtio-tablet-pci) ;;
  --usb) pointer=(-usb -device usb-tablet) ;;
  --ps2) pointer=() ;;
  *) echo 'Használat: bash Live.sh [--virtio | --usb | --ps2]' >&2; exit 2 ;;
esac
opt=(-accel tcg -cpu max)
if [[ -w /dev/kvm ]]; then opt=(-accel kvm -cpu host); fi
home="${XDG_DATA_HOME:-$HOME/.local/share}/ween-live"
mkdir -p "$home"
file="$home/profile.raw"
if [[ ! -e $file ]]; then
  tmp=$(mktemp "$home/new.XXXXXX")
  trap 'rm -f -- "$tmp"' EXIT
  truncate -s 256M "$tmp"
  mkfs.ext4 -q -L WEEN_HOME "$tmp"
  ln "$tmp" "$file"
  rm -f -- "$tmp"
fi
[[ -f $file && ! -L $file ]] || exit 1
exec qemu-system-x86_64 -name 'Ween OS Live' "${opt[@]}" -m 1024 -smp 2 \
  -cdrom "$iso" -boot order=d -nic none -vga std "${pointer[@]}" \
  -drive "file=$file,if=virtio,format=raw"
