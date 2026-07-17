# Agent Guide for ii

This document provides essential information for AI agents working in the ii codebase.

## First Rules

- Read existing code before editing. Match local patterns.
- Prefer small, concrete changes over large refactors.
- Use provided build tools (Makefile, scripts, etc.) for standard workflows.
- Always verify changes work before considering them complete.
- When uncertain, ask for clarification rather than making assumptions.
- **Never use em dashes or en dashes** (Unicode U+2014, U+2013; HTML entities `mdash` / `8212`). Forbidden in code, comments, docs, READMEs, plans, issues, commit messages, PR text, and user-facing strings. Titles and headings are the worst place to put them: never do it.
  - Prefer **colons** for label/definition pairs (`**Feature**: description`, `# Title: Subtitle`).
  - Prefer **commas** or **periods** for sentence breaks.
  - Prefer **parentheses** for asides (`(optional detail)`).
  - Prefer ASCII **hyphen-minus** (`-`) for ranges (`50-10000`) and list/table placeholders.
  - If you find an existing em/en dash while editing, replace it in the same change.

## CRITICAL: No Autonomous Installs, Downloads, or Dependencies

You are FORBIDDEN from:
- Installing skills, plugins, MCP servers, or packages on your own.
- Downloading anything from the internet (`webfetch`, `curl`, `wget`, `git clone`, package managers).
- Adding dependencies to manifest files (`go.mod`, `package.json`, `Cargo.toml`, etc.) without explicit approval.
- Writing plan tasks or todos that involve "download", "install skill", or "set up MCP".

**If something external is needed**: STOP and ask. Create a blocker in `dev/blockers/` if unresolved. Violation = immediate halt.

## CRITICAL: Secrets and Environment Variables (Absolutely Forbidden)

⚠️ **This is the most important rule in this file. Violation exposes sensitive credentials.**

You MUST treat all secrets, credentials, tokens, and environment variables as strictly off-limits. Under no circumstances read, display, transmit, or log them.

### What you must NEVER read or expose

1. **Environment variables**: Never read (`env`, `echo $VAR`, `printenv`, `os.Getenv`) any variable, especially those containing `KEY`, `TOKEN`, `SECRET`, `PASSWORD`, `AUTH`, or whose value looks like a credential (long random string, JWT, base64 blob). Also never read `PATH`, `HOME`, `SHELL`, `USER`, `PWD`.

2. **Secret/credential files**: Never read: `.env*`, `keys/`, `secrets/`, `*.pem`, `*.key`, `*.cert`, `*credentials*`, `*secret*`, `*token*`, `service-account*`, `~/.ssh/`, `~/.aws/`, `~/.gcp/`.

3. **Config files with embedded credentials**: Do not read config files whose contents may contain secrets unless the task explicitly requires analyzing config structure and you have confirmed no credentials are embedded. Use targeted extraction instead of reading the full file.

### What to do instead

- To check if a variable is **set** (not its value): `test -n "${VAR_NAME+x}" && echo "set" || echo "unset"`
- To know which provider is configured: ask the user or read only non-sensitive config parts.
- **If you accidentally expose a secret**: stop immediately, never include it in output, warn the user to rotate it.

### Why this matters

AI output is sent to remote servers, logged, and may train models. Reading an env var = exfiltrating it. **First violation**: halt and warning. **Second**: session terminated.

## Project Overview

`ii` (Install It) is a unified Linux package management CLI written in Rust. It installs, removes, updates, and tracks packages from native package managers (apt, pacman, dnf, zypper, apk), cross-distro formats (DEB, RPM, ZST), GitHub/GitLab releases, tarballs, AppImages, Flatpaks, and direct URLs. It records history for undo/redo and supports version slots for multi-version installs.

### Key Characteristics

- **Single-crate Rust CLI**: One package (`ii`), edition 2021, MSRV 1.70, GPL-3.0.
- **Layered architecture**: `cli` → `app`/`workflow` → `core` + `backends` → `infra`.
- **Default CLI backends**: Package managers are invoked via shell-out (`cli` feature). Optional FFI backends (`alpm`, `dpkg`, `rpm`, `flatpak`) are opt-in.
- **Offline-friendly tests**: Default unit/contract/workflow tests use temp dirs, fake executors, and SQLite; no host package mutation.

### Dependencies

- **Required**: Rust 1.70+, Cargo, standard Linux build tools for C deps used by crates (bundled rusqlite).
- **Optional**: `cargo-nextest` (Makefile `test` target), system libraries for feature-gated FFI backends (`alpm`, `dpkg`, `rpm`, `flatpak`), Distrobox for opt-in system tests only.
- **Optional tools**: clippy, rustfmt, tarpaulin (coverage).

