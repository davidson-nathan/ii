# Architecture

Layered layout for the `ii` crate. Prefer this map over older path notes in plans.

## Layers

```
cli  →  app / workflow  →  core + backends  →  infra
```

| Layer | Role |
| --- | --- |
| `cli` | Clap args, prompts, themed output, command handlers |
| `app` | Source-specific install/remove/update + shared workflow |
| `backends` | PM executors, cross-repo parsers, experimental FFI |
| `core` | Models, history, transactions, DAL, schema |
| `infra` | Download, archive, progress, paths, temp, GPG |
| `config` / `security` / `worker` | Modes, privilege drop, unprivileged workers |

## Directory map

```
src/
├── main.rs, lib.rs
├── config/                 # Modes, paths, policy, loading
├── security/               # Identity, drop, ownership
├── sandbox.rs              # Sandboxed execution helpers
├── traits.rs, validation.rs
├── worker/                 # Privilege-dropped subprocess
├── cli/
│   ├── mod.rs              # Clap
│   ├── shortcuts.rs        # Type-prefix expand (git:, app:, ...)
│   ├── commands/           # install, remove, repo, tar, ...
│   ├── output.rs, prompts.rs, theme.rs
│   └── render/             # Progress UI
├── app/
│   ├── workflow/           # install, remove, update, refresh, undo, ...
│   ├── common/             # slots, refresher, updater, sandbox_fix, ...
│   ├── native/, cross/, git/, tar/, url/, appimage/, flatpak/
│   └── ...
├── backends/
│   ├── native/             # Distro detect + PM facade
│   ├── cli/                # Shell-out executor (production)
│   ├── libs/               # Experimental FFI (alpm, dpkg, rpm, flatpak)
│   ├── cross/              # DEB/RPM/ZST repo handling
│   ├── tarball/, flatpak/, git/, appimage/
│   └── ...
├── core/                   # errors, history, cache, transaction, schema, dal, models
├── builder/                # PKGBUILD / makepkg helpers
└── infra/                  # download, archive, gpg, progress, path, temp
```

Module names under `app/` own package-type behavior (types, install, remove, undo, output). Workflows in `app/workflow/` are the CLI entry orchestration.

## Design notes

### Smart routing (cross)

| Host | Package | Behavior |
| --- | --- | --- |
| Arch | `.zst` | Native pacman |
| Debian/Ubuntu | `.deb` | Native dpkg/apt |
| Fedora/RHEL | `.rpm` | Native dnf/rpm |
| Arch | `.deb` / `.rpm` | PKGBUILD convert → `pacman -U` |
| Other foreign | | Incomplete or error (see features matrix) |

### Repo management

| Distro family | Strategy |
| --- | --- |
| Arch | Official repos read-only in ii |
| Debian/Ubuntu | `add-apt-repository` wrapper |
| Fedora/RHEL | `dnf config-manager` |
| openSUSE | zypper |
| Cross-distro | Full management in `repos.d/` |

### Workflow orchestration

CLI handlers call `crate::app::workflow::*`, which resolve source type and delegate to `app::{native,cross,git,...}`.

### Import cheatsheet

| Purpose | Path |
| --- | --- |
| Install / remove / update / refresh | `crate::app::workflow::*` |
| Native / cross / git / tar / url / appimage / flatpak | `crate::app::{native,cross,git,tar,url,appimage,flatpak}::*` |
| Slots / cleanup / sandbox fix | `crate::app::common::*` |
| Config | `crate::config::*` |
| Security | `crate::security::*` |
| Worker | `crate::worker::*` |

## Backends

| Backend | Status |
| --- | --- |
| CLI shell-out (`backends/cli` + `backends/native` facade) | Production |
| `backends/libs/*` FFI | Experimental, not on runtime path |

`backends/native` re-exports / facades the CLI executor and owns distro detection. See [backend-status.md](backend-status.md).

Detection: `Distro::detect()` via `/etc/os-release`. Managers: apt, dnf, pacman, zypper, apk.

## History and undo

- SQLite history records install, remove, update, and related ops
- Undo/redo via action replay: install/remove reverse through the source handlers, updates replay the recorded before (undo) or after (redo) version through the source install path; native system-upgrade is skipped
- Schema may include snapshot tables for future use; no user-facing snapshot command today

## Privilege separation

When effective UID is 0:

1. **Controller** (root): orchestration, spawning workers
2. **Workers** (unprivileged, often `nobody` or `SUDO_USER`): downloads and extraction
3. **Sandbox** (bwrap / setpriv): builds such as makepkg

Guarantees:

- Workers verify they are not root before risky work
- Fail closed if drop tools are missing
- Mode flags: `--system`, `--user`, or auto (root → system)

Config:

| Mode | Config | Data |
| --- | --- | --- |
| System | `/etc/ii/` | `/var/lib/ii/` |
| User | `~/.config/ii/` | `~/.local/share/ii/` |

Details: [permissions.md](../../docs/reference/permissions.md), [permissions-matrix.md](permissions-matrix.md).

## Feature flags

| Feature | Default | Role |
| --- | --- | --- |
| `cli` | Yes (typical builds) | CLI execution path |
| `backend` | No | Compile all experimental FFI libs |
| `alpm` / `dpkg` / `rpm` / `flatpak` | No | Individual FFI |
| `output-capture` | No | Structured CLI output parsing (tests/dev) |

## Related

- [features.md](features.md)
- [backend-status.md](backend-status.md)
- [backends.md](backends.md)
- [test-strategy.md](test-strategy.md)

Last reviewed: 2026-07-17
