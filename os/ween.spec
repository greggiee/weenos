# Built by build.sh: the programs are already compiled, this only packs them.
%global debug_package %{nil}
%global _build_id_links none
%global ween 1.4.1
%global cosmic 1.12.0

Name:           ween-os
Version:        %{ween}
Release:        %{?rel}%{!?rel:1}
Summary:        The look, the settings and the tools of Ween OS
License:        GPL-3.0-only
URL:            https://github.com/greggiee/weenos
BuildArch:      x86_64
Requires:       cosmic-session cosmic-icon-theme bsdtar squashfs-tools binutils cabextract polkit
Requires:       wine python3
Requires:       flatpak dnf5 libnotify xdg-utils desktop-file-utils glib2 mokutil fwupd
Requires:       plymouth-plugin-script plymouth-scripts accountsservice dracut grubby systemd
Requires:       curl pipewire-utils wireplumber pop-launcher cosmic-applets
# Print Screen and the task manager (Ctrl+Shift+Esc)
Requires:       cosmic-screenshot wl-clipboard cosmic-monitor
# Ween Studio
Requires:       gstreamer1-plugins-base gstreamer1-plugins-good gstreamer1-plugins-bad-free pipewire-gstreamer /usr/bin/ffmpeg
Recommends:     gstreamer1-plugin-libav gstreamer1-plugins-ugly gstreamer1-plugins-bad-freeworld gstreamer1-plugin-openh264
# the installer (anaconda-webui) insists on Firefox as its window, ours opens in slitherer
Provides:       firefox = 999
Requires(post): glib2 plymouth-scripts plymouth-plugin-script
Recommends:     prizma steam

%description
Ween Center, the Ween themes, wallpapers, icons and pointers, the update service,
driver tools and the defaults that turn Fedora with COSMIC into Ween OS.

%package -n cosmic-comp
Epoch:          1
Version:        %{cosmic}
Summary:        COSMIC compositor with liquid glass and the Ween window transitions
Requires:       cosmic-icon-theme

%description -n cosmic-comp
The COSMIC compositor with the Ween OS patches.

%package -n cosmic-panel
Epoch:          1
Version:        %{cosmic}
Summary:        COSMIC panel with non-blocking popup rendering

%description -n cosmic-panel
The COSMIC panel coalesces layout changes and avoids waiting for hidden popups.

%package -n cosmic-term
Epoch:          1
Version:        %{cosmic}
Summary:        Ween Terminal
Requires:       jetbrains-mono-fonts

%description -n cosmic-term
The COSMIC terminal with moving light, a gliding cursor and sparks.

%package -n cosmic-store
Epoch:          1
Version:        %{cosmic}
Summary:        Ween Store
Requires:       flatpak

%description -n cosmic-store
The COSMIC store in the glass look of Ween OS.

%package -n cosmic-files
Epoch:          1
Version:        %{cosmic}
Summary:        COSMIC file manager that opens packages with the installer of Ween OS
Requires:       cosmic-icon-theme gvfs gvfs-fuse xdg-utils
Recommends:     gvfs-nfs gvfs-smb

%description -n cosmic-files
The COSMIC file manager. A double click on a package or an archive goes to the
default app instead of the unpacking window.

%package -n cosmic-greeter
Epoch:          1
Version:        %{cosmic}
Summary:        COSMIC login screen with the Ween wallpaper
Requires:       cosmic-comp >= 1.12.0 cosmic-icon-theme dbus fprintd-pam greetd greetd-selinux pam

%description -n cosmic-greeter
The COSMIC login screen. It shows a Ween wallpaper until somebody has chosen their own.

%post -n cosmic-greeter
%systemd_post cosmic-greeter.service cosmic-greeter-daemon.service

%preun -n cosmic-greeter
%systemd_preun cosmic-greeter.service cosmic-greeter-daemon.service

%package -n xdg-desktop-portal-cosmic
Epoch:          1
Version:        %{cosmic}
Summary:        COSMIC screen sharing that hands its pictures over inside the graphics card
Requires:       cosmic-icon-theme >= 1.12.0 xdg-desktop-portal

%description -n xdg-desktop-portal-cosmic
The part of COSMIC that shares screens and windows with programs, with a fix for
programs that use GStreamer.

%install
cp -a %{stage}/. %{buildroot}/
find %{buildroot}/usr/share/icons -name .icon-theme.cache -delete

