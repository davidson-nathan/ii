# Testing Guide for ii

## Taxonomy

| Kind | Where | Default run | Notes |
|---|---|---|---|
| **Unit** | `src/**` `#[cfg(test)]` | Yes | Pure rules, parsers, isolated temp I/O |
| **Contract** | `tests/contracts/` | Yes | Backend command construction, migrations, history |
| **Workflow** | `tests/workflows/` | Yes | install/remove/undo/redo with fake executors |
| **System** | `tests/system/` | No (`#[ignore]`) | Distrobox only; never host package managers |

Classify any new test by the boundary it protects. Location should match the taxonomy.

## Running tests

```bash
# Default suite (unit + contract + workflow)
cargo test --features "cli,output-capture"
cargo nextest run --profile default
make test

# Library unit tests only
cargo test --lib --features "cli,output-capture"

# Named integration targets
cargo test --test backend_commands --features "cli,output-capture"
cargo test --test install_remove --features "cli,output-capture"

# System tests (opt-in; disposable Distrobox containers required)
cargo test --features "cli,output-capture" -- --ignored
```

## Safety policy (mandatory)

- **Never** run native install/uninstall tests against the host package manager.
- System tests must verify Distrobox target identity before any package command.
- Every system `ii` invocation uses unique temporary config, cache, data, state, and database paths.
- Allowlisted packages only; cleanup after success and failure.
- Default CI must not invoke system tests or pull container images.

## Test philosophy

**Test business logic, not framework wiring.**

- Do test: parsing, validation, install-mode policy, command construction, history consistency, workflow success/failure.
- Do not test: Clap field population alone, FFI numeric constant copies, documented no-ops, Default/getter boilerplate.

## Layout

```text
tests/
├── contracts/
│   ├── backend_commands.rs
│   ├── migrations.rs
│   └── transaction_history.rs
├── workflows/
│   ├── install_remove.rs
│   ├── undo_redo.rs
│   └── source_lifecycle.rs
├── system/
│   ├── common.rs
│   ├── native_lifecycle.rs
│   └── privilege.rs
└── TESTING_GUIDE.md
```

Legacy files under `tests/integration/` and top-level `tests/integration_*.rs` may remain until relocated into contracts/workflows/system.

## Fixtures and helpers

- Prefer `src/test_utils.rs` under `#[cfg(test)]` for shared temp DB and environment helpers.
- Multi-module fixtures may live under `tests/fixtures/` while migration is incomplete.
- No global environment mutation without automatic cleanup (RAII guard or drop).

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
|---|---|
| Parser / pure policy | Unit next to source |
| PM command vector or privilege flag | Contract |
| Multi-step install/remove/undo | Workflow |
| Real apt/pacman/dnf/zypper lifecycle | System (ignored, Distrobox) |

## Maintenance

- Use table-driven cases for command families and policy boundaries.
- Name tests after the rule under test, not the input permutation alone.
- Document replacement mapping when removing redundant tests (`dev/docs/test-baseline.md`).

**Current inventory (2026-07-17):** ~480 lib unit tests; ~7 contract; ~5 workflow; ~20 legacy integration; 7 ignored system tests. See `dev/docs/test-baseline.md`. Further consolidation toward 380–420 remains optional for a later pass.

Last reviewed: 2026-07-17