## Essential Commands

### Building

```bash
# Build release binary (fmt + version generate + tidy)
make build

# Debug build
make debug

# Build with all native library backends
make build-backend

# Backend-specific builds
make build-alpm
make build-dpkg
make build-rpm
make build-flatpak

# Clean build artifacts
make clean
```

### Testing

```bash
# Full default suite (cargo-nextest)
make test

# CI profile with JUnit output
make test-ci

# Distro-specific ignored backend tests (auto-detects host distro)
make test-backend

# Coverage (tarpaulin)
make test-coverage

# Direct cargo equivalents
cargo test --features "cli,output-capture"
cargo nextest run --profile default
```

### Quality

```bash
make fmt
make fmt-check
make lint          # clippy all-targets all-features
make ci            # ci-fmt + ci-clippy (matches GitHub quality-checks)
make check         # fmt-check + lint + test
```

### Running

```bash
make run
make version
cargo run --features cli -- --help
```

## Code Organization

The repository has two distinct layers: **project source** and the **development workflow** (`dev/`).

### Project Source Layout

```
ii/
├── src/
│   ├── main.rs                 # Binary entry
│   ├── lib.rs                  # Library root and re-exports
│   ├── config/                 # Config types, paths, loading (or config.rs during migration)
│   ├── security/               # Privilege identity, drop, ownership (or security.rs during migration)
│   ├── cli/                    # Args, commands, rendering, prompts
│   ├── app/                    # Package-source orchestration and workflows
│   │   ├── workflow/           # install, remove, update, undo, redo, search, refresh
│   │   ├── native/ cross/ git/ tar/ url/ appimage/ flatpak/
│   │   └── common/             # resolver, slots, updater, refresher, sandbox_fix
│   ├── backends/               # PM adapters (cli executor default; optional FFI libs)
│   ├── core/                   # models, source, history, transaction, DAL, schema
│   ├── infra/                  # archive, download, progress, path, temp, gpg
│   ├── builder/                # makepkg / PKGBUILD helpers
│   └── worker/                 # Privilege-dropping worker subprocess
├── tests/
│   ├── contracts/              # Backend commands, migrations, transaction history
│   ├── workflows/              # Install/remove/undo/redo lifecycle
│   ├── system/                 # Distrobox-only native PM tests (ignored by default)
│   └── fixtures/               # Shared multi-module fixtures (legacy; prefer src/test_utils)
├── docs/                       # User-facing documentation
├── scripts/                    # Packaging and version generation
├── migrations/                 # SQL schema migrations (if present)
├── Cargo.toml
└── Makefile
```

### Development Workflow (fixed: do NOT rename or restructure)

```
dev/
├── plans/                      # Active implementation plans (kebab-case)
├── tasks/                      # Task breakdowns by feature
├── blockers/                   # Blocker documentation ({task-id}.md)
├── issues/                     # Active issues by severity
│   ├── critical/
│   ├── high/
│   ├── medium/
│   └── low/
├── done/
│   ├── plans/                  # Completed plans (flat; no nested all/)
│   └── issues/{critical,high,medium,low}/
├── docs/                       # Durable internal design and strategy docs (sanctioned)
├── package-managers-ui-samples/ # UI sample notes for PM output (sanctioned)
├── scripts/                    # Dev helper scripts
├── summaries/                  # Ad-hoc summaries
└── tmp/                        # Disposable local tool state only (not durable plans)
```

`dev/docs/` and `dev/package-managers-ui-samples/` are sanctioned project directories. Do not relocate them without an explicit plan. Disposable SQLite DBs such as `dev/tmp-ii.db` must not be committed.

### Development Artifacts

- All plans go in `dev/plans/{kebab-case-name}.md`
- All tasks go in `dev/tasks/{feature-name}/`
- All blockers go in `dev/blockers/{task-id}.md`
- All issues go in `dev/issues/{severity}/{kebab-case-name}.md` where `{severity}` is one of `critical`, `high`, `medium`, `low`. Include frontmatter (title, status, impact, category, created, last_updated, author) and sections for Problem Statement, Affected Code, Proposed Solution, Phases, Risks, and Success Metrics.
- All documentation files should end with a `Last reviewed: YYYY-MM-DD` footer so freshness is visible at a glance.
- Date fields must use the actual current date from `date +%Y-%m-%d`. Do not hardcode or guess dates.
- Use kebab-case for all filenames.
- When a plan or issue is fully completed, move it to `dev/done/plans/` or `dev/done/issues/{severity}/` respectively.

