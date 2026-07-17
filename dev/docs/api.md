# API Map (internal)

Sketch of important types and modules. **Source of truth is the Rust code**; signatures here can drift. Prefer rustdoc and `rg` when implementing.

## Entry and layers

| Area | Path |
| --- | --- |
| Binary | `src/main.rs` |
| Library root | `src/lib.rs` |
| CLI (clap, shortcuts) | `src/cli/` |
| Workflows | `src/app/workflow/` |
| Package sources | `src/app/{native,cross,git,tar,url,appimage,flatpak}/` |
| Shared app helpers | `src/app/common/` |
| Backends | `src/backends/` |
| Core (history, DAL, schema) | `src/core/` |
| Infra | `src/infra/` |
| Config | `src/config/` |
| Security / worker | `src/security/`, `src/worker/` |

Full tree: [architecture.md](architecture.md).

## Config

**Location:** `src/config/` (`types.rs`, `paths.rs`, `policy.rs`, `loading.rs`)

```rust
pub enum ConfigMode { System, User }

pub struct Config {
    // paths, cache, theme, spinner, dry_run, mode, worker_user, ...
}

impl Config {
    pub fn new() -> Result<Self>
    pub fn system() -> Result<Self>
    pub fn with_mode(mode: ConfigMode) -> Result<Self>
}
```

```rust
pub enum RepoType { /* deb, rpm, tarball, zst, ... */ }

pub struct RepoConfig {
    pub name: String,
    pub repo_type: RepoType,
    pub url: String,
    pub enabled: bool,
    pub key_url: Option<String>,
    // type-specific fields in TOML tables
}
```

Package blocklist: `src/config/policy.rs` (`PackagePolicy`).

## Errors

**Location:** `src/core/errors.rs`

Domain errors via `IiError` / `Result`. Prefer explicit variants over panics in library code.

## History and transactions

| Concern | Path |
| --- | --- |
| History API | `src/core/history.rs` |
| Schema / migrations-in-schema | `src/core/schema.rs` |
| Transactions | `src/core/transaction.rs`, `transaction_manager.rs` |
| DAL | `src/core/dal/` |
| Models | `src/core/models/` |

Undo/redo orchestration: `src/app/workflow/` and package-specific `undo` modules.

## Package source modules

Each of `native`, `cross`, `git`, `tar`, `url`, `appimage`, `flatpak` under `src/app/` typically exposes install/remove (and update where applicable). Callers should enter through **workflows** when handling CLI commands.

| Source | App module | Backend notes |
| --- | --- | --- |
| Native | `app/native` | `backends/native`, `backends/cli` |
| Cross | `app/cross` | `backends/cross` |
| Git | `app/git` | release APIs + download infra |
| Tar | `app/tar` | `backends/tarball` |
| URL | `app/url` | shared download/extract |
| AppImage | `app/appimage` | managed storage + launcher |
| Flatpak | `app/flatpak` | `backends/flatpak` (CLI) |

## Native backend

**Location:** `src/backends/native/`

- Distro detection: `detect.rs`
- Executor facade: production path shells out (CLI)

Experimental FFI: `src/backends/libs/`. Not runtime-selected today. See [backend-status.md](backend-status.md).

## Cross repos

**Location:** `src/backends/cross/`

Repo metadata parse, download, and distro-specific install routing (Arch conversion, same-family native).

## Infra

| Concern | Path |
| --- | --- |
| HTTP download / verify | `src/infra/download.rs` |
| Archives | `src/infra/archive.rs` |
| GPG | `src/infra/gpg.rs` |
| Progress UI helpers | `src/infra/progress/` |
| Paths / temp | `src/infra/path.rs`, `temp.rs` |

## CLI surface

**Location:** `src/cli/`

- Argument definitions: `mod.rs`
- Shortcut expansion (`git:`, `app:`, empty type selectors): `shortcuts.rs`
- Handlers: `commands/`
- Output/theme: `output.rs`, `theme.rs`, `render/`

## Common helpers

**Location:** `src/app/common/`

Slots, refresher, updater, cleanup, sandbox_fix, service_detect, conflict helpers.

## Builder

**Location:** `src/builder/`

PKGBUILD generation and makepkg integration for Arch cross-format conversion.

## How to extend

1. Prefer a new function in the owning `app/<source>/` module.
2. Wire CLI through `app/workflow` rather than calling backends from `cli` directly.
3. Record history via existing transaction/history APIs.
4. Add unit or contract tests; no host PM mutation in default suite.

Last reviewed: 2026-07-17
