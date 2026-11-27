#!/bin/sh
if command -v udevadm >/dev/null 2>&1; then
    udevadm control --reload-rules || true
    udevadm trigger --subsystem-match=usb --attr-match=idVendor=3282 || true
    udevadm trigger --subsystem-match=hidraw || true
    udevadm trigger --subsystem-match=misc --sysname-match=uinput || true
fi
exit 0
