#!/bin/bash
# Runs in the builder: turns the finished system (/system) into a disc image that starts on UEFI and on old computers
set -euo pipefail
name=WeenOS-$VERSION-x86_64
label=WEEN_OS
sys=/system
iso=/c/iso
ln -sfn ../run/systemd/resolve/stub-resolv.conf $sys/etc/resolv.conf   # podman keeps a file there while it builds
rm -rf $iso && mkdir -p $iso/{LiveOS,images,boot/grub2,EFI/BOOT}
kernel=$(ls $sys/lib/modules | sort -V | tail -1)

cp $sys/lib/modules/$kernel/vmlinuz $iso/images/vmlinuz
cp $sys/initrd.img $iso/images/initrd.img
[ -n "${KEEP_ROOT:-}" ] && [ -e /c/root.erofs ] || \
    mkfs.erofs -zzstd,level=${LEVEL:-12} -C262144 -Efragments,ztailpacking --quiet \
        --file-contexts=$sys/etc/selinux/targeted/contexts/files/file_contexts \
        --exclude-regex='^(initrd\.img|dev/.+|proc/.+|sys/.+|run/.+)$' /c/root.erofs $sys
ln /c/root.erofs $iso/LiveOS/squashfs.img

# --- boot menu
common="quiet rhgb root=live:CDLABEL=$label rd.live.image lockdown=integrity intel_iommu=on iommu.passthrough=0 sysctl.kernel.kexec_load_disabled=1 usbcore.use_both_schemes=0"
entry() { # title, more arguments
    printf 'menuentry "%s" --class ween {\n\tlinux ($root)/images/vmlinuz %s %s\n\tinitrd ($root)/images/initrd.img\n}\n' "$1" "$common" "$2"
}
{
    cat << 'END'
set default=0
set timeout=8
function load_video { insmod all_video; }
load_video
set gfxpayload=keep
insmod gzio
insmod part_gpt
insmod iso9660
END
    echo "search --no-floppy --set=root --label $label"
    entry "Ween OS" ""
    entry "Ween OS - magyar" "ween.lang=hu_HU:hu"
    entry "Ween OS - Deutsch" "ween.lang=de_DE:de"
    entry "Ween OS - Español" "ween.lang=es_ES:es"
    entry "Ween OS - Français" "ween.lang=fr_FR:fr"
    entry "Ween OS - Italiano" "ween.lang=it_IT:it"
    entry "Ween OS - Polski" "ween.lang=pl_PL:pl"
    entry "Ween OS - Português" "ween.lang=pt_PT:pt"
    entry "Ween OS (safe graphics)" "nomodeset"
    entry "Ween OS (check the disc first)" "rd.live.check"
} > $iso/boot/grub2/grub.cfg

# --- UEFI: Fedora's signed shim and GRUB, so Secure Boot can stay on
cp $sys/boot/efi/EFI/fedora/shimx64.efi $iso/EFI/BOOT/BOOTX64.EFI
cp $sys/boot/efi/EFI/fedora/mmx64.efi $iso/EFI/BOOT/
cp $sys/boot/efi/EFI/fedora/gcdx64.efi $iso/EFI/BOOT/grubx64.efi
cp $iso/boot/grub2/grub.cfg $iso/EFI/BOOT/grub.cfg
truncate -s 12M $iso/images/efiboot.img
mkfs.vfat -n WEENEFI $iso/images/efiboot.img > /dev/null
mcopy -s -i $iso/images/efiboot.img $iso/EFI ::/

# --- old BIOS computers
pc=$sys/usr/lib/grub/i386-pc
mkdir -p $iso/boot/grub2/i386-pc
cp $pc/*.{mod,lst} $iso/boot/grub2/i386-pc/
$sys/usr/bin/grub2-mkimage --version > /dev/null 2>&1 || true
grub2-mkimage -d $pc -O i386-pc-eltorito -p /boot/grub2 -o $iso/images/eltorito.img biosdisk iso9660 linux normal all_video gzio part_gpt part_msdos search configfile

rm -f /w/out/$name.iso
xorriso -as mkisofs -quiet -V $label -r -J -joliet-long \
    -b images/eltorito.img -c boot.cat -no-emul-boot -boot-load-size 4 -boot-info-table --grub2-boot-info \
    --grub2-mbr $pc/boot_hybrid.img \
    -eltorito-alt-boot -e images/efiboot.img -no-emul-boot \
    -append_partition 2 0xef $iso/images/efiboot.img -appended_part_as_gpt \
    -o /w/out/$name.iso $iso
implantisomd5 --supported-iso /w/out/$name.iso > /dev/null
rm -rf $iso
ls -la --block-size=M /w/out/$name.iso
