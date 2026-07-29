#!/usr/bin/env bash
# CI quality gate: ensure cargo-audit is installed (crates.io only, pinned)
# and run a security advisory check against Cargo.lock.
#
# NOTE: If you bump CARGO_AUDIT_VERSION here, also update the cache key in
# .github/workflows/ci.yml (the "Cache cargo-audit" step).
#
# Pinned to a single exact version for reproducibility. Bump deliberately.
set -euo pipefail

CARGO_AUDIT_VERSION="0.22.2"

if ! command -v cargo-audit >/dev/null 2>&1; then
  echo "Installing cargo-audit ${CARGO_AUDIT_VERSION} from crates.io..."
  cargo install cargo-audit --locked --version "${CARGO_AUDIT_VERSION}"
fi

cargo audit
