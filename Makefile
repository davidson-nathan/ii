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

# Version management
VERSION := $(shell [ -f VERSION ] && cat VERSION || echo 0.0.0)

# Git metadata
COMMIT := $(shell git rev-parse --short HEAD 2>/dev/null || echo "unknown")
BUILD_DATE := $(shell date -u +%Y-%m-%dT%H:%M:%SZ)

# Colors for output
GREEN := \033[0;32m
YELLOW := \033[0;33m
NC := \033[0m # No Color

.PHONY: all build test lint fmt check clean install uninstall help

# Default target
all: build

# Build release binary
build:
	@echo "$(GREEN)Building ii v$(VERSION)...$(NC)"
	@echo "$(YELLOW)Commit: $(COMMIT)$(NC)"
	@echo "$(YELLOW)Build Date: $(BUILD_DATE)$(NC)"
	$(CARGO) build --release

# Build debug binary
debug:
	@echo "$(YELLOW)Building ii in debug mode...$(NC)"
	$(CARGO) build

# Run tests
test:
	@echo "$(GREEN)Running unit tests...$(NC)"
	$(CARGO) test --lib
	@echo "$(GREEN)Running integration tests...$(NC)"
	$(CARGO) test --test integration

# Run tests with coverage
test-coverage:
	@echo "$(GREEN)Running tests with coverage...$(NC)"
	$(CARGO) tarpaulin --output-dir target/cov

# Run clippy linter
lint:
	@echo "$(YELLOW)Running clippy linter...$(NC)"
	$(CARGO) clippy --all-targets --all-features -- -D warnings

# Format code
fmt:
	@echo "$(YELLOW)Formatting code with rustfmt...$(NC)"
	$(CARGO) fmt --all

# Check code (fmt + lint + test)
check: fmt lint test

# Clean build artifacts
clean:
	@echo "$(GREEN)Cleaning build artifacts...$(NC)"
	$(CARGO) clean
	rm -rf target/cov

# Install binary
install: build
	@echo "$(GREEN)Installing ii to $(BINDIR)...$(NC)"
	install -D -m 755 $(BUILD_DIR)/ii $(DESTDIR)$(BINDIR)/ii
	@echo "$(GREEN)Installing man page...$(NC)"
	install -D -m 644 docs/ii.1 $(DESTDIR)$(MANDIR)/ii.1
	@echo "$(GREEN)Installation complete!$(NC)"

# Uninstall binary
uninstall:
	@echo "$(GREEN)Uninstalling ii...$(NC)"
	rm -f $(DESTDIR)$(BINDIR)/ii
	rm -f $(DESTDIR)$(MANDIR)/ii.1
	@echo "$(GREEN)Uninstallation complete!$(NC)"

# Run ii directly from source
run: debug
	@echo "$(GREEN)Running ii...$(NC)"
	$(BUILD_DIR)/ii $(filter-out $@,$(MAKECMDGOALS))

# Show version
version:
	$(CARGO) pkg --manifest-path Cargo.toml

# Generate documentation
doc:
	@echo "$(GREEN)Generating documentation...$(NC)"
	$(CARGO) doc --no-deps --open

# Build static binary
static:
	@echo "$(GREEN)Building static binary...$(NC)"
	$(CARGO) build --release --target x86_64-unknown-linux-musl

# Docker build
docker:
	@echo "$(GREEN)Building Docker image...$(NC)"
	docker build -t ii:latest .

# Help target
help:
	@echo "ii - Install It - Universal Package Manager"
	@echo ""
	@echo "Version: $(VERSION)"
	@echo ""
	@echo "Targets:"
	@echo "  all              - Build release binary (default)"
	@echo "  build            - Build release binary"
	@echo "  debug            - Build debug binary"
	@echo "  test             - Run all tests"
	@echo "  test-coverage    - Run tests with coverage report"
	@echo "  lint             - Run clippy linter"
	@echo "  fmt              - Format code with rustfmt"
	@echo "  check            - Run fmt, lint, and tests"
	@echo "  clean            - Clean build artifacts"
	@echo "  install          - Install ii to system"
	@echo "  uninstall        - Remove ii from system"
	@echo "  run              - Run ii directly from source"
	@echo "  version          - Show version information"
	@echo "  doc              - Generate documentation"
	@echo "  static           - Build static binary"
	@echo "  docker           - Build Docker image"
	@echo "  help             - Show this help message"

# Handle unknown targets by passing to run
%:
	@$(MAKE) run ARGS="$@"
