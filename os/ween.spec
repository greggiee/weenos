# Built by build.sh: the programs are already compiled, this only packs them.
%global debug_package %{nil}
%global _build_id_links none
%global ween 1.0.0
%global cosmic 1.12.0

Name:           ween-os
Version:        %{ween}
Release:        %{?rel}%{!?rel:1}
Summary:        The look, the settings and the tools of Ween OS
License:        GPL-3.0-only
URL:            https://github.com/greggiee/weenos
BuildArch:      x86_64
Requires:       cosmic-session cosmic-icon-theme bsdtar squashfs-tools binutils cabextract polkit
Requires:       flatpak dnf5 libnotify xdg-utils desktop-file-utils glib2 mokutil fwupd
Requires:       plymouth-plugin-two-step
Requires(post): glib2 plymouth-scripts plymouth-plugin-two-step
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
Summary:        COSMIC panel that always paints its whole strip

%description -n cosmic-panel
The COSMIC panel without the noise it shows under software rendering.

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

%install
cp -a %{stage}/. %{buildroot}/
find %{buildroot}/usr/share/icons -name .icon-theme.cache -delete

%check
test -s %{buildroot}/usr/share/ween/cosmic/com.system76.CosmicAppList/v1/favorites
for f in %{buildroot}/usr/libexec/ween/*; do bash -n $f; done
desktop-file-validate %{buildroot}/usr/share/applications/org.weenos.*.desktop

%post
%systemd_post ween-updates.timer
%systemd_user_post ween-notify.path ween-notify.service
if [ $1 -eq 1 ]; then
    systemctl enable ween-updates.timer > /dev/null 2>&1 || :
    systemctl --global enable ween-notify.path ween-notify.service > /dev/null 2>&1 || :
    plymouth-set-default-theme ween > /dev/null 2>&1 || :
fi
# Ween Center welcomes newcomers instead
mkdir -p /etc/systemd/user
ln -sfn /dev/null '/etc/systemd/user/app-com.system76.CosmicInitialSetup@autostart.service'

%preun
%systemd_preun ween-updates.timer
%systemd_user_preun ween-notify.path ween-notify.service

%posttrans
/usr/libexec/ween/brand || :

%transfiletriggerin -- /usr/lib/os-release /usr/share/cosmic
/usr/libexec/ween/brand || :

%files
/usr/bin/ween
/usr/bin/umu-run
/usr/libexec/ween
/usr/libexec/livesys/sessions.d/livesys-ween
/usr/lib/sysctl.d/60-ween.conf
/usr/lib/modules-load.d/ween.conf
/usr/lib/systemd/system/ween-*
/usr/lib/systemd/user/ween-*
/usr/lib/systemd/system-preset/80-ween.preset
/usr/lib/systemd/user-preset/80-ween.preset
/usr/share/ween
/usr/share/backgrounds/ween
/usr/share/icons/Ween*
/usr/share/icons/hicolor/scalable/apps/*
/usr/share/plymouth/themes/ween
/usr/share/polkit-1/actions/org.weenos.policy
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
