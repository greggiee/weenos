#!/bin/bash
# Ween OS: a USB device that does not answer must not hold up the start.

check() {
    require_binaries "$systemdutildir/systemd-udevd" || return 1
    return 0
}

depends() {
    echo systemd-udevd
}

install() {
    local dir=$initdir/etc/systemd/system/systemd-udevd.service.d
    mkdir -p "$dir"
    # Only inside the boot image: the real system waits for its devices as always.
    printf '[Service]\nTimeoutStopSec=2\n' > "$dir/ween.conf"
    # Written by usb-boot on machines that lost time with such a device. The way of asking that a
    # broken device answers with ten seconds of silence is left out until the system is up.
    if [[ -e ${dracutsysrootdir-}/etc/ween/usb-fast ]]; then
        echo "ExecStartPre=-/bin/sh -c 'echo N > /sys/module/usbcore/parameters/use_both_schemes'" >> "$dir/ween.conf"
    fi
}
