# ii - Install It - Makefile
# Universal Package Manager

# Cargo command
CARGO := cargo

# Build directory
BUILD_DIR := target/release

# Installation prefix
PREFIX ?= /usr/local
BINDIR := $(PREFIX)/bin
MANDIR := $(PREFIX)/share/man/man1
BASH_COMPLETIONDIR ?= $(PREFIX)/share/bash-completion/completions
ZSH_COMPLETIONDIR ?= $(PREFIX)/share/zsh/site-functions
FISH_COMPLETIONDIR ?= $(PREFIX)/share/fish/vendor_completions.d

# Version generation - run script to generate version info
VERSION_FILE := src/ii_version.rs

# Compute version from git tags (same logic as generate_version.sh)
VERSION := $(shell git describe --tags --exact-match --match "v[0-9]*.[0-9]*.[0-9]*" 2>/dev/null || \
	(git describe --tags --abbrev=0 --match "v[0-9]*.[0-9]*.[0-9]*" 2>/dev/null | \
		sed 's/^v//' | \
		xargs -I {} printf "v{}-dev+%s.%s" \
		$$(git rev-list --count $$(git describe --tags --abbrev=0 --match "v[0-9]*.[0-9]*.[0-9]*" 2>/dev/null)..HEAD 2>/dev/null || echo "0") \
		$$(git rev-parse --short HEAD 2>/dev/null || echo "unknown")) || \
	printf "v0.0.0-dev+%s.%s" $$(git rev-list --count HEAD 2>/dev/null || echo "0") $$(git rev-parse --short HEAD 2>/dev/null || echo "unknown"))
COMMIT := $(shell git rev-parse --short HEAD 2>/dev/null || echo "unknown")
BUILD_DATE := $(shell date -u +%Y-%m-%dT%H:%M:%SZ)

# Detect current distro
DETECTED_DISTRO := $(shell cat /etc/os-release 2>/dev/null | grep "^ID=" | cut -d= -f2 | tr -d '"')

# Detect which backend to test
TEST_BACKEND :=
ifeq ($(DETECTED_DISTRO),arch)
    TEST_BACKEND = alpm
endif
ifeq ($(DETECTED_DISTRO),manjaro)
    TEST_BACKEND = alpm
endif
ifeq ($(DETECTED_DISTRO),endeavouros)
    TEST_BACKEND = alpm
endif
ifeq ($(DETECTED_DISTRO),debian)
    TEST_BACKEND = dpkg
endif
ifeq ($(DETECTED_DISTRO),ubuntu)
    TEST_BACKEND = dpkg
endif
ifeq ($(DETECTED_DISTRO),linuxmint)
    TEST_BACKEND = dpkg
endif
ifeq ($(DETECTED_DISTRO),pop)
    TEST_BACKEND = dpkg
endif
ifeq ($(DETECTED_DISTRO),fedora)
    TEST_BACKEND = rpm
endif