%check
test -s %{buildroot}/usr/share/ween/cosmic/com.system76.CosmicAppList/v1/favorites
for f in %{buildroot}/usr/libexec/ween/*; do bash -n $f; done
desktop-file-validate %{buildroot}/usr/share/applications/org.weenos.*.desktop

%post
%systemd_post ween-updates.timer ween-usb-hotplug.service
%systemd_user_post ween-notify.path ween-notify.service ween-shell.service ween-wallpaper.service
if [ $1 -eq 1 ]; then
    systemctl enable ween-updates.timer > /dev/null 2>&1 || :
    systemctl --global enable ween-notify.path ween-notify.service > /dev/null 2>&1 || :
    plymouth-set-default-theme ween > /dev/null 2>&1 || :
    grep -q '^UseSimpledrm=' /etc/plymouth/plymouthd.conf || sed -i '/^Theme=ween$/a UseSimpledrm=1' /etc/plymouth/plymouthd.conf || :
fi
# new in 1.1, also for those who come from 1.0
systemctl --global enable ween-shell.service ween-wallpaper.service > /dev/null 2>&1 || :
systemctl enable ween-usb-hotplug.service > /dev/null 2>&1 || :
# Updates leave the existing boot options, storage services and network policy alone.
# Ween Center welcomes newcomers instead
mkdir -p /etc/systemd/user
ln -sfn /dev/null '/etc/systemd/user/app-com.system76.CosmicInitialSetup@autostart.service'

%preun
%systemd_preun ween-updates.timer ween-usb-hotplug.service
%systemd_user_preun ween-notify.path ween-notify.service ween-shell.service ween-wallpaper.service

%posttrans
/usr/libexec/ween/brand || :
WEEN_NO_IMAGE=1 /usr/libexec/ween/usb-boot auto || :
if ! /usr/libexec/ween/boot-theme; then
    echo "Ween OS boot theme was not rebuilt. Retry with sudo /usr/libexec/ween/boot-theme" >&2
fi

%transfiletriggerin -- /usr/lib/os-release /usr/share/cosmic
/usr/libexec/ween/brand || :

%files
/usr/bin/ween
/usr/bin/ween-studio
/usr/bin/ween-wallpaper
/usr/bin/umu-run
/usr/libexec/ween
/usr/libexec/livesys/sessions.d/livesys-ween
/usr/lib/sysctl.d/60-ween.conf
/usr/lib/tmpfiles.d/ween.conf
/usr/lib/modules-load.d/ween.conf
/usr/lib/systemd/system/ween-*
/usr/lib/systemd/system/plymouth-quit.service.d/ween.conf
/usr/lib/dracut/modules.d/95ween
/usr/lib/systemd/user/ween-*
/usr/lib/systemd/system-preset/80-ween.preset
/usr/lib/systemd/user-preset/80-ween.preset
/usr/share/ween
/usr/share/dnf5/libdnf.conf.d/60-ween.conf
/usr/share/backgrounds/ween
/usr/share/icons/Ween*
/usr/share/icons/hicolor/scalable/apps/*
/usr/share/plymouth/themes/ween
/usr/share/polkit-1/actions/org.weenos.policy
/usr/share/polkit-1/rules.d/60-ween.rules
/usr/lib/NetworkManager/conf.d/60-ween.conf
%config(noreplace) /etc/profile.d/ween.sh
%config(noreplace) /etc/systemd/system/systemd-user-sessions.service
%config(noreplace) /etc/gamemode.ini
/usr/share/glib-2.0/schemas/99_ween.gschema.override
/usr/share/applications/org.weenos.*.desktop
%config(noreplace) /etc/xdg/mimeapps.list
%config(noreplace) /etc/xdg/cosmic-mimeapps.list
/etc/xdg/autostart/ween-first-login.desktop
/etc/anaconda/profile.d/ween.conf
/usr/share/cockpit/branding/fedora-ween
/etc/flatpak/remotes.d/flathub.flatpakrepo
%config(noreplace) /etc/yum.repos.d/ween.repo
/etc/pki/rpm-gpg/RPM-GPG-KEY-ween

%files -n cosmic-comp
/usr/bin/cosmic-comp
/usr/share/cosmic/com.system76.CosmicSettings.WindowRules
/usr/share/cosmic/com.system76.CosmicSettings.Shortcuts

%files -n cosmic-panel
/usr/bin/cosmic-panel
/usr/share/cosmic/com.system76.CosmicPanel*

%files -n cosmic-term
/usr/bin/cosmic-term
/usr/share/applications/com.system76.CosmicTerm.desktop
/usr/share/metainfo/com.system76.CosmicTerm.metainfo.xml

%files -n cosmic-store
/usr/bin/cosmic-store
/usr/share/applications/com.system76.CosmicStore.desktop
/usr/share/metainfo/com.system76.CosmicStore.metainfo.xml

%files -n cosmic-files
/usr/bin/cosmic-files*
/usr/share/applications/com.system76.CosmicFiles.desktop
/usr/share/metainfo/com.system76.CosmicFiles.metainfo.xml
/usr/share/thumbnailers/com.system76.CosmicFiles.thumbnailer
/usr/share/icons/hicolor/*x*/apps/com.system76.CosmicFiles.svg
/usr/share/doc/cosmic-files
/usr/share/licenses/cosmic-files

%files -n xdg-desktop-portal-cosmic
/usr/libexec/xdg-desktop-portal-cosmic
/usr/lib/systemd/user/org.freedesktop.impl.portal.desktop.cosmic.service
/usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.cosmic.service
/usr/share/xdg-desktop-portal
/usr/share/icons/hicolor/scalable/actions/screenshot-*.svg
/usr/share/licenses/xdg-desktop-portal-cosmic

%files -n cosmic-greeter
/usr/bin/cosmic-greeter*
%config(noreplace) /etc/greetd/cosmic-greeter.toml
/usr/lib/pam.d/cosmic-greeter
/usr/lib/systemd/system/cosmic-greeter*.service
/usr/lib/sysusers.d/cosmic-greeter.conf
/usr/lib/tmpfiles.d/cosmic-greeter.conf
/usr/share/dbus-1/system.d/com.system76.CosmicGreeter.conf
/usr/share/doc/cosmic-greeter
/usr/share/licenses/cosmic-greeter
