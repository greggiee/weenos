#!/usr/bin/env bash
# Runs entirely as the current user. The only writable disk is a private qcow2.
set -euo pipefail
source_dir=$PWD
cd "$(dirname "$0")"
if [[ ! -e WeenOS-Setup.iso ]]; then cd ../out; fi
setup=$PWD/WeenOS-Setup.iso
state="${XDG_DATA_HOME:-$HOME/.local/share}/ween-desktop"
mkdir -p "$state"
disk=$state/ween.qcow2
args=(-accel tcg -cpu max)
if [[ -w /dev/kvm ]]; then args=(-accel kvm -cpu host); fi
if [[ ${1:-} != --start ]]; then
  [[ ! -e $disk ]] || { echo 'A virtuális lemez már megvan. Indítás: bash Desktop.sh --start'; exit 1; }
  [[ -f $setup ]] || { echo "WeenOS-Setup.iso missing"; exit 1; }
  if [[ -f SHA256SUMS ]]; then sha256sum --ignore-missing -c SHA256SUMS; fi
  if [[ -n ${1:-} ]]; then
    if [[ "$1" == /* ]]; then iso="$1"; else iso=$(realpath -- "$source_dir/$1"); fi
    [[ -f $iso ]] || exit 1
  else
    base=https://dl.fedoraproject.org/pub/fedora/linux/releases/45/Everything/x86_64/iso
    key=/usr/share/distribution-gpg-keys/fedora/RPM-GPG-KEY-fedora-45-primary
    [[ -r $key ]] || { echo 'A Fedora 45 nyilvános kulcsa hiányzik. Szükséges csomag: distribution-gpg-keys'; exit 1; }
    temp=$(mktemp -d "$state/verify.XXXXXX")
    trap 'rm -rf -- "$temp"' EXIT
    download(){ curl --proto '=https' --proto-redir '=https' -fL --retry 3 "$1" -o "$2"; }
    download "$base/" "$temp/list"
    name=$(grep -oE 'Fedora-Everything-[a-zA-Z0-9._-]*45-[a-zA-Z0-9._-]*CHECKSUM' "$temp/list" | sort -uV | tail -1)
    [[ -n $name ]]
    download "$base/$name" "$temp/checksum"
    gpg --homedir "$temp" --batch --dearmor --output "$temp/trust.gpg" "$key"
    gpgv --homedir "$temp" --keyring "$temp/trust.gpg" --output "$temp/verified" "$temp/checksum"
    line=$(grep -Ei '^SHA256 \(Fedora-Everything-netinst-x86_64-45-[a-z0-9._-]+\.iso\) = [a-f0-9]{64}$' "$temp/verified" | head -1)
    name=$(cut -d '(' -f2 <<<"$line" | cut -d ')' -f1)
    iso="$state/$name"
    if [[ ! -f $iso ]]; then download "$base/$name" "$temp/fedora.iso"; mv "$temp/fedora.iso" "$iso"; fi
    echo "${line##* }  $iso" | sha256sum -c -
    rm -rf -- "$temp"
  fi
  qemu-img create -f qcow2 "$disk" 64G
  args+=(-drive "file=$iso,media=cdrom,format=raw,readonly=on,index=2" -drive "file=$setup,media=cdrom,format=raw,readonly=on,index=3" -boot once=d)
fi
[[ -f $disk && ! -L $disk ]] || exit 1
exec qemu-system-x86_64 -name 'Ween OS Desktop' "${args[@]}" -smp 4 -m 6144 -nic user,model=virtio-net-pci -device virtio-vga -usb -device usb-tablet -drive "file=$disk,if=virtio,format=qcow2"
