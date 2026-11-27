CARGO ?= cargo
PODMAN ?= podman
# The agent environment exports a proxy on 127.0.0.1, which is the container
# itself. Drop it so package managers reach the network directly.
NO_PROXY_ENV = env -u HTTP_PROXY -u HTTPS_PROXY -u NO_PROXY -u http_proxy -u https_proxy -u no_proxy
CONTAINER_FLAGS = --rm --env HTTP_PROXY= --env HTTPS_PROXY= -v $$PWD:/src:Z -v $$HOME/.cargo/registry:/root/.cargo/registry:Z -w /src

.DEFAULT_GOAL := build

build:
	$(CARGO) build --release

run:
	$(CARGO) run

test:
	$(CARGO) test

fmt:
	$(CARGO) fmt

lint:
	$(CARGO) clippy --all-targets -- -D warnings

# Packages are assembled by the crates' own tooling; see packaging/.
package-deb:
	$(CARGO) build --release
	$(CARGO) deb

package-rpm:
	$(CARGO) build --release
	$(CARGO) generate-rpm

# AUR builds from the git tag, so nothing is produced on a non-Arch host.
package-aur:
	@echo "AUR: push tag v$$(sed -n 's/^version = \"\\(.*\\)\"/\\1/p' Cargo.toml | head -1), then publish packaging/PKGBUILD"
	@echo "Local check: make verify-aur"

# Each package is verified inside its own distribution, never on the host.
verify-rpm:
	$(NO_PROXY_ENV) $(PODMAN) run $(CONTAINER_FLAGS) fedora:latest bash packaging/verify-rpm.sh

verify-deb:
	$(NO_PROXY_ENV) $(PODMAN) run $(CONTAINER_FLAGS) debian:stable bash packaging/verify-deb.sh

verify-aur:
	$(NO_PROXY_ENV) $(PODMAN) run $(CONTAINER_FLAGS) archlinux:latest bash packaging/verify-aur.sh

verify-packages: verify-rpm verify-deb verify-aur

.PHONY: build run test fmt lint package-deb package-rpm package-aur verify-rpm verify-deb verify-aur verify-packages
