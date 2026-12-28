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
    fixture_dir=$(mktemp -d)
    mkdir -p "$fixture_dir/bin"
    printf '#!/bin/sh\necho smoke\n' > "$fixture_dir/bin/bat"
    chmod +x "$fixture_dir/bin/bat"
    tar -czf "$fixture_dir/tool.tar.gz" -C "$fixture_dir" bin
    checksum=$(sha256sum "$fixture_dir/tool.tar.gz" | cut -d ' ' -f 1)
    python3 - "$fixture_dir" <<'PY' &
import http.server, os, sys
from functools import partial
directory = sys.argv[1]
server = http.server.HTTPServer(('127.0.0.1', 0), partial(http.server.SimpleHTTPRequestHandler, directory=directory))
with open(os.path.join(directory, 'port'), 'w') as port:
    port.write(str(server.server_port))
server.serve_forever()
PY
    server_pid=$!
    trap 'kill "$server_pid" 2>/dev/null || true' EXIT
    for _ in {1..100}; do
      [[ -s "$fixture_dir/port" ]] && break
      kill -0 "$server_pid"
      sleep 0.1
    done
    test -s "$fixture_dir/port"
    port=$(cat "$fixture_dir/port")
    for kind in git url; do
      HOME=$(mktemp -d)
      export HOME XDG_CONFIG_HOME="$HOME/config" XDG_CACHE_HOME="$HOME/cache" \
        XDG_DATA_HOME="$HOME/data" XDG_STATE_HOME="$HOME/state"
      args=(--user --yes --non-interactive)
      if [[ $kind == git ]]; then
        spec=git:https://github.com/sharkdp/bat
      else
        spec="url:http://127.0.0.1:$port/tool.tar.gz"
      fi
      extra=()
      if [[ $kind == url ]]; then
        extra=(--name bat --checksum "$checksum")
      else
        extra=(--format tar.gz)
      fi
      II_ALLOW_HTTP=1 timeout -k 10s 5m ii "${args[@]}" install "$spec" --slot smoke --cli "${extra[@]}"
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
