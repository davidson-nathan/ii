#!/usr/bin/env bash
set -euo pipefail
source /etc/os-release
case "$ID" in
  debian|ubuntu)
    apt-get update
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      build-essential curl ca-certificates git pkg-config liblzma-dev libdpkg-dev \
      libflatpak-dev libostree-dev libglib2.0-dev passwd file
    ;;
  arch)
    pacman -Syu --noconfirm --needed base-devel git flatpak xz curl ca-certificates
    ;;
  fedora)
    dnf install -y gcc gcc-c++ make git pkgconf-pkg-config xz-devel rpm-devel \
      flatpak-devel ostree-devel glib2-devel ca-certificates shadow-utils file
    ;;
  *) exit 2 ;;
esac
useradd -m tester
printf '%s' "$ID" > /opt/ii/distro
