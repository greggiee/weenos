# Prizma as its makers release it, unpacked where every user can start it.
%global debug_package %{nil}
%global _build_id_links none
%global __strip /bin/true
%global __requires_exclude_from ^/usr/lib/prizma/.*$
%global __provides_exclude_from ^/usr/lib/prizma/.*$

Name:           prizma
Version:        %{ver}
Release:        1
Summary:        The Prizma web browser
License:        LicenseRef-Prizma AND BSD-3-Clause
URL:            https://github.com/greggiee/prizma
BuildArch:      x86_64
Requires:       nss nspr alsa-lib at-spi2-atk cups-libs libdrm mesa-libgbm libxkbcommon pango cairo
Requires:       libXcomposite libXdamage libXfixes libXrandr gtk3

%description
The browser that comes with Ween OS. At the first sign-in every user gets an own copy that updates itself.

%install
mkdir -p %{buildroot}/usr/lib %{buildroot}/usr/bin %{buildroot}/usr/share/applications %{buildroot}/usr/share/icons/hicolor/256x256/apps
cp -a %{source_dir} %{buildroot}/usr/lib/prizma
chmod -R u+rwX,go+rX %{buildroot}/usr/lib/prizma
ln -s ../lib/prizma/prizma %{buildroot}/usr/bin/prizma
cp %{source_dir}/prizma.png %{buildroot}/usr/share/icons/hicolor/256x256/apps/prizma.png
# the installer script knows the best desktop entry
sed -n '/^\[Desktop Entry\]/,/^D$/p' %{source_dir}/telepites.sh | sed '$d' \
    | sed 's|\$RUN|/usr/lib/prizma/prizma|;s|^Icon=.*|Icon=prizma|' > %{buildroot}/usr/share/applications/prizma.desktop

%check
desktop-file-validate %{buildroot}/usr/share/applications/prizma.desktop

%files
/usr/lib/prizma
/usr/bin/prizma
/usr/share/applications/prizma.desktop
/usr/share/icons/hicolor/256x256/apps/prizma.png
