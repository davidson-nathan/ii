#!/usr/bin/env bash
# shellcheck disable=SC1091
set -euo pipefail
cd /work

distro=${1:?Expected distro}
tag=${GITHUB_REF_NAME:?Expected release tag}
export GITHUB_WORKSPACE=/work CARGO_TARGET_DIR=/tmp/ii-target
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=safe.directory GIT_CONFIG_VALUE_0=/work
export DEBIAN_FRONTEND=noninteractive
mkdir -p /work/release-assets

case "$distro" in
  arch)
    pacman -Syu --noconfirm --needed bash coreutils tar gzip curl ca-certificates git
    pacman -Syu --noconfirm --needed pacman-contrib base-devel perl clang flatpak zstd libarchive
    features=flatpak,alpm,generated
    ;;
  debian|ubuntu)
    apt-get update
    apt-get install -y bash coreutils tar gzip curl ca-certificates git \
      pkg-config libssl-dev libclang-dev build-essential libdpkg-dev libmd-dev \
      libflatpak-dev libostree-dev libglib2.0-dev liblzma-dev libzstd-dev libarchive-dev dpkg-dev
    features=flatpak,dpkg,generated
    ;;
  fedora)
    dnf install -y bash coreutils tar gzip curl ca-certificates findutils git \
      gcc gcc-c++ make perl-core clang-devel pkg-config openssl-devel rpm-devel \
      flatpak-devel ostree-devel glib2-devel xz-devel libzstd-devel libarchive-devel rpm-build
    features=flatpak,rpm,generated
    ;;
  musl)
    apt-get update
    apt-get install -y bash git curl ca-certificates tar gzip build-essential perl \
      pkg-config musl-tools musl-dev clang libclang-dev
    features=generated
    ;;
  *) echo "Unknown release distro: $distro" >&2; exit 2 ;;
esac

if [[ $distro == musl ]]; then
  bash scripts/ci-install-rust.sh x86_64-unknown-linux-musl
else
  bash scripts/ci-install-rust.sh
fi
source "$HOME/.cargo/env"
bash scripts/generate_version.sh

if [[ $distro == musl ]]; then
  # bindgen needs Clang's builtin headers and the target's musl headers.
  clang_resource_dir=$(clang -print-resource-dir)
  test -r "$clang_resource_dir/include/stddef.h"
  test -r /usr/include/x86_64-linux-musl/stdlib.h
  export BINDGEN_EXTRA_CLANG_ARGS_x86_64_unknown_linux_musl="-resource-dir=$clang_resource_dir -isystem /usr/include/x86_64-linux-musl"
  CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=musl-gcc \
    CC_x86_64_unknown_linux_musl=musl-gcc \
    cargo build --release --locked --features "$features" --target x86_64-unknown-linux-musl
  output="$CARGO_TARGET_DIR/x86_64-unknown-linux-musl/release"
  strip "$output/ii"
  archive="ii-${tag}-x86_64-linux.tar.gz"
else
  cargo build --release --locked --features "$features"
  output="$CARGO_TARGET_DIR/release"
  strip "$output/ii"
  case "$distro" in
    arch) II_RELEASE_TAG="$tag" bash scripts/build_arch_pkg.sh "$output/ii" "$output" ;;
    debian) II_RELEASE_TAG="$tag" bash scripts/build_debian_pkg.sh "$output/ii" "$output" debian ;;
    ubuntu) II_RELEASE_TAG="$tag" bash scripts/build_ubuntu_pkg.sh "$output/ii" "$output" ;;
    fedora) II_RELEASE_TAG="$tag" bash scripts/build_fedora_pkg.sh "$output/ii" "$output" ;;
  esac
  archive="ii-${tag}-$(uname -m)-${distro}.tar.gz"
fi
tar -czf "$output/$archive" -C "$output" ii
shopt -s nullglob
packages=()
case "$distro" in
  arch) packages=("$output"/ii-"${tag}"-*-arch.pkg.tar.zst) ;;
  debian|ubuntu) packages=("$output"/ii-"${tag}"-*"-${distro}.deb") ;;
  fedora) packages=("$output"/ii-"${tag}"-*-fedora.rpm) ;;
esac
if [[ $distro != musl && ${#packages[@]} != 1 ]]; then
  echo "Expected one package for $distro, found ${#packages[@]}" >&2
  exit 1
fi
cp -- "$output/$archive" "${packages[@]}" /work/release-assets/
