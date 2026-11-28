#!/usr/bin/env bash
# Builds the AppImage from an already compiled binary.
#
#   ./packaging/build-appimage.sh [--binary PATH] [--out PATH]
#
# No library bundling: an iced app wants libxkbcommon, libwayland and the GPU
# driver of the machine it runs on, and bundling those is the classic way to
# ship an AppImage that only works on the builder's laptop.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
binary="$root/target/release/mountain-climber"
out="$root/target/Mountain-Climber-x86_64.AppImage"

while [ $# -gt 0 ]; do
    case "$1" in
        --binary) binary="$2"; shift 2 ;;
        --out) out="$2"; shift 2 ;;
        *) echo "argomento sconosciuto: $1" >&2; exit 1 ;;
    esac
done

if [ ! -x "$binary" ]; then
    echo "binario non trovato: $binary (esegui cargo build --release)" >&2
    exit 1
fi

appdir="$root/target/appimage/MountainClimber.AppDir"
rm -rf "$appdir"
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" \
         "$appdir/usr/share/icons/hicolor/256x256/apps" "$appdir/usr/lib/udev/rules.d"

install -m755 "$binary" "$appdir/usr/bin/mountain-climber"
install -m644 "$root/resources/icons/mountain-climber.png" "$appdir/mountain-climber.png"
install -m644 "$root/resources/icons/mountain-climber.png" \
    "$appdir/usr/share/icons/hicolor/256x256/apps/mountain-climber.png"
install -m644 "$root/resources/mountain-climber.desktop" "$appdir/mountain-climber.desktop"
install -m644 "$root/resources/99-mountain-climber.rules" \
    "$appdir/usr/lib/udev/rules.d/99-mountain-climber.rules"
install -m755 "$root/packaging/appimage/AppRun" "$appdir/AppRun"
install -m755 "$root/packaging/appimage/install-udev.sh" "$appdir/install-udev.sh"

tool=${APPIMAGETOOL:-appimagetool}
if ! command -v "$tool" >/dev/null 2>&1; then
    echo "appimagetool non trovato: scaricalo o imposta APPIMAGETOOL" >&2
    exit 1
fi

rm -f "$out"
ARCH=${ARCH:-x86_64} "$tool" --no-appstream "$appdir" "$out"
echo "$out"
