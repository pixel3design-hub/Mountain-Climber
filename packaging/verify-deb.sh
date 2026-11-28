#!/usr/bin/env bash
# Runs inside a debian container with the repo mounted at /src.
set -euo pipefail
apt-get update -qq
apt-get install -y --no-install-recommends \
    build-essential libc6-dev pkg-config dpkg-dev curl ca-certificates \
    libxkbcommon-dev libwayland-dev >/dev/null
if ! command -v cargo >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal >/dev/null
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
fi
cd /src
cargo install cargo-deb --locked >/dev/null 2>&1 || true
cargo build --release --locked
cargo deb --no-build
echo "== contents"
dpkg -c target/debian/*.deb
echo "== install test"
dpkg -i target/debian/*.deb || apt-get -f install -y
/usr/bin/mountain-climber --version
echo "DEB OK"
