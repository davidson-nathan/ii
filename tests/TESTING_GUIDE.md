# Testing Guide

## Taxonomy

| Kind | Where | Default run | Notes |
| --- | --- | --- | --- |
| **Unit** | `src/**` `#[cfg(test)]` | Yes | Pure rules, parsers, isolated temp I/O |
| **Contract** | `tests/contracts/`, contract-style `tests/*.rs` | Yes | Command construction, migrations, history |
| **Workflow** | `tests/workflows/`, `tests/workflow_*.rs` | Yes | install/remove/undo/redo with fakes |
| **System** | `tests/system/`, `tests/system_tests.rs` | No (`#[ignore]`) | Docker only; never host PMs |

Classify new tests by the boundary they protect.

## Running tests

```bash
# Default suite (unit + contract + workflow style)
cargo test --features "cli,output-capture"
cargo nextest run --profile default
make test

# Library unit tests only
cargo test --lib --features "cli,output-capture"

# Named targets (examples)
cargo test --test backend_commands --features "cli,output-capture"
cargo test --test workflow_install_remove --features "cli,output-capture"

# Docker (one suite, all native suites, or external downloads)
make test-debian
make test-docker
make test-sources
```

## Docker runbook

Install Docker Engine with a working Linux daemon. Run from the repository root.
The runner accepts `quality`, `debian`, `ubuntu`, `arch`, `fedora`, `all`,
`sources` and `build` (prepare all four native images). For example,
`bash scripts/docker-test.sh arch` builds the current checkout and runs the
Arch library tests and htop lifecycle. Use `make test-quality` for offline
formatting, lint and default tests after image construction. Standard
`make test` needs only Cargo. Native features include Flatpak linkage.
Full desktop, FUSE and service activation are outside this suite.

The build context includes working-tree sources and fixtures. Docker caches
the toolchain layer per distro. Image builds need Rust and distro repositories.
Run trusted checkouts only. Never run package commands directly on the host.
Each lifecycle runs as container root with a disposable filesystem, no host
mounts and no elevated Docker privileges. The harness checks the image marker,
OS identity and initially absent htop, then verifies dry run, install, removal
and SQLite history. A timeout or failed assertion fails the job. Inspect the
step output and rerun the same target locally. Rebuild stale package indexes
with `docker build --pull --no-cache -f docker/Dockerfile --target toolchain
--build-arg DISTRO=debian .` before retrying the matching suite.

Git and URL smoke tests use separate temporary homes as an unprivileged user
and download real GitHub releases. The URL fixture requires x86_64.
PRs run the native matrix. Weekly and manual runs include external sources.
Use the manual selector for a single target. Image tags track upstream
updates, so record the resolved image digest when investigating regressions.

## Philosophy

**Test business logic, not framework wiring.**

- Do test: parsing, validation, install-mode policy, command construction, history consistency, workflow success/failure
- Do not test: Clap field population alone, FFI numeric constant copies, documented no-ops, Default/getter boilerplate

## Layout

The top-level `tests/*_contract.rs` and `tests/workflow_*.rs` layout is **blessed** for this repository until a dedicated migration PR relocates files. Both `tests/contracts/` and `tests/workflows/` remain preferred homes for *new* tests; existing top-level files stay valid and are collected by Cargo as integration tests.

```text
tests/
├── contracts/          # preferred for new contract tests
│   # preferred for new contracts; also: tests/cli_command_surface.rs (public CLI grammar)
├── workflows/          # preferred for new multi-step workflows
├── system/             # preferred for Docker suites
├── integration/        # legacy helpers
├── fixtures/           # multi-module fixtures (legacy path)
├── *contract*.rs       # existing top-level contracts (blessed)
├── workflow_*.rs       # existing top-level workflows (blessed)
├── system_tests.rs     # system entry (ignored by default)
└── TESTING_GUIDE.md
```

Prefer `src/test_utils.rs` (`#[cfg(test)]`) for shared helpers. No global env mutation without automatic cleanup.

## Writing workflow tests

```rust
#[test]
fn install_records_history_on_success() {
    // Arrange: temp config, temp SQLite, fake executor
    // Act: call app workflow entry points
    // Assert: package status, history, transaction journal
}
```

## When to add tests

| Change | Prefer |
| --- | --- |
| Parser / pure policy | Unit next to source |
| PM command vector or privilege flag | Contract |
| Multi-step install/remove/undo | Workflow |
| Real apt/pacman/dnf lifecycle | System (ignored, Docker) |

## Database contracts

Schema and forward-compatibility contracts live at the top level of `tests/` (Cargo discovers `tests/*.rs`):

| Test binary | Protects |
| --- | --- |
| `schema_init_contract` | Current schema apply, `SCHEMA_VERSION` stamp, pragmas |
| `migrations_contract` | Idempotent init / reopen (legacy name; no multi-gen runner) |
| `extra_column_roundtrip_contract` | `extra` JSON + reserved columns round-trip |
| `enum_forward_compat_contract` | Unknown enum values read as `Unknown(String)` |

Database opening uses the migration service. Test schema upgrades with isolated databases and verify that the pre-upgrade backup is retained. A downgrade can discard verification records; test it only with disposable database fixtures.

**How to add a DB field without a table change:** extend the typed `*Extra` struct and serde mapping.

**How to add an enum variant:** register in `enum_registry.rs` and the Rust enum.

## Maintenance

- Table-driven cases for command families and policy boundaries
- Name tests after the rule under test
- Inventory notes: `dev/docs/test-baseline.md`
- System runbook above
- Database policy: `dev/docs/database.md`
