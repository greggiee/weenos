#!/bin/bash
# Tries Ween OS in a virtual machine, nothing on the computer changes.
#   start.sh             first the live system from the ISO; after installing, the installed system
#   start.sh --live      the ISO again
#   start.sh --fresh     throws the virtual disk away and starts over
# Ctrl+Alt+F switches between full screen and a window, Ctrl+Alt+G gives the keyboard back.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
disk=${WEEN_VM:-$HOME/.local/share/ween-vm}
say() { case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in hu*) echo "$2" ;; *) echo "$1" ;; esac; }

iso=$(ls -t "$here"/WeenOS-*.iso "$here"/../out/WeenOS-*.iso 2>/dev/null | head -1 || true)
if [ -z "$iso" ] && ls "$here"/WeenOS-*.iso.part* > /dev/null 2>&1; then
    say "Joining the downloaded parts…" "Összefűzöm a letöltött részeket…"
    first=$(ls "$here"/WeenOS-*.iso.part* | head -1)
    iso=${first%.part*}
    cat "$iso".part* > "$iso.tmp" && mv "$iso.tmp" "$iso"
fi
command -v qemu-system-x86_64 > /dev/null || { say "QEMU is missing: sudo dnf install qemu-system-x86 qemu-ui-gtk qemu-ui-opengl edk2-ovmf" \
    "Hiányzik a QEMU: sudo dnf install qemu-system-x86 qemu-ui-gtk qemu-ui-opengl edk2-ovmf"; exit 1; }
[ -w /dev/kvm ] || say "KVM is off (BIOS: SVM or VT-x), this will be very slow." "A KVM ki van kapcsolva (BIOS: SVM vagy VT-x), így nagyon lassú lesz."

mkdir -p "$disk"
[ "${1:-}" = --fresh ] && rm -f "$disk"/{disk.qcow2,vars.fd}
if [ -n "${WEEN_DISK:-}" ]; then
    # a real disk (dualboot.sh): installs once, the restart at the end closes the machine
    hd=(-drive "file=$WEEN_DISK,format=raw,if=none,id=hd,cache=none,aio=native,discard=unmap" -device ide-hd,drive=hd,bus=ide.1,bootindex=1 -no-reboot)
else
    [ -e "$disk/disk.qcow2" ] || qemu-img create -q -f qcow2 "$disk/disk.qcow2" 80G
    hd=(-drive "file=$disk/disk.qcow2,if=none,id=hd,discard=unmap" -device virtio-blk-pci,drive=hd,bootindex=1)
fi
for dir in /usr/share/edk2/ovmf /usr/share/OVMF /usr/share/edk2/x64; do
    for pair in OVMF_CODE.fd:OVMF_VARS.fd OVMF_CODE_4M.fd:OVMF_VARS_4M.fd OVMF_CODE.4m.fd:OVMF_VARS.4m.fd; do
        if [ -e "$dir/${pair%%:*}" ] && [ -e "$dir/${pair#*:}" ]; then code=$dir/${pair%%:*} vars=$dir/${pair#*:}; break 2; fi
    done
done
[ -n "${code:-}" ] || { say "The UEFI firmware is missing: sudo dnf install edk2-ovmf" "Hiányzik az UEFI firmware: sudo dnf install edk2-ovmf"; exit 1; }
[ -e "$disk/vars.fd" ] || cp "$vars" "$disk/vars.fd"

# an empty disk is smaller than a few megabytes: start the ISO until something is installed
boot=(-boot menu=on)
# the empty disk comes first, so the restart after installing already finds the new system on it
order=2
[ "${1:-}" = --live ] && order=0
if [ "${1:-}" = --live ] || [ -n "${WEEN_DISK:-}" ] || [ "$(stat -c %b "$disk/disk.qcow2")" -lt 200000 ]; then
    [ -n "$iso" ] || { say "No WeenOS-*.iso next to this script." "Nincs WeenOS-*.iso a script mellett."; exit 1; }
    boot+=(-drive "file=$iso,format=raw,media=cdrom,readonly=on,if=none,id=cd" -device ide-cd,drive=cd,bootindex=$order)
fi
cores=$(($(nproc) / 2)); [ $cores -gt 8 ] && cores=8; [ $cores -lt 2 ] && cores=2
exec qemu-system-x86_64 -name "Ween OS" -machine q35,accel=kvm:tcg -cpu max -smp $cores -m "${WEEN_RAM:-6G}" \
    -drive "if=pflash,format=raw,readonly=on,file=$code" -drive "if=pflash,format=raw,file=$disk/vars.fd" \
    "${hd[@]}" \
    -device virtio-vga-gl,xres=1600,yres=900 -display gtk,gl=on,zoom-to-fit=on,grab-on-hover=on,full-screen=on \
    -device qemu-xhci -device usb-tablet -device virtio-net-pci,netdev=net -netdev user,id=net \
    -audiodev pipewire,id=snd -device ich9-intel-hda -device hda-duplex,audiodev=snd -device virtio-rng-pci \
    "${boot[@]}"
