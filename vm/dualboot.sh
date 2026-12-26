#!/bin/bash
# Installs Ween OS on a second disk of this computer, next to the Fedora that is running now. No USB stick needed:
# the installer runs in a virtual machine that sees only the chosen disk.   dualboot.sh /dev/DISK
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
say() { case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in hu*) echo "$2" ;; *) echo "$1" ;; esac; }
stop() { say "$1" "$2"; exit 1; }

[ $# = 1 ] || { lsblk -d -o NAME,SIZE,MODEL; stop "Which disk? dualboot.sh /dev/DISK" "Melyik lemezre? dualboot.sh /dev/LEMEZ"; }
dev=$(readlink -f "$1")
name=${dev##*/}
[ "$(lsblk -dnro TYPE "$dev" 2> /dev/null)" = disk ] || stop "$dev is not a whole disk." "A(z) $dev nem egy teljes lemez."
[ "$(lsblk -nro TYPE "$dev" | grep -cvE '^(disk|part)$')" = 0 ] || stop "$dev is part of an encrypted or combined volume." "A(z) $dev egy titkosított vagy összevont kötet része."
[ "$(lsblk -bdnro SIZE "$dev")" -ge 20000000000 ] || stop "At least 20 GB is needed." "Legalább 20 GB-os lemez kell."

# only data disks may be erased, never one that the running system uses
mounts=()
while read -r part; do
    while read -r target; do
        case $target in
            /mnt/* | /media/* | /run/media/*) mounts+=("$target") ;;
            *) stop "The running system uses $dev ($target)." "A(z) $dev lemezt a most futó rendszer használja ($target)." ;;
        esac
    done < <(findmnt -rno TARGET -S "$part" || true)
    if grep -q "^$part " /proc/swaps; then stop "The running system swaps to $part." "A most futó rendszer a(z) $part partícióra lapoz."; fi
done < <(lsblk -nrpo NAME "$dev")

echo
lsblk -o NAME,SIZE,FSTYPE,LABEL,FSUSED,MODEL "$dev"
echo
for target in "${mounts[@]}"; do
    [ "$(df --output=used -k "$target" | tail -1)" -le 5000000 ] ||
        stop "There is more than 5 GB in $target. Move it somewhere else first." "A(z) $target mappában több mint 5 GB adat van. Előbb mentsd el máshová."
    say "The files in $target will be copied to your home folder first." "A(z) $target fájljait előbb átmásolom a saját mappádba."
done
say "EVERYTHING on $dev will be erased. Type the name of the disk ($name) to go on:" \
    "A(z) $dev lemezről MINDEN törlődik. A folytatáshoz írd be a lemez nevét ($name):"
read -r answer
[ "$answer" = "$name" ] || stop "Nothing was erased." "Nem töröltem semmit."

for target in "${mounts[@]}"; do
    save=$HOME/backup-${target##*/}-$(date +%Y%m%d-%H%M%S)
    mkdir -m 700 "$save"
    find "$target" -mindepth 1 -maxdepth 1 ! -name lost+found -exec cp -a -t "$save" {} +
    diff -r -x lost+found "$target" "$save"
    say "The files of $target are saved in $save" "A(z) $target fájljait elmentettem ide: $save"
    sudo umount "$target"
    sudo sed -i.before-ween "\#^[^\#].*[[:space:]]${target}[[:space:]]#s/^/#/" /etc/fstab
done
sudo systemctl daemon-reload
lsblk -nrpo NAME "$dev" | tac | while read -r part; do sudo wipefs -qa "$part" > /dev/null; done
sudo setfacl -m "u:$(id -un):rw" "$dev"
vars=$(mktemp -d)
trap 'rm -rf "$vars"; sudo setfacl -b "$dev"' EXIT
say "The installer opens now. When it is done, press Restart there: that only closes its window." \
    "Most megnyílik a telepítő. Ha végzett, ott nyomd meg az Újraindítás gombot: az csak az ablakát zárja be."
WEEN_DISK=$dev WEEN_VM=$vars "$here/start.sh" || true

sudo partprobe "$dev"
sudo udevadm settle
esp=$(lsblk -nrpo NAME,FSTYPE "$dev" | awk '$2 == "vfat" { print $1; exit }')
boot=$(lsblk -nrpo NAME,FSTYPE "$dev" | awk '$2 == "ext4" { print $1; exit }')
# the initramfs is the last thing the installer makes
finished() {
    [ -n "$esp" ] && [ -n "$boot" ] && mkdir "$vars/m" || return
    sudo mount -o ro "$esp" "$vars/m" && sudo test -e "$vars/m/EFI/fedora/shimx64.efi" && sudo umount "$vars/m" &&
        sudo mount -o ro "$boot" "$vars/m" && sudo sh -c "ls '$vars'/m/initramfs-*.x86_64.img" > /dev/null && sudo umount "$vars/m"
}
finished || { sudo umount -q "$vars/m" 2> /dev/null || true; stop "The installation did not finish. Start this script again." "A telepítés nem fejeződött be. Indítsd újra ezt a scriptet."; }

# The menu of the running Fedora gets a new line; its own entries and their order stay as they are.
menu=/boot/grub2/custom.cfg
sudo touch $menu
sudo sed -i '/^# Ween OS begin/,/^# Ween OS end/d' $menu
id=$(sudo blkid -s UUID -o value "$esp")
sudo tee -a $menu > /dev/null << EOF
# Ween OS begin
menuentry "Ween OS" --class fedora {
    insmod part_gpt
    insmod fat
    insmod chain
    # Firmware that starts fast shows only the disk it started from. After waking the others,
    # GRUB needs two seconds to forget what it has read under their old numbers.
    connectefi pciroot
    sleep 3
    search --no-floppy --fs-uuid --set=root $id
    chainloader /EFI/fedora/shimx64.efi
}
# Ween OS end
EOF
sudo grub2-editenv - unset menu_auto_hide
say "Done. Restart the computer and choose Ween OS in the menu; without a choice Fedora starts." \
    "Kész. Indítsd újra a gépet, és a menüben válaszd a Ween OS-t; ha nem választasz, a Fedora indul."
