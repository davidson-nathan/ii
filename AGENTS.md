# ii Agent Guide

Use this file as the working contract for AI agents in this repo. Optimize for explicit, testable, rollback-safe changes.

## Mission

`ii` is a Linux-only universal package manager written in Rust 2021. It unifies native package managers and cross-distro package installs, with SQLite-backed state, Tokio async execution, and rollback/audit requirements.

## First Rules

- Read existing code before editing. Match local patterns.
- Prefer small, concrete changes over abstractions.
- Do not use `cargo` directly for normal build/test flows. Use `make`.
- Preserve rollback, auditability, and referential integrity.
- Prefer database state as authoritative; config files express user intent.

## Commands

Use these Make targets:

```bash
make build     # release build
make debug     # debug build
make test      # unit + integration tests
make check     # fmt + lint + test
make lint      # clippy
make fmt       # rustfmt
make run       # run from source
make clean     # remove build artifacts
make static    # musl build
```

Only use `make install` or `make uninstall` when the user explicitly asks.

## High-Value Code Areas

- `src/core/`: errors, schema, transactions, history, DAL
- `src/backends/`: native and cross-distro package manager logic
- `src/app/`: orchestration, planning, resolver, workflow
- `src/cli/`: clap commands and rendering
- `src/infra/`: download, archive, gpg, progress
- `src/builder/`: PKGBUILD/makepkg support
- `tests/`: TOML parsing and integration coverage

## Architectural Invariants

### State model

- Config files are editable input, not the source of truth.
- SQLite state is authoritative.
- Do not model relationships with package/repo names when an ID is available.
- Prefer integer foreign keys and DB-enforced constraints.

### Repository and key handling

- Repository definitions may exist on disk, but lifecycle and relationships belong in the DB.
- GPG key metadata belongs in the DB; key material also exists on disk.
- Keep filesystem artifacts and DB rows synchronized.

### Transactions and rollback

- Multi-step operations must be transactional.
- If external side effects happen after DB changes, add compensation logic.
- Changes that affect installs/removals should remain undoable through history or snapshots.
- Audit tables and manifests are part of the feature, not optional extras.

## Coding Rules

### Error handling

- Use `crate::core::errors::{IiError, Result}`.
- Return specific domain errors instead of generic failures when possible.

### Code Quality

- **FORBIDDEN**: Using `#[allow(dead_code)]` - All code must be used or removed.
- **FORBIDDEN**: Using `.clone()` without explicit necessity - Prefer references, borrowing, or restructuring code to avoid unnecessary clones.

### Data access

- Route DB changes through DAL types such as `RepositoryManager`.
- Keep FK behavior explicit and test constraint boundaries.

### Async and execution

- Use Tokio patterns already present in the codebase.
- Prefer trait-based abstractions from `src/traits.rs` for commands, downloads, and extraction so code stays mockable.

### Logging

- Use `tracing`.
- Do not introduce `println!` or `eprintln!` in library code.

## Common Pitfalls

- Do not hardcode `apt`, `dnf`, `pacman`, etc. Use distro detection.
- Do not hardcode XDG or system paths. Use `Config`.
- Do not store repo references as free-form text where a FK should exist.
- Do not update only the filesystem or only the database when both represent the same resource.
- Do not skip failure-path tests for transactional code.

## Testing Expectations

- Use `tempfile` for temp dirs/files.
- Mock external effects through traits.
- Cover error paths, not only success paths.
- Prefer in-memory SQLite for DB tests where practical.
- Run `make fmt`, `make lint`, and `make test` after meaningful changes. Use `make check` when appropriate.

## Workflow

Before editing:

1. Identify the owning module.
2. Check whether the source of truth is config, DB, or both.
3. Trace rollback and audit implications.
4. Reuse existing patterns before introducing new ones.

After editing:

1. Format.
2. Lint.
3. Test.
4. Call out anything you could not verify.

## Reference Docs

- `docs/architecture/state-management.md`: state model and schema direction
- `docs/commands.md`: CLI behavior
- `docs/configuration.md`: config layout and paths
- `docs/roadmap.md`: planned work
- `.github/workflows/release.yml`: CI and release targets

## Decision Standard

When unsure, choose the more explicit design with stronger type safety, better auditability.
