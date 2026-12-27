#!/usr/bin/env bash
set -euo pipefail
[[ -f /.dockerenv && -f /opt/ii/features ]] || exit 2
features=$(cat /opt/ii/features)
export CARGO_NET_OFFLINE=true
case "$1" in
  quality)
    cargo fmt --all -- --check
    cargo clippy --locked --all-targets --features "$features" -- -D warnings
    cargo test --locked --features "$features"
    ;;
  sources)
    [[ $(id -u) != 0 && $(uname -m) == x86_64 ]] || exit 2
    for kind in git url; do
      HOME=$(mktemp -d)
      export HOME XDG_CONFIG_HOME="$HOME/config" XDG_CACHE_HOME="$HOME/cache" \
        XDG_DATA_HOME="$HOME/data" XDG_STATE_HOME="$HOME/state"
      args=(--user --yes --non-interactive)
      if [[ $kind == git ]]; then
        spec=git:https://github.com/sharkdp/bat
      else
        spec=url:https://github.com/sharkdp/bat/releases/download/v0.25.0/bat-v0.25.0-x86_64-unknown-linux-gnu.tar.gz
      fi
      extra=()
      if [[ $kind == url ]]; then extra=(--name bat); fi
      timeout -k 10s 5m ii "${args[@]}" install "$spec" --slot smoke "${extra[@]}"
      timeout -k 10s 2m ii "${args[@]}" remove bat@smoke
    done
    ;;
  debian|ubuntu|arch|fedora)
    [[ $(cat /opt/ii/distro) == "$1" ]] || exit 2
    cargo clippy --locked --all-targets --features "$features" -- -D warnings
    cargo test --locked --features "$features" --lib
    export II_DOCKER_TARGET="$1"
    lifecycle=(cargo test --locked --features "$features" --test system_tests -- --ignored --exact native_lifecycle)
    "${lifecycle[@]}" --list | grep -Fx 'native_lifecycle: test'
    timeout -k 15s 10m "${lifecycle[@]}" --nocapture
    ;;
  *) exit 2 ;;
esac
