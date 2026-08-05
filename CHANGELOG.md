# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Release notes are folded back into this file at tag time (or via `cargo-release`).

## [Unreleased]

### Security

- Harden PKGBUILD generation with shell quoting and entrypoint validation
- Use bound parameters for package list SQL filters
- Refuse untrusted hook scripts when running as root
- Require opt-in `allow_unsigned` for DEB repos without GPG keys
- Validate package names in app config paths; percent-encode GitLab release tags

### Changed

- Breaking: `ii update` now updates the native system only; use `ii update --all` for every source
- Breaking: bare `ii` prints help without initializing history or mutating package state
- Breaking: removed the `ru` command in favor of `update --refresh`
- Native package managers now own native update confirmation, and `-y` reaches update and upgrade commands
- Update selectors share one canonical parser, targeted native updates never widen to a system upgrade, and update failures are summarized by source
- Update summary reports Pending vs Unchanged; whole-source runs show `system`/`all` instead of a fake package count
- `--non-interactive` fails on native update unless `-y` is also set (matches documented prompt contract)
- Stop mutating `Cargo.toml` at build time from `generate_version.sh`
- SPDX license identifier set to `GPL-3.0-only`
- Supply-chain hardening: SHA-pinned Actions, cosign release signing, SBOM

### Fixed

- `--check` no longer counts pending updates under the Unchanged/Current column
- Native `--check` documents and hints that results reflect the last refresh

## [0.1.8] - 2026-05-07

### Added

- `fpk:` and `app:` prefix aliases for Flatpak and AppImage installs

### Changed

- Restructured user documentation into concise guides

## [0.1.7] - 2026-05-07

### Added

- URL package type and interactive desktop entry policy
- Conditional desktop entry creation during install

### Changed

- Migrated default test runner to cargo-nextest
- Normalized package schema and git source identifiers
- Batch native package installs and delegate PM prompts

### Fixed

- Schema normalization for legacy source types and package deduplication

## [0.1.6] - 2026-04-24

### Added

- Zip format support for git release assets
- Git package slots and background run support
- Centralized chrome-sandbox fix for Electron apps

### Fixed

- Tar bin dir resolution without tilde expansion
- Sandbox ownership test assertions under root
- CLI type-flag parsing (no space before colon)

### Changed

- Decoupled tar from cross backend; split ZST source handling

## [0.1.5] - 2026-04-23

### Changed

- Improved history, search, and undo/redo UX
- Wrap history columns and infer commands in the CLI

## [0.1.4] - 2026-04-22

### Added

- List command and atomic install/update flows
- Refresher UI spinners instead of static status lists

### Changed

- Clippy/CI makefile targets and pedantic lint cleanup
- README quick start and feature sections reorganized

### Fixed

- Native package manager and distro mapping validation tests

Last reviewed: 2026-07-31
