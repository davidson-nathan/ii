# Changelog

Release notes for ii are listed in reverse chronological order.

## [0.3.0] - 2026-12-29

### Added

- Add `ii features` for scope and compiled-feature availability
- Add `ii outdated` and grouped source selectors
- Add optional Sigstore verification with authenticated TUF trust metadata

### Changed

- Default updates to ii-managed packages and ii itself
- Route package-owned ii updates through the native package manager
- Verify installer downloads against signed release manifests
- Expand source-aware search, refresh and cleanup controls
- Refine interactive progress rendering

### Fixed

- Restore interrupted installer replacements and clean up temporary resources
- Configure user-local PATH when missing
- Reject incomplete downloads and remove staging files
- Guard unsupported dry-run commands

## [0.2.0] - 2026-12-27

### Added

- Add publisher trust policies and signed release verification
- Add language toolchain management with named slots
- Add database backup, restore, upgrade and downgrade commands
- Add standalone installation receipts and self-management
- Add GitHub, GitLab and native package manager selectors
- Add package and path blocklists and service detection

### Changed

- Replace `ii tool` with `ii lang`
- Scope default updates to native packages; use `--all` for all sources
- Require HTTPS downloads by default
- Verify downloaded artifacts and constrain archive extraction
- Improve terminal output, completions and operation history
- Replace direct chrono and regex usage with local helpers

### Fixed

- Preserve slot selection during targeted updates
- Include standalone ii installations in all-source updates
- Prevent dry runs from modifying package state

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

- Updated the project test runner to cargo-nextest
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

- Improved lint and CI checks
- README quick start and feature sections reorganized

### Fixed

- Native package manager and distro mapping validation tests
