# Testing Guide

## Taxonomy

| Kind | Where | Default run | Notes |
| --- | --- | --- | --- |
| **Unit** | `src/**` `#[cfg(test)]` | Yes | Pure rules, parsers, isolated temp I/O |
| **Contract** | `tests/contracts/`, contract-style `tests/*.rs` | Yes | Command construction, migrations, history |
| **Workflow** | `tests/workflows/`, `tests/workflow_*.rs` | Yes | install/remove/undo/redo with fakes |
| **System** | `tests/system/`, `tests/system_tests.rs` | No (`#[ignore]`) | Distrobox only; never host PMs |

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

# System tests (opt-in Distrobox)
II_SYSTEM_TEST_YES=1 make test-system
# or: cargo test --features "cli,output-capture" -- --ignored
```

## Safety (mandatory)

- **Never** run native install/uninstall against the host package manager
- System tests must verify Distrobox target identity before package commands
- Every system `ii` invocation uses unique temporary config, cache, data, state, and database paths
- Allowlisted packages only; cleanup after success and failure
- Default CI must not invoke system tests or pull container images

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
├── system/             # preferred for Distrobox suites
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
| Real apt/pacman/dnf/zypper lifecycle | System (ignored, Distrobox) |

## Database contracts

Schema and forward-compatibility contracts live at the top level of `tests/` (Cargo discovers `tests/*.rs`):

| Test binary | Protects |
| --- | --- |
| `schema_init_contract` | Current schema apply, `SCHEMA_VERSION` stamp, pragmas |
| `migrations_contract` | Idempotent init / reopen (legacy name; no multi-gen runner) |
| `extra_column_roundtrip_contract` | `extra` JSON + reserved columns round-trip |
| `enum_forward_compat_contract` | Unknown enum values read as `Unknown(String)` |

Pre-release: there is **no** upgrade path from older alpha DBs. Delete and recreate `ii.db` if needed. See `dev/docs/database.md`.

**How to add a DB field without a table change:** extend the typed `*Extra` struct and serde mapping.

**How to add an enum variant:** register in `enum_registry.rs` and the Rust enum.

## Maintenance

- Table-driven cases for command families and policy boundaries
- Name tests after the rule under test
- Inventory notes: `dev/docs/test-baseline.md`
- System runbook: `dev/docs/distrobox-system-tests.md`
- Database policy: `dev/docs/database.md`

Last reviewed: 2026-07-17