# Colors for output
GREEN := \033[0;32m
YELLOW := \033[0;33m
NC := \033[0m # No Color

# Space optimization: Binary name (extract from Cargo.toml or default)
BIN_NAME := $(shell grep -m1 '^name' Cargo.toml 2>/dev/null | sed 's/.*"\(.*\)".*/\1/' || echo ii)
RELEASE_BIN := $(BUILD_DIR)/$(BIN_NAME)

.PHONY: all build test test-ci test-backend test-system lint fmt fmt-check clippy ci-fmt ci-clippy ci check clean install uninstall completions help debug test-coverage run version doc static build-backend build-alpm build-dpkg build-rpm build-flatpak version-generate tidy

# Build release binary - removes old binary only, keeps library cache
build: fmt version-generate tidy
	@printf "$(GREEN)Building ii$(VERSION)...$(NC)\n"
	@printf "$(YELLOW)Commit: $(COMMIT)$(NC)\n"
	@printf "$(YELLOW)Build Date: $(BUILD_DATE)$(NC)\n"
	@rm -f $(RELEASE_BIN)
	$(CARGO) build --release --features cli

# Alias for build (backward compatibility)
all: build

# Generate version info before building (always refresh)
version-generate:
	@if [ -f scripts/generate_version.sh ]; then \
		./scripts/generate_version.sh; \
	else \
		echo "pub const VERSION: &str = \"v0.0.0-dev\";" > $(VERSION_FILE); \
	fi

# Clean local artifacts and incremental cache without nuking heavy external dependencies
tidy:
	@printf "$(YELLOW)Cleaning local artifacts and incremental cache...$(NC)\n"
	@# Clean only this specific package's artifacts
	@$(CARGO) clean -p $(BIN_NAME)
	@# Remove incremental compilation data (the biggest space hog, safe to delete)
	@rm -rf target/debug/incremental
	@rm -rf target/release/incremental
	@# Remove old doc and coverage files (easily regenerated)
	@rm -rf target/doc
	@rm -rf target/cov

# Build with all backends
build-backend: fmt version-generate
	@printf "$(GREEN)Building ii$(VERSION) with all backends...$(NC)\n"
	@rm -f $(RELEASE_BIN)
	$(CARGO) build --release --features backend

# Build with specific backend
build-alpm: fmt version-generate
	@printf "$(GREEN)Building ii$(VERSION) with alpm backend...$(NC)\n"
	@rm -f $(RELEASE_BIN)
	$(CARGO) build --release --features "alpm,flatpak"

build-dpkg: fmt version-generate
	@printf "$(GREEN)Building ii$(VERSION) with dpkg backend...$(NC)\n"
	@rm -f $(RELEASE_BIN)
	$(CARGO) build --release --features "dpkg,flatpak"

build-rpm: fmt version-generate
	@printf "$(GREEN)Building ii$(VERSION) with rpm backend...$(NC)\n"
	@rm -f $(RELEASE_BIN)
	$(CARGO) build --release --features "rpm,flatpak"

build-flatpak: fmt version-generate
	@printf "$(GREEN)Building ii$(VERSION) with flatpak only...$(NC)\n"
	@rm -f $(RELEASE_BIN)
	$(CARGO) build --release --features flatpak

# Build debug binary
debug: fmt version-generate
	@printf "$(YELLOW)Building ii in debug mode v$(VERSION)...$(NC)\n"
	$(CARGO) build

# Run tests
test: fmt version-generate tidy
	@printf "$(GREEN)Running tests with cargo-nextest...$(NC)\n"
	@cargo nextest run --profile default

# Run tests for CI (outputs JUnit XML for GitHub Actions)
test-ci: fmt version-generate tidy
	@printf "$(GREEN)Running tests with cargo-nextest (CI profile)...$(NC)\n"
	@cargo nextest run --profile ci --junit target/nextest/junit.xml

# Run backend-specific tests (auto-detects distro)
test-backend: fmt version-generate tidy
	@printf "$(GREEN)Running backend tests for $(DETECTED_DISTRO)...$(NC)\n"
	@if [ -z "$(TEST_BACKEND)" ]; then \
		printf "$(YELLOW)No backend detected for this distro$(NC)\n"; \
	else \
		cargo nextest run --profile default --features $(TEST_BACKEND) -- --ignored; \
	fi


# Opt-in Distrobox system tests (ignored by default; never mutates host PM)
# Interactive confirm unless II_SYSTEM_TEST_YES=1. Native uses distrobox enter --root.
test-system: version-generate
	@printf "$(GREEN)Running Distrobox system tests (ignored suite)...$(NC)\n"
	@printf "$(YELLOW)Requires pre-created Distrobox targets; uses --root for native PM.$(NC)\n"
	@printf "$(YELLOW)Set II_SYSTEM_TEST_YES=1 to skip the interactive confirmation.$(NC)\n"
	@$(CARGO) test --features "cli,output-capture" --test system_tests -- --ignored --nocapture

# Run tests with coverage
test-coverage: fmt version-generate tidy
	@printf "$(GREEN)Running tests with coverage...$(NC)\n"
	$(CARGO) tarpaulin --output-dir target/cov

# Run clippy linter
lint: fmt version-generate
	@printf "$(YELLOW)Running clippy linter...$(NC)\n"
	$(CARGO) clippy --all-targets --all-features -- -W clippy::all -W clippy::pedantic -W clippy::cargo

# Alias for lint
clippy: lint

# Format code
fmt:
	@printf "$(YELLOW)Formatting code with rustfmt...$(NC)\n"
	$(CARGO) fmt --all

# Check formatting without modifying
fmt-check:
	@printf "$(YELLOW)Checking code formatting...$(NC)\n"
	$(CARGO) fmt -- --check

# CI: Check formatting (matches GitHub workflow: cargo fmt -- --check)
ci-fmt:
	@printf "$(GREEN)━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━$(NC)\n"
	@printf "$(GREEN)  CI Format Check$(NC)\n"
	@printf "$(GREEN)━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━$(NC)\n"
	@printf "$(YELLOW)Running: cargo fmt -- --check$(NC)\n"
	@$(CARGO) fmt -- --check && \
		printf "$(GREEN)  ✓ Code formatting is correct$(NC)\n" || \
		(printf "$(YELLOW)  ✗ Code formatting issues found. Run 'make fmt' to fix.$(NC)\n" && exit 1)

# CI: Run clippy with CI flags (matches GitHub workflow: cargo clippy --all-targets --features "cli,output-capture" -- -D warnings)
ci-clippy:
	@printf "$(GREEN)━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━$(NC)\n"
	@printf "$(GREEN)  CI Clippy Check$(NC)\n"
	@printf "$(GREEN)━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━$(NC)\n"
	@printf "$(YELLOW)Running: cargo clippy --all-targets --features \"cli,output-capture\" -- -D warnings$(NC)\n"
	@$(CARGO) clippy --all-targets --features "cli,output-capture" -- -D warnings && \
		printf "$(GREEN)  ✓ No clippy warnings$(NC)\n" || \
		(printf "$(YELLOW)  ✗ Clippy warnings found. Fix before committing.$(NC)\n" && exit 1)

# CI: Run all CI checks (formatting + clippy): matches GitHub CI quality-checks job
ci: ci-fmt ci-clippy
	@printf "$(GREEN)━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━$(NC)\n"
	@printf "$(GREEN)  ✓ All CI checks passed: safe to commit!$(NC)\n"
	@printf "$(GREEN)━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━$(NC)\n"

# Check code (fmt-check + lint + test)
check: fmt-check lint test

# Clean build artifacts
clean:
	@printf "$(GREEN)Cleaning build artifacts...$(NC)\n"
	$(CARGO) clean
	rm -rf target/cov

# Install binary
install: build
	@printf "$(GREEN)Installing ii to $(BINDIR)...$(NC)\n"
	install -D -m 755 $(BUILD_DIR)/ii $(DESTDIR)$(BINDIR)/ii
	@printf "$(GREEN)Installing man page...$(NC)\n"
	install -D -m 644 docs/ii.1 $(DESTDIR)$(MANDIR)/ii.1
	install -D -m 644 completions/ii.bash $(DESTDIR)$(BASH_COMPLETIONDIR)/ii
	install -D -m 644 completions/_ii $(DESTDIR)$(ZSH_COMPLETIONDIR)/_ii
	install -D -m 644 completions/ii.fish $(DESTDIR)$(FISH_COMPLETIONDIR)/ii.fish
	@printf "$(GREEN)Installation complete!$(NC)\n"

# Uninstall binary
uninstall:
	@printf "$(GREEN)Uninstalling ii...$(NC)\n"
	rm -f $(DESTDIR)$(BINDIR)/ii
	rm -f $(DESTDIR)$(MANDIR)/ii.1
	rm -f $(DESTDIR)$(BASH_COMPLETIONDIR)/ii $(DESTDIR)$(ZSH_COMPLETIONDIR)/_ii $(DESTDIR)$(FISH_COMPLETIONDIR)/ii.fish
	@printf "$(GREEN)Uninstallation complete!$(NC)\n"

# Run ii directly from source
run: debug
	@printf "$(GREEN)Running ii...$(NC)\n"
	$(BUILD_DIR)/ii $(filter-out $@,$(MAKECMDGOALS))

# Show version
version: version-generate
	@echo "$(VERSION)"

# Generate documentation
doc: fmt version-generate
	@printf "$(GREEN)Generating documentation...$(NC)\n"
	$(CARGO) doc --no-deps --open

# List the bundled static completion assets without requiring a built binary
completions:
	@printf "%s\n" completions/ii.bash completions/_ii completions/ii.fish completions/ii.tlps

# Build static binary
static: fmt version-generate
	@printf "$(GREEN)Building static binary...$(NC)\n"
	$(CARGO) build --release --target x86_64-unknown-linux-musl

# Help target
help:
	@echo "ii - Install It - Universal Package Manager"
	@echo ""
	@echo "Version: $(VERSION)"
	@echo ""
	@echo "Targets:"
	@echo "  build            - Build release binary (default)"
	@echo "  all              - Build release binary (alias for build)"
	@echo "  build-backend    - Build with all backends (alpm, dpkg, rpm, flatpak)"
	@echo "  build-alpm       - Build with alpm + flatpak (Arch/Manjaro)"
	@echo "  build-dpkg       - Build with dpkg + flatpak (Debian/Ubuntu)"
	@echo "  build-rpm        - Build with rpm + flatpak (Fedora/OpenSUSE)"
	@echo "  build-flatpak    - Build with flatpak only"
	@echo "  debug            - Build debug binary"
	@echo "  test             - Run all tests (unit + integration) with cargo-nextest"
	@echo "  test-ci          - Run tests with CI profile (JUnit XML for GitHub Actions)"
	@echo "  test-backend    - Run distro-specific backend tests (auto-detects)"
	@echo "  test-backend    - Run distro-specific backend tests (auto-detects)"
	@echo "  test-coverage    - Run tests with coverage report"
	@echo " lint - Run clippy linter"
	@echo " fmt - Format code with rustfmt"
	@echo " check - Run fmt, lint, and tests"
	@echo " ci-fmt - CI format check (cargo fmt -- --check)"
	@echo " ci-clippy - CI clippy check (with -D warnings, matches CI)"
	@echo " ci - Run all CI checks (ci-fmt + ci-clippy), run before commit"
	@echo "  tidy             - Clean local artifacts and incremental cache (keeps deps)"
	@echo "  clean            - Clean build artifacts"
	@echo "  install          - Install ii to system"
	@echo "  uninstall        - Remove ii from system"
	@echo "  completions      - List bundled shell completion assets"
	@echo "  run              - Run ii directly from source"
	@echo "  version          - Show version information"
	@echo "  doc              - Generate documentation"
	@echo "  static           - Build static binary"
	@echo "  help             - Show this help message"
