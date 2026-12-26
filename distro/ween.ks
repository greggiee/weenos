#version=F45
# Interactive installation. The person installing chooses the target disk and accounts.
graphical
lang hu_HU.UTF-8
keyboard --xlayouts='hu','us'
timezone Europe/Budapest --utc
network --bootproto=dhcp --activate
url --metalink="https://mirrors.fedoraproject.org/metalink?repo=fedora-45&arch=x86_64"
repo --name=updates --metalink="https://mirrors.fedoraproject.org/metalink?repo=updates-released-f45&arch=x86_64"
rootpw --lock
firstboot --enable
selinux --enforcing
firewall --enabled
services --enabled=NetworkManager,gdm
xconfig --startxonboot

%packages
@^workstation-product-environment
kernel
kernel-modules
kernel-modules-extra
linux-firmware
amd-gpu-firmware
intel-gpu-firmware
nvidia-gpu-firmware
fedora-workstation-repositories
mesa-dri-drivers
mesa-vulkan-drivers
mesa-libGL
vulkan-loader
mesa-dri-drivers.i686
mesa-vulkan-drivers.i686
mesa-libGL.i686
vulkan-loader.i686
vulkan-tools
steam-devices
gamemode
gamescope
mangohud
gnome-shell
gnome-shell-extension-dash-to-dock
gnome-control-center
gnome-initial-setup
gnome-software
gnome-software-fedora-langpacks
gdm
flatpak
xdg-utils
libnotify
curl
cairo
libdrm
sdl2-compat
rsms-inter-fonts
adwaita-mono-fonts
liberation-mono-fonts
ptyxis
zram-generator-defaults
qemu-guest-agent
spice-vdagent
firefox
%end

%post --nochroot --erroronfail
set -eu
dest="${INSTALL_ROOT:-/mnt/sysroot}"
test -d "$dest/usr/share/glib-2.0/schemas"
media=$(mktemp -d)
mount -t iso9660 -o ro,nosuid,nodev,noexec LABEL=OEMDRV "$media"
trap 'umount "$media"' EXIT
echo "@CHECKSUM@  $media/ween.tar" | sha256sum -c -
tar -xf "$media/ween.tar" --no-same-owner -C "$dest"
chroot "$dest" /usr/bin/glib-compile-schemas /usr/share/glib-2.0/schemas
chroot "$dest" /usr/sbin/restorecon -RF /usr/share/ween /usr/bin/ween /usr/lib/systemd/user /usr/share/icons/Ween /usr/share/applications /usr/share/glib-2.0/schemas
%end
