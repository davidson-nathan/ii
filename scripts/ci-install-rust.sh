#!/usr/bin/env bash
# Install Rust via official rustup, using rust-toolchain.toml as the sole pin.
#
# Usage:
#   scripts/ci-install-rust.sh                     # channel + components from rust-toolchain.toml
#   scripts/ci-install-rust.sh x86_64-unknown-linux-musl   # also add target(s)
#
# After this runs in GitHub Actions, cargo/rustc are on PATH for later steps.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if [[ ! -f "${ROOT}/rust-toolchain.toml" ]]; then
  echo "error: rust-toolchain.toml not found at ${ROOT}" >&2
  exit 1
fi

CARGO_BIN="${CARGO_HOME:-$HOME/.cargo}/bin"

if ! command -v rustup >/dev/null 2>&1; then
  echo "Installing rustup (no default toolchain; pin comes from rust-toolchain.toml)..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y \
    --profile minimal \
    --default-toolchain none
fi

export PATH="${CARGO_BIN}:${PATH}"

# Make cargo/rustc available to subsequent GitHub Actions steps.
if [[ -n "${GITHUB_PATH:-}" ]]; then
  echo "${CARGO_BIN}" >> "${GITHUB_PATH}"
fi

# Resolve and install the toolchain override from rust-toolchain.toml
# (channel, profile, components such as rustfmt/clippy).
echo "Installing toolchain from rust-toolchain.toml..."
# First rustc/cargo call triggers rustup to install the directory override.
rustc --version
cargo --version

# Ensure fmt/clippy even if an older rustup ignored [toolchain].components.
if ! command -v rustfmt >/dev/null 2>&1; then
  echo "Adding component: rustfmt"
  rustup component add rustfmt
fi
if ! rustup component list --installed 2>/dev/null | grep -q '^clippy'; then
  echo "Adding component: clippy"
  rustup component add clippy
fi

# Optional extra targets (e.g. musl for static Linux builds).
for target in "$@"; do
  echo "Adding target: ${target}"
  rustup target add "${target}"
done

rustfmt --version
cargo clippy --version

echo "Active toolchain:"
rustup show active-toolchain
echo "Rust install complete."
