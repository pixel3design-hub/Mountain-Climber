#!/usr/bin/env bash
# Runs inside a fedora container with the repo mounted at /src.
set -euo pipefail
dnf -y install cargo gcc pkgconf-pkg-config rpm-build libxkbcommon-devel wayland-devel 2>&1 | tail -1
cd /src
cargo install cargo-generate-rpm --locked >/dev/null 2>&1 || true
cargo build --release --locked
cargo generate-rpm
echo "== contents"
rpm -qpl target/generate-rpm/*.rpm
echo "== install test"
rpm -ivh --test --ignorearch --nodeps target/generate-rpm/*.rpm
echo "RPM OK"
