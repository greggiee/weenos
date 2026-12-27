#!/bin/bash
# Runs in the builder: lays out the files of the packages, packs and signs them
set -euo pipefail
stage=/tmp/stage
mkdir -p $stage/usr/{bin,share/{ween,backgrounds,icons,cosmic,applications,metainfo,plymouth/themes/ween}}
cp -a /w/os/overlay/. $stage/
src=/c/patched
for rpm in /c/fedora/*.x86_64.rpm; do bsdtar -xf $rpm -C $stage --exclude ./usr/lib/.build-id; done
for app in cosmic-comp cosmic-panel cosmic-term cosmic-store cosmic-files cosmic-greeter; do
    install -m755 /c/target/$app/release/$app $stage/usr/bin/
done
install -m755 /c/target/cosmic-files/release/cosmic-files-applet $stage/usr/bin/
install -m755 /c/target/xdg-desktop-portal-cosmic/release/xdg-desktop-portal-cosmic $stage/usr/libexec/
install -m755 /c/target/ween/release/{ween,ween-studio} $stage/usr/bin/
strip $stage/usr/bin/{cosmic-*,ween,ween-studio} $stage/usr/libexec/xdg-desktop-portal-cosmic 2> /dev/null || true   # the scripts among them stay
install -m755 /c/umu-run $stage/usr/bin/umu-run

install -Dm644 $src/cosmic-comp/data/keybindings.ron $stage/usr/share/cosmic/com.system76.CosmicSettings.Shortcuts/v1/defaults
install -Dm644 $src/cosmic-comp/data/tiling-exceptions.ron $stage/usr/share/cosmic/com.system76.CosmicSettings.WindowRules/v1/tiling_exception_defaults
cp -r $src/cosmic-panel/data/default_schema/. $stage/usr/share/cosmic/
for app in CosmicTerm:cosmic-term CosmicStore:cosmic-store; do
    id=com.system76.${app%%:*} dir=$src/${app#*:}
    for d in $dir/target/xdgen $dir/res; do
        [ -e $d/$id.desktop ] && { install -m644 $d/$id.desktop $stage/usr/share/applications/; break; }
    done
    for d in $dir/target/xdgen $dir/res; do
        [ -e $d/$id.metainfo.xml ] && { install -m644 $d/$id.metainfo.xml $stage/usr/share/metainfo/; break; }
    done
done

# look
cp -a /w/art/out/icons/. $stage/usr/share/icons/
install -Dm644 /w/art/out/logo.svg $stage/usr/share/icons/hicolor/scalable/apps/ween-logo.svg
cp $stage/usr/share/icons/hicolor/scalable/apps/{ween-logo,distributor-logo}.svg
cp $stage/usr/share/icons/Ween/scalable/apps/org.weenos.{Center,Studio}.svg $stage/usr/share/icons/hicolor/scalable/apps/
cp -a /w/art/out/cursors $stage/usr/share/ween/
cp -a /w/art/wallpapers $stage/usr/share/backgrounds/ween
install -Dm644 /w/art/out/logo.png $stage/usr/share/cockpit/branding/fedora-ween/logo.png
cp /usr/share/plymouth/themes/spinner/{bullet,capslock,entry,keyboard,keymap-render,lock}.png $stage/usr/share/plymouth/themes/ween/
cp /w/art/out/plymouth/*.png $stage/usr/share/plymouth/themes/ween/
echo "$VERSION" | sed 's/\.0$//' > $stage/usr/share/ween/version
# the defaults come from the same code that later changes them
XDG_CONFIG_HOME=/tmp/defaults HOME=/tmp/defaults-home $stage/usr/bin/ween defaults
cp -a /tmp/defaults/cosmic $stage/usr/share/ween/cosmic
install -Dm644 /k/public.asc $stage/etc/pki/rpm-gpg/RPM-GPG-KEY-ween
chown -R 0:0 $stage

rm -rf /w/out/rpms && mkdir -p /w/out/rpms
export GNUPGHOME=/k
rpmbuild -bb --quiet -D "stage $stage" -D "rel $REL" -D "_rpmdir /w/out/rpms" -D "_rpmfilename %%{NAME}-%%{VERSION}-%%{RELEASE}.%%{ARCH}.rpm" \
    -D "_binary_payload w12.zstdio" /w/os/ween.spec
rpmbuild -bb --quiet -D "source_dir /c/prizma/prizma" -D "ver $(cat /c/prizma/version)" -D "_rpmdir /w/out/rpms" \
    -D "_rpmfilename %%{NAME}-%%{VERSION}-%%{RELEASE}.%%{ARCH}.rpm" -D "_binary_payload w12.zstdio" /w/os/prizma.spec
rpmsign --addsign -D "_gpg_name Ween OS packages" /w/out/rpms/*.rpm > /dev/null
rpmkeys --import /k/public.asc
rpmkeys --checksig /w/out/rpms/*.rpm
ls -la /w/out/rpms