### Documentation Standards

- Use Mermaid for complex diagrams, ASCII for simple ones
- Maximum information density: no filler words

## Git Workflow (Read-Only)

**Git Commands are FORBIDDEN**
- Never execute ANY git write operations (`git add`, `git stash`, `git commit`, `git push`, `git pull`, `git merge`, `git rebase`, `git checkout`, `git branch`, `git reset`, `git fetch`, `git cherry-pick`, `git tag`, `git blame`, `git clean`, `git restore`, `git revert`, `git submodule`).
- Provide instructions for manual execution only
- All git read operations (status, log, diff, show, branch -l, etc.) are allowed

## Testing Patterns

### Taxonomy

| Kind | Location | Runs by default | Mutates host PM |
|---|---|---|---|
| Unit | `src/**` `#[cfg(test)]` | Yes | No |
| Contract | `tests/contracts/` | Yes | No |
| Workflow | `tests/workflows/` | Yes | No |
| System | `tests/system/` `#[ignore]` | No (opt-in Distrobox only) | Only inside disposable containers |

See `tests/TESTING_GUIDE.md` and `dev/docs/test-strategy.md`.

### Test Structure

Integration and workflow tests prefer isolated temp directories, temporary SQLite databases, and fake command executors. Never run native install/uninstall against the host package manager from default tests.

### Test Helpers

Prefer `src/test_utils.rs` (`#[cfg(test)]`) for shared helpers. Legacy helpers may still live under `tests/fixtures/` until fully relocated.

## Code Style and Conventions

### Naming Conventions

- **Modules and files**: snake_case
- **Types and traits**: PascalCase
- **Functions and fields**: snake_case
- **Constants**: SCREAMING_SNAKE_CASE

### Error Handling

- Use `crate::core::errors::{IiError, Result}` and `thiserror` variants.
- Prefer explicit domain errors over panics in library code.

### Comment Standards

**Package-Level Comments:**
Do not modify existing package-level comments unless creating a new package or explicitly instructed. Preserve existing package documentation.

**Code Comments:**
Write professional, technical comments only. No conversational or draft/dev comments in production code.

## Development Workflow

### Before Making Changes

1. Read relevant files and understand current behavior
2. Identify which module/component owns the feature
3. Check where state is managed
4. Consider rollback, audit, and side effects
5. Plan atomic, testable steps

### While Making Changes

1. Make small, incremental changes
2. Test frequently
3. Follow existing patterns
4. Add tests for new functionality
5. Update documentation

### After Making Changes

1. Format code (`make fmt` or `cargo fmt`)
2. Run linters (`make ci-clippy` or matching clippy invocation)
3. Verify tests pass (`make test` or `cargo test --features "cli,output-capture"`)
4. Update relevant documentation

## Issue Creation Protocol

When working on implementation tasks, agents may encounter bugs, drift, or improvement opportunities that are out of scope for the current task. Follow this protocol to decide whether to fix immediately or document for later work.

### When to Fix Immediately

- Directly related to the current task
- Small and well-understood (under 30 minutes of work)
- Has clear acceptance criteria
- Blocks completion of the current task
- Affects critical functionality (correctness, security, data integrity)

### When to Create an Issue

- Out of scope for the current task
- Requires significant investigation (over 30 minutes)
- Complex and needs careful planning
- Non-critical (does not block current work)
- Affects non-essential features
- Could introduce regressions in other areas
- Needs design discussion

### Issue Creation Process

1. Determine severity: `critical`, `high`, `medium`, or `low`
2. Create `dev/issues/{severity}/{kebab-case-name}.md` with required frontmatter and sections
3. Keep current work focused; reference the new issue from the plan if needed

## When You're Stuck

1. Search the codebase for relevant keywords
2. Check tests for usage patterns
3. Read `docs/` and `dev/docs/`
4. Check platform constraints for the right file
5. Run with verbose/debug output when safe

## Code Review Priorities

- **Safety**: No host package mutation; no privilege escalation without explicit design
- **Correctness**: Behavior matches documented contracts
- **Performance**: Avoid unnecessary allocations or slow operations in hot paths
- **Testing**: Prefer behavioral tables over framework-detail permutations
- **Documentation**: Clear comments and updated guides
- **Maintainability**: Follow existing layering (cli / app / core / backends / infra)

---

Remember: This is a living document. Update it when you discover new patterns or gotchas.

Last reviewed: 2026-07-17
