# ii - Install It - Makefile
# Universal Package Manager

# Cargo command
CARGO := cargo

# Inject the git-derived version (see src/ii_version.rs / generate_version.sh).
# Added to every Makefile-driven build/test so the binary reports real versions.
GEN := generated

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

# Colors for output
GREEN := \033[0;32m
YELLOW := \033[0;33m
NC := \033[0m # No Color

# Space optimization: Binary name (extract from Cargo.toml or default)
BIN_NAME := $(shell grep -m1 '^name' Cargo.toml 2>/dev/null | sed 's/.*"\(.*\)".*/\1/' || echo ii)
RELEASE_BIN := $(BUILD_DIR)/$(BIN_NAME)

.PHONY: all build test test-backend test-system lint fmt fmt-check clippy ci-clippy ci check clean install uninstall completions help debug test-coverage run version doc static build-backend build-alpm build-dpkg build-rpm build-flatpak version-generate tidy audit

# Build release binary - removes old binary only, keeps library cache
build: fmt version-generate tidy
	@printf "$(GREEN)Building ii$(VERSION)...$(NC)\n"
	@printf "$(YELLOW)Commit: $(COMMIT)$(NC)\n"
	@printf "$(YELLOW)Build Date: $(BUILD_DATE)$(NC)\n"
	@rm -f $(RELEASE_BIN)
	$(CARGO) build --release --features "cli,$(GEN)"

# Alias for build (backward compatibility)
all: build

# Generate the gitignored version source (src/ii_version_generated.rs) from git.
# The tracked src/ii_version.rs is a hand-maintained fallback and is never written here.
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
	$(CARGO) build --release --features "backend,$(GEN)"

# Build with specific backend
build-alpm: fmt version-generate
	@printf "$(GREEN)Building ii$(VERSION) with alpm backend...$(NC)\n"
	@rm -f $(RELEASE_BIN)
	$(CARGO) build --release --features "alpm,flatpak,$(GEN)"

build-dpkg: fmt version-generate
	@printf "$(GREEN)Building ii$(VERSION) with dpkg backend...$(NC)\n"
	@rm -f $(RELEASE_BIN)
	$(CARGO) build --release --features "dpkg,flatpak,$(GEN)"

build-rpm: fmt version-generate
	@printf "$(GREEN)Building ii$(VERSION) with rpm backend...$(NC)\n"
	@rm -f $(RELEASE_BIN)
	$(CARGO) build --release --features "rpm,flatpak,$(GEN)"

build-flatpak: fmt version-generate
	@printf "$(GREEN)Building ii$(VERSION) with flatpak only...$(NC)\n"
	@rm -f $(RELEASE_BIN)
	$(CARGO) build --release --features "flatpak,$(GEN)"

# Build debug binary
debug: fmt version-generate
	@printf "$(YELLOW)Building ii in debug mode v$(VERSION)...$(NC)\n"
	$(CARGO) build --features $(GEN)

# Run tests
test:
	$(CARGO) test --locked --features cli,output-capture

.PHONY: test-docker test-debian test-ubuntu test-arch test-fedora test-sources test-quality ci-release
test-system test-backend test-docker:
	bash scripts/docker-test.sh all

test-debian test-ubuntu test-arch test-fedora test-sources test-quality:
	bash scripts/docker-test.sh $(@:test-%=%)

# Run release-oriented checks without containers or publishing.
ci-release: private SHELL := /bin/bash
ci-release: private .SHELLFLAGS := -eu -o pipefail -c
ci-release: ci
	@echo "Checking release scripts and repository whitespace"
	@for script in scripts/release-build-container.sh scripts/ci-install-rust.sh \
	  scripts/generate_version.sh scripts/build_arch_pkg.sh scripts/build_debian_pkg.sh \
	  scripts/build_ubuntu_pkg.sh scripts/build_fedora_pkg.sh scripts/docker-test.sh \
	  docker/run.sh docker/dependencies.sh; do bash -n "$$script"; done
	@git diff --check
	@git diff --cached --check
	@if python3 -c 'import yaml' 2>/dev/null; then \
	  printf '%s\n' \
	    'from pathlib import Path' \
	    'import subprocess, yaml' \
	    'for path in Path(".github/workflows").glob("*.yml"):' \
	    '    workflow = yaml.load(path.read_text(), Loader=yaml.BaseLoader)' \
	    '    for job in workflow["jobs"].values():' \
	    '        for step in job.get("steps", []):' \
	    '            if "run" in step:' \
	    '                subprocess.run(["bash", "-n"], input=step["run"], text=True, check=True)' \
	    '    print(f"Workflow syntax OK: {path}")' \
	    '    if path.name == "release.yml":' \
	    '        needs = workflow["jobs"]["release"]["needs"]' \
	    '        assert set(needs) >= {"build", "musl"}, "Release build missing"' \
	    '        assert "ci-gate" in workflow["jobs"]["build"]["needs"], "CI gate missing"' \
	    '        assert "ci-gate" in workflow["jobs"]["musl"]["needs"], "Musl CI gate missing"' \
	    | python3 -; \
	else echo "Skipping workflow YAML validation (PyYAML unavailable)"; fi
	@if command -v actionlint >/dev/null; then actionlint; \
	  else echo "Skipping actionlint (not installed)"; fi
	@echo "Checking package-manager, workflow, source and verification contracts"
	$(CARGO) test --locked --features cli,output-capture --test backend_commands \
	  --test workflow_install_remove --test workflow_source_lifecycle \
	  --test verification_gate --test cli_command_surface
	@features=cli,output-capture; skipped=""; \
	  dpkglib=$$(command -v cc >/dev/null && cc -print-file-name=libdpkg.a || true); \
	  if [[ -n "$$dpkglib" && -f "$$dpkglib" ]]; then features+=,dpkg; else skipped="$$skipped dpkg"; fi; \
	  for pair in flatpak:flatpak rpm:rpm alpm:libalpm; do \
	    feature=$$(echo "$$pair" | cut -d: -f1); lib=$$(echo "$$pair" | cut -d: -f2); \
	    if command -v pkg-config >/dev/null && pkg-config --exists "$$lib"; then \
	      features+=",$$feature"; \
	    else skipped="$$skipped $$feature"; fi; \
	  done; \
	  echo "Checking release-profile compilation: $$features"; \
	  $(CARGO) check --release --locked --all-targets --features "$$features"; \
	  if [[ "$$features" != cli,output-capture ]]; then \
	    echo "Checking available native backends: $$features"; \
	    $(CARGO) clippy --locked --all-targets --features "$$features" -- -D warnings; \
	    $(CARGO) test --locked --features "$$features" --lib --tests; \
	  fi; \
	  if [[ -n "$$skipped" ]]; then \
	    echo "Native backends not linked (libraries missing):$$skipped"; \
	  fi; \
	  echo "Simulation complete. Real distro installs and package builds require distro environments."

# Run tests with coverage
test-coverage: version-generate
	@printf "$(GREEN)Running tests with coverage...$(NC)\n"
	$(CARGO) tarpaulin --features $(GEN) --output-dir target/cov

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

# CI: Run clippy with CI flags (matches GitHub workflow: cargo clippy --all-targets --features "cli,output-capture" -- -D warnings)
ci-clippy:
	@printf "$(GREEN)━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━$(NC)\n"
	@printf "$(GREEN)  CI Clippy Check$(NC)\n"
	@printf "$(GREEN)━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━$(NC)\n"
	@printf "$(YELLOW)Running: cargo clippy --all-targets --features \"cli,output-capture\" -- -D warnings$(NC)\n"
	@$(CARGO) clippy --all-targets --features "cli,output-capture" -- -D warnings && \
		printf "$(GREEN)  ✓ No clippy warnings$(NC)\n" || \
		(printf "$(YELLOW)  ✗ Clippy warnings found. Fix before committing.$(NC)\n" && exit 1)

# CI: security advisory check (cargo-audit from crates.io, pinned in script)
audit:
	@printf "$(YELLOW)Checking dependencies for known vulnerabilities (cargo-audit)...$(NC)\n"
	@scripts/ci-audit.sh

# CI: full release gate (formatting + clippy + tests)
.PHONY: ci-sigstore
ci-sigstore:
	$(CARGO) clippy --locked --all-targets --features "cli,output-capture,sigstore" -- -D warnings
	$(CARGO) test --locked --features "cli,output-capture,sigstore" --lib sigstore

ci: fmt-check ci-clippy test ci-sigstore audit
	@printf "$(GREEN)━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━$(NC)\n"
	@printf "$(GREEN)  ✓ All CI checks passed (fmt + clippy + tests)!$(NC)\n"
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
	@if [ -z "$(DESTDIR)" ] && [ -e "$(BINDIR)/ii" ]; then \
	  [ -f "$(BINDIR)/.ii-install.json" ] && "$(BINDIR)/ii" self-info --json | grep -q '"owner":"ii"' || \
	    { echo "Existing ii is not a verified standalone installation"; exit 1; }; \
	fi
	@printf "$(GREEN)Installing ii to $(BINDIR)...$(NC)\n"
	install -D -m 755 $(BUILD_DIR)/ii $(DESTDIR)$(BINDIR)/ii
	@printf "$(GREEN)Installing man page...$(NC)\n"
	install -D -m 644 man/ii.1 $(DESTDIR)$(MANDIR)/ii.1
	install -D -m 644 completions/ii.bash $(DESTDIR)$(BASH_COMPLETIONDIR)/ii
	install -D -m 644 completions/_ii $(DESTDIR)$(ZSH_COMPLETIONDIR)/_ii
	install -D -m 644 completions/ii.fish $(DESTDIR)$(FISH_COMPLETIONDIR)/ii.fish
	@printf "$(GREEN)Installation complete!$(NC)\n"
	@if [ -z "$(DESTDIR)" ]; then "$(BINDIR)/ii" self-register --release "$$($(BUILD_DIR)/ii --version | awk '{print $$2}')" --with-assets; fi


# Uninstall binary
uninstall:
	@if [ -n "$(DESTDIR)" ]; then \
	  echo "Staged uninstall must be handled by the packaging system"; exit 1; \
	fi
	"$(BINDIR)/ii" self-uninstall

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
	$(CARGO) doc --no-deps --features $(GEN) --open

# List the bundled static completion assets without requiring a built binary
completions:
	@printf "%s\n" completions/ii.bash completions/_ii completions/ii.fish completions/ii.tlps

# Build static binary
static: fmt version-generate
	@printf "$(GREEN)Building static binary...$(NC)\n"
	$(CARGO) build --release --features $(GEN) --target x86_64-unknown-linux-musl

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
	@echo "  test             - Run locked Cargo tests"
	@echo "  test-{debian,ubuntu,arch,fedora,quality,sources} - Run one Docker suite"
	@echo "  test-backend     - Run all Docker distro tests (alias for test-docker)"
	@echo "  test-coverage    - Run tests with coverage report"
	@echo "  lint             - Run clippy linter"
	@echo "  fmt              - Format code with rustfmt"
	@echo "  check            - Run fmt, lint, and tests"
	@echo "  ci-clippy        - CI clippy check (with -D warnings, matches CI)"
	@echo "  ci               - Full gate (fmt-check + ci-clippy + test), run before commit"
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
