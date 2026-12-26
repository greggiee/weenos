#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/.."
extra=()
if [[ ${1:-bios} == uefi ]]; then cp /usr/share/edk2/ovmf/OVMF_VARS.fd out/vars.fd; extra=(-drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/edk2/ovmf/OVMF_CODE.fd -drive if=pflash,format=raw,unit=1,file=out/vars.fd); fi
if [[ -f out/test.raw ]]; then extra+=(-drive file=out/test.raw,if=virtio,format=raw); fi
case "${2:-virtio}" in
  virtio) pointer=(-device virtio-tablet-pci) ;;
  usb) pointer=(-usb -device usb-tablet) ;;
  hotplug) pointer=(-usb) ;;
  ps2) pointer=() ;;
  *) exit 2 ;;
esac
exec qemu-system-x86_64 -accel tcg "${pointer[@]}" -vga std -m 1024 -smp 2 -cpu max -cdrom out/WeenOS-0.1.1-Live-x86_64.iso -display none -nic none  -serial file:out/serial.log -qmp stdio "${extra[@]}"
