#!/usr/bin/env bash
# Assemble an unprivileged x86_64 Fedora live ISO from a small explicit manifest.
set -euo pipefail
cd "$(dirname "$0")/.."
k=${KVER:-$(uname -r)}
kernel="/usr/lib/modules/$k/vmlinuz"
[[ -r $kernel ]] || { echo "Set KVER to an installed Fedora kernel release"; exit 1; }
[[ $(uname -m) == x86_64 ]]
cargo build --offline --locked --release
mkdir -p out
tmp=$(mktemp -d "$PWD/out/live.XXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
r=$tmp/root
iso=$tmp/iso
mkdir -p "$r"/{bin,lib64,etc/fonts,home/ween,sys,dev,proc,run,tmp,usr/share/{fonts,licenses,ween},var/cache/fontconfig} "$iso/boot"
ln -s ../bin "$r/usr/bin"
ln -s ../lib64 "$r/usr/lib64"
install -m755 vm/init "$r/init"
xz -dc "/usr/lib/modules/$k/kernel/drivers/gpu/drm/tiny/bochs.ko.xz" > "$r/bochs.ko"
xz -dc "/usr/lib/modules/$k/kernel/drivers/virtio/virtio_input.ko.xz" > "$r/virtio_input.ko"
install -m755 target/release/ween "$r/bin/ween"
install -m644 assets/*.png "$r/usr/share/ween/"
install -m644 /usr/share/zoneinfo/Europe/Budapest "$r/etc/localtime"
echo -e 'root:x:0:0:root:/root:/bin/bash\nween:x:1000:1000:Ween:/home/ween:/bin/bash' > "$r/etc/passwd"
echo -e 'root:x:0:\nween:x:1000:' > "$r/etc/group"
echo -e 'NAME="Ween OS"\nID=weenos\nID_LIKE=fedora\nVERSION_ID=0.1.1\nPRETTY_NAME="Ween OS 0.1 • Borealis Live"' > "$r/etc/os-release"
echo '<fontconfig><dir>/usr/share/fonts</dir><cachedir>/tmp/fonts</cachedir></fontconfig>' > "$r/etc/fonts/fonts.conf"
fonts=(/usr/share/fonts/rsms-inter-fonts/Inter-{Regular,Bold}.ttf /usr/share/fonts/liberation-mono-fonts/LiberationMono-Regular.ttf)
install -m644 "${fonts[@]}" "$r/usr/share/fonts/"
bins=(/usr/bin/{bash,insmod,ls,cat,echo,rmdir,sort,tail,head,wc,cut,tr,tee,mkdir,cp,mv,rm,touch,grep,sed,awk,find,du,df,ln,uname,id,whoami,free,ps,uptime,clear,chmod,chown,mount,umount,blkid,sync,date,sleep,setpriv,env,timeout,stat,printf,kill})
for bin in "${bins[@]}"; do install -m755 "$bin" "$r/bin/"; done
ln -s bash "$r/bin/sh"
mapfile -t libs < <(LC_ALL=C ldd "$r"/bin/* | awk '/=> \// {print $3} /^[[:space:]]*\// && $1 !~ /:$/ {print $1}' | sort -u)
for lib in "${libs[@]}"; do install -m755 "$lib" "$r/lib64/"; done
if ldd "$r/bin/ween" | grep 'not found'; then exit 1; fi
# Include package provenance and redistributable notices. Never copy host /etc or /home.
rpm -qf --qf '%{NAME} %{EVR} %{ARCH} %{SOURCERPM}\n' "${bins[@]}" "${libs[@]}" "${fonts[@]}" "$kernel" /usr/lib/grub/i386-pc/linux.mod /usr/lib/grub/x86_64-efi/linux.mod | sort -u > "$r/usr/share/ween/packages.txt"
while read -r pkg rest; do
  if [[ -d /usr/share/licenses/$pkg ]]; then cp -r "/usr/share/licenses/$pkg" "$r/usr/share/licenses/"; fi
done < "$r/usr/share/ween/packages.txt"
cp -r /usr/share/licenses/{grub2-common,glibc,liberation-mono-fonts} "$r/usr/share/licenses/" 2>/dev/null || :
(cd "$r"; find . -print0 | LC_ALL=C sort -z | cpio --quiet --null --owner=0:0 -o -H newc | zstd -q -T2 -4 > "$iso/boot/ween.img")
cp "$kernel" "$iso/boot/vmlinuz"
cp /usr/share/grub/ascii.pf2 "$iso/boot/"
mods=(iso9660 search search_fs_file linux boot normal video video_fb gfxterm font echo test loadenv)
grub2-mkimage -O i386-pc -c vm/grub.cfg -p /boot -o "$tmp/core.img" biosdisk vbe vga "${mods[@]}"
cat /usr/lib/grub/i386-pc/cdboot.img "$tmp/core.img" > "$iso/boot/grub.bin"
grub2-mkimage -O x86_64-efi -c vm/grub.cfg -p /boot -o "$tmp/BOOTX64.EFI" efi_gop efi_uga part_gpt part_msdos fat "${mods[@]}"
truncate -s 6M "$iso/boot/efi.img"
mkfs.vfat "$iso/boot/efi.img" >/dev/null
mmd -i "$iso/boot/efi.img" ::/EFI ::/EFI/BOOT
mcopy -i "$iso/boot/efi.img" "$tmp/BOOTX64.EFI" ::/EFI/BOOT/
genisoimage -quiet -R -J -V WEEN_LIVE -b boot/grub.bin -no-emul-boot -boot-load-size 4 -boot-info-table -eltorito-alt-boot -e boot/efi.img -no-emul-boot -o "$tmp/image.iso" "$iso"
mv "$tmp/image.iso" out/WeenOS-0.1.1-Live-x86_64.iso
(cd out && sha256sum WeenOS-0.1.1-Live-x86_64.iso | tee SHA256SUMS)
