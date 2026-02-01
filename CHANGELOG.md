# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.0.1] - 2026-02-01

### Critical Fixes
- Fix runtime panic: Remove nested tokio runtime creation (#tokio-main)
  - Change main() from async to synchronous with explicit runtime creation
  - Eliminate "Cannot start a runtime from within a runtime" errors
  - Add synchronous wrappers for all async operations

### Architecture Refactoring
- Modularize main.rs: Extract 1400+ lines into dedicated command modules
  - Create src/commands/ with 12 new modules (install, remove, update, etc.)
  - Reduce main.rs from ~1490 lines to ~277 lines (81% reduction)
  - Improve separation of concerns and testability
  - Add comprehensive module documentation

### New Features

#### GPG Key Management (DEB/RPM)
- Add automatic GPG key detection for repositories
  - Scan common key locations (repository-key.asc, gpg-key, archive-key.asc, etc.)
  - Detect signed Release/InRelease files for DEB repos
  - Detect repomd.xml.asc signatures for RPM repos
- Add --key-url flag for manual key specification
- Add --no-key flag for unsigned repositories (with security warning)
- Store downloaded keys in ~/.config/ii/keyrings/

#### RPM .repo File Support
- Parse .repo files (Fedora/RHEL format)
- Auto-extract baseurl and gpgkey from .repo URLs
- Support variable expansion ($basearch, $releasever)

#### Package File Installation
- Install local .deb files with automatic repo extraction
- Install local .rpm files with automatic repo extraction
- Support URL downloads for .deb/.rpm files
- Cross-distro conversion (alien/debtap integration)

#### Enhanced CLI
- Add --verbose flag support throughout
- Add --dist and --component flags for DEB repos (alternative to positional args)
- Improve error messages with actionable suggestions
- Add progress bar for cross refresh operations (fix 100% display)

### Repository Handling Improvements
- Fix DEB repository URL construction for Google Artifact Registry
- Fix RPM XML namespace handling for repomd.xml parsing
- Add zstd decompression support for RPM metadata
- Add comprehensive repository validation

### Documentation
- Rewrite README.md: Concise features, quick start, roadmap
- Streamline docs/commands.md: Remove verbose examples, add tables
- Add docs/configuration.md: Directory structure, repo configs
- Add docs/roadmap.md: Complete feature list with status
- Add dev/refactoring-plan.md: Detailed architecture decisions
- Add dev/fix-cross-refresh-and-repos.md: Issue tracking
- Remove outdated dev/architecture.md and docs/tarball-version-strategy.md

### Testing
- Add tests/integration/test_repo_add.rs: Integration tests for repo management
- Add tests/unit/test_key_detection.rs: Unit tests for GPG key detection
- Add comprehensive test coverage for new modules

### Dependencies
- Add zstd crate for RPM metadata decompression
- Update Cargo.lock with new dependencies (jobserver, libc)

### Bug Fixes
- Fix loading animation progress calculation (show 100% correctly)
- Fix DEB repo URL construction (handle trailing slashes)
- Fix RPM primary.xml location extraction with namespaces
- Fix config parsing for RepoType variants with key_url field

## [2.0.0] - 2026-02-01

### Major
- feat(core): migrate implementation from bash to rust

### Added
- Transition the system from a legacy Bash script to a type-safe Rust architecture for the v2.0.0 release
- Implement multi-distro support for `apt`, `dnf`, `pacman`, and `apk`
- Add foreign repository integration for DEB, RPM, and tarball sources
- Implement automatic `PKGBUILD` generation for Arch Linux conversion
- Integrate SQLite for robust operation history and undo functionality
- Migrate build orchestration to `Cargo` and `Makefile`
- Update project license from MIT to `GPL-3.0-only`
- Introduce GitHub Actions for automated cross-platform releases
- Add comprehensive documentation for API and system architecture

### Breaking Changes
- The legacy Bash implementation is deprecated
- Existing history logs are incompatible with the new SQLite database schema
- Configuration paths have moved to standard XDG locations

## [0.0.1] - 2025-01-28

### Added
- Initial release of ii (Install It) - Universal Package Manager
- Support for multiple package managers (apt, dnf, pacman, etc.)
- Package installation, removal, and update functionality
- Repository management
- Build system with Makefile
- Integration and unit tests
