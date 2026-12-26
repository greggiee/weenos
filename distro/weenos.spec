Name:           weenos-desktop
Version:        0.1.0
Release:        1%{?dist}
Summary:        Ween Store, Orbit Rush and Ween OS defaults for Fedora Workstation
License:        LicenseRef-WeenOS
URL:            https://github.com/greggiee/weenos
Source0:        ween
Source1:        Ween-cursor
Source2:        ween-assets.tar
ExclusiveArch:  x86_64
Requires:       gnome-shell, gnome-shell-extension-dash-to-dock, gnome-control-center
Requires:       gnome-software, ptyxis, flatpak, xdg-utils, curl, libnotify
Requires:       rsms-inter-fonts, liberation-mono-fonts, adwaita-mono-fonts
Requires:       gamemode, gamescope, mangohud, mesa-vulkan-drivers, vulkan-loader
Requires:       mesa-dri-drivers, vulkan-tools, steam-devices, zram-generator-defaults
Requires:       amd-gpu-firmware, nvidia-gpu-firmware, intel-gpu-firmware
Recommends:     mesa-vulkan-drivers(x86-32), mesa-dri-drivers(x86-32), vulkan-loader(x86-32)

%global debug_package %{nil}
%description
Native Rust gaming hub and user-selectable desktop presets for Ween OS.
Uses the Fedora graphics stack and GNOME account authentication.

%prep
tar -xf %{SOURCE2}

%build

%install
install -Dm755 %{SOURCE0} %{buildroot}%{_bindir}/ween
install -Dm644 %{SOURCE1} %{buildroot}%{_datadir}/icons/Ween/cursors/default
ln -s default %{buildroot}%{_datadir}/icons/Ween/cursors/left_ptr
ln -s default %{buildroot}%{_datadir}/icons/Ween/cursors/arrow
printf '[Icon Theme]\nName=Ween\nInherits=Adwaita\n' > %{buildroot}%{_datadir}/icons/Ween/index.theme
install -Dm644 distro/ween.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/ween.svg
install -Dm644 -t %{buildroot}%{_datadir}/ween assets/*.png
install -Dm644 -t %{buildroot}%{_datadir}/applications distro/apps/*.desktop
install -Dm644 -t %{buildroot}%{_datadir}/glib-2.0/schemas distro/*.gschema.override
install -Dm644 -t %{buildroot}%{_userunitdir} distro/systemd/ween-updates.*
mkdir -p %{buildroot}%{_userunitdir}/graphical-session.target.wants
ln -s ../ween-updates.timer %{buildroot}%{_userunitdir}/graphical-session.target.wants/ween-updates.timer

%files
%{_bindir}/ween
%{_datadir}/icons/Ween
%{_datadir}/icons/hicolor/scalable/apps/ween.svg
%{_datadir}/ween
%{_datadir}/applications/io.github.greggiee.*.desktop
%{_datadir}/glib-2.0/schemas/zz-ween.gschema.override
%{_userunitdir}/ween-updates.*
%{_userunitdir}/graphical-session.target.wants/ween-updates.timer
