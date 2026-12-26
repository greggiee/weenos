# The Ween packages and the settings of a live system on top of the base (os/Containerfile)
FROM localhost/ween-base AS packages
COPY os/packages.txt /tmp/
COPY os/overlay/usr/share/dnf5/libdnf.conf.d/60-ween.conf /usr/share/dnf5/libdnf.conf.d/
RUN --mount=type=cache,target=/var/cache/libdnf5 \
    dnf -y swap --setopt=keepcache=True --allowerasing "$(rpm -qa --qf '%{name}' 'fedora-release-identity-*')" fedora-release-identity-cosmic && \
    dnf -y swap --setopt=keepcache=True --allowerasing fedora-logos generic-logos && \
    grep -v '^#' /tmp/packages.txt | tr '\n' '\0' | xargs -0 dnf -y install --setopt=keepcache=True --allowerasing && \
    rm -f /tmp/packages.txt

FROM packages AS system
COPY out/rpms /tmp/rpms
RUN --mount=type=cache,target=/var/cache/libdnf5 \
    dnf -y install --setopt=localpkg_gpgcheck=0 /tmp/rpms/*.rpm && rm -rf /tmp/rpms && \
    rpm -e firefox firefox-langpacks
COPY os/live/ /
RUN set -e; \
    echo uninitialized > /etc/machine-id; \
    passwd -d root; passwd -l root; \
    systemctl set-default graphical.target; \
    systemctl enable cosmic-greeter.service NetworkManager.service firewalld.service bluetooth.service tuned.service tuned-ppd.service livesys.service livesys-late.service fstrim.timer; \
    systemctl disable cups.service sssd.service || true; \
    systemctl mask flatpak-add-fedora-repos.service; \
    sed -i 's/^livesys_session=.*/livesys_session="ween"/' /etc/sysconfig/livesys; \
    grep -q ween /etc/sysconfig/livesys || echo 'livesys_session="ween"' >> /etc/sysconfig/livesys; \
    semanage boolean -N -m --on selinuxuser_execmod; \
    find /var/log -type f -delete; \
    echo LANG=en_US.UTF-8 > /etc/locale.conf; \
    rm -rf /var/cache/* /var/lib/dnf/repos /tmp/* /root/.cache /etc/yum.repos.d/_copr*; \
    rm -f /boot/initramfs-* /var/lib/systemd/random-seed /etc/ssh/ssh_host_*; \
    rpm -qa --qf '[%{FILEMODES:octal} %{FILEUSERNAME} %{FILEGROUPNAME} %{FILENAMES}\n]' | grep '^4.* /var/' | sort -k4 | \
        while read -r mode user group dir; do [ -e "$dir" ] || install -d -m "${mode: -4}" -o "$user" -g "$group" "$dir"; done; \
    test -e /usr/local/share/cosmic/com.system76.CosmicComp/v1/ween; grep -q 'Ween OS' /etc/os-release; test -d /var/log/tuned

# the initramfs that finds the live system on a stick or disc
FROM system AS live
RUN kernel=$(ls /lib/modules | sort -V | tail -1); \
    dracut --no-hostonly --add "dmsquash-live plymouth" --force-drivers "erofs overlay loop" --kver "$kernel" --reproducible -f /initrd.img && ls -la /initrd.img
