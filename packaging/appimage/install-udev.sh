#!/bin/sh
# The pad and /dev/uinput need udev rules, and those go in /etc: an AppImage
# cannot install them by itself. Run this once.
set -eu
dir=$(dirname "$(readlink -f "$0")")
rule="$dir/usr/lib/udev/rules.d/99-mountain-climber.rules"
if [ ! -f "$rule" ]; then
    echo "regola non trovata dentro l'AppImage: $rule" >&2
    exit 1
fi
echo "installo $rule in /etc/udev/rules.d/"
sudo install -Dm644 "$rule" /etc/udev/rules.d/99-mountain-climber.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=usb --attr-match=idVendor=3282
sudo udevadm trigger --subsystem-match=hidraw
sudo udevadm trigger --subsystem-match=misc --sysname-match=uinput
echo "fatto: scollega e ricollega il pad una volta"
