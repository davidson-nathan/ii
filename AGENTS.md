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


## Code Comment Standards

Comments must be professional and purposeful. Avoid noise, personal notes, or development artifacts.

### Allowed Comment Types

| Type                     | Format                  | Purpose                                         |
| ------------------------ | ----------------------- | ----------------------------------------------- |
| **Documentation**        | `/** ... */` or `///`   | Public API, complex logic, non-obvious behavior |
| **Inline clarification** | `//`                    | Brief explanation of *why*, not *what*          |
| **TODO**                 | `// TODO: description`  | Known technical debt requiring future work      |
| **FIXME**                | `// FIXME: description` | Broken/buggy code needing repair                |
| **NOTE**                 | `// NOTE: description`  | Critical context, warnings, or assumptions      |
| **XXX**                  | `// XXX: description`   | Dangerous/hack code requiring careful review    |

### Prohibited

- Development plans, brainstorming, or personal reminders
- Chat-style commentary (`// hmm`, `// maybe?`, `// idk`)
- Dead code blocks commented out
- Version control info (`// added by X on Y`)
- Obvious restatements of what the code does

### Examples

**Good:**
```c
// Normalize input before validation
// TODO: Replace with connection pooling when load > 100 req/s
// NOTE: Assumes input is already normalized by caller
// FIXME: Race condition on concurrent access to cache
```

**Bad:**
```c
// trying something out
// might need to change this later
// phase 2 planning: add caching here
// this is probably wrong but works for now
```

---

## SHIJI_GUIDE

Guide for AI agents to extract, search, and analyze code in large projects.

## Quick Reference

| Priority | Task                 | Command                         |
| -------- | -------------------- | ------------------------------- |
| 1        | Extract code context | `shiji ctx <path> [flags]`      |
| 2        | Scan for patterns    | `shiji scan [paths...] [flags]` |
| 3        | Search by meaning    | `shiji search "query"`          |
| 3b       | Find files by name   | `find [pattern]`                |
| 4        | Map structure        | `shiji map [path]`              |
| 5        | Get overview         | `shiji overview`                |

---

## 1. EXTRACT — Get Code Context (Priority 1)

### Context Extraction (ctx)

Primary command for getting AI-ready code context.

```bash
# Basic extraction (auto strategy)
shiji ctx src/

# Extract from specific files
shiji ctx src/main.go src/utils.go
```

See [Strategy Selection](#strategy-selection) for all strategies (ensemble, clustered, tree, grep, etc.).

### Using Linux grep/ripgrep Directly

For direct grep/ripgrep usage (returns matching lines, not AI-ready context):

```bash
# Using ripgrep (default)
rg "pattern" src/

# Using grep
grep -r "pattern" src/

# With context
rg -C 3 "pattern" src/
```

**Note:** `ctx --grep` wraps ripgrep for AI context. Use direct grep/ripgrep for quick line-based results.

### Targeted Extraction

Extract specific parts of files by symbol type:

```bash
# Extract functions
shiji ctx src/auth.go --fn "Login"
shiji ctx src/ --function "main"

# Extract structs
shiji ctx src/models.go --struct "User"
shiji ctx src/ --interface "Repository"

# Extract classes (Python/JS/TS)
shiji ctx app.py --class "UserView"

# Extract types
shiji ctx src/types.go --type "UserID"

# Extract specific code elements
shiji ctx src/ --import             # Import statements only
shiji ctx src/ --test               # Test functions only
shiji ctx src/ --const              # Constants only
shiji ctx src/ --main               # Main function
shiji ctx src/ --init              # Init functions
shiji ctx src/ --api                # API annotations
shiji ctx src/ --route              # Route handlers
shiji ctx src/ --error              # Error variables
shiji ctx src/ --benchmark          # Benchmark functions
shiji ctx src/ --TODO               # TODO comments
shiji ctx src/ --FIXME              # FIXME comments
shiji ctx src/ --log                # Logging calls
```

### Line Range Extraction

```bash
# Extract specific lines
shiji ctx main.go --range "1-50"
shiji ctx main.go --range "100-200"

# Multiple ranges
shiji ctx main.go --range "1-50,100-150,200-250"
```

### Grep/Ripgrep Pattern Search

```bash
# Regex pattern search
shiji ctx --grep "func.*Request" src/
shiji ctx --grep "type.*struct" src/
shiji ctx --grep "defer.*Close" src/

# Ripgrep with context
shiji ctx --grep "auth|Auth|AUTH" src/ --grep-strategy ripgrep

# Case-insensitive
shiji ctx --grep "function" -I src/

# Multiline mode
shiji ctx --grep "^func.*$" -m src/
```

### Token Management

```bash
# Show token count
shiji ctx src/ --tokens

# Auto-trim to fit token budget
shiji ctx src/ --trim

# Manual token budget
shiji ctx src/ --trim-budget 32000

# Monitor tokens
shiji ctx src/ --token-monitor --token-budget 32000
```

**All ctx Flags:**
- `--strategy` — auto, ensemble, clustered, grep, ripgrep, tree, regex, embeddings
- `--include, -i` — Include patterns (e.g., `.go`, `.ts`)
- `--exclude, -x` — Exclude patterns
- `--exclude-dir, -e` — Exclude directories
- `--fn` — Find function by name
- `--struct` — Find struct by name
- `--interface` — Find interface by name
- `--method` — Find method by name
- `--type` — Find type alias
- `--class` — Find class (Python/JS/TS)
- `--import` — Extract imports
- `--test` — Extract tests
- `--const` — Extract constants
- `--var` — Extract variables
- `--main` — Extract main
- `--init` — Extract init
- `--api` — Extract API annotations
- `--route` — Extract routes
- `--error` — Extract errors
- `--benchmark` — Extract benchmarks
- `--TODO` — Extract TODOs
- `--FIXME` — Extract FIXMEs
- `--log` — Extract logs
- `--range` — Line range (N-M)
- `--grep` — Grep pattern
- `--grep-strategy` — rg, ripgrep, grep, fuzzy
- `--case-insensitive, -I` — Case insensitive
- `--multiline, -m` — Multiline
- `--dotall, -S` — Dotall
- `--tokens` — Show token count
- `--trim` — Auto-trim to budget
- `--trim-budget` — Token budget
- `--token-monitor` — Enable monitoring
- `--token-budget` — Budget for monitoring
- `--rev` — Git commit to read from
- `--output, -o` — Output file
- `--stdout, -s` — Output to stdout
- `--clipboard, -c` — Copy to clipboard
**Strategy Query Requirements:**
- `--strategy tree`, `--strategy regex`, and `--strategy algorithm` require a query flag
- Provide queries via: `--auto "query"`, `--fn "name"`, `--class "name"`, `--struct "name"`, `--section "X.Y"`, or `--grep "pattern"` (for regex)
- Use default strategy (no `--strategy` flag) for simple file collection without queries
- Example: `shiji ctx src/ --strategy tree --fn "main"`

---

## 2. SCAN — Find Patterns (Priority 2)

### Scan (Pattern-Based Code Search)

Finds code patterns by preset or regex. Returns code content with line numbers.

```bash
# Use presets for common patterns
shiji scan --preset logs              # Print/logging statements
shiji scan --preset todos             # TODO/FIXME comments
shiji scan --preset errors            # Error handling patterns
shiji scan --preset security          # Security issues
shiji scan --preset debug             # Debug statements
shiji scan --preset perf              # Performance anti-patterns

# Custom patterns
shiji scan --pattern "fmt\\.Print.*" --lang go
shiji scan --pattern "TODO|FIXME" -i
shiji scan --pattern "func.*Request"

# Filter by language
shiji scan --preset logs --lang go
shiji scan --preset security --lang py,ts
shiji scan --preset errors --lang "python,javascript"

# Exclude paths
shiji scan --preset logs --exclude vendor/,node_modules/,dist/

# Complexity analysis
shiji scan --complexity --threshold 20

# Output options
shiji scan --preset errors --json
shiji scan --preset todos --clipboard
```

**Preset Patterns:**

| Preset     | Matches                                                 |
| ---------- | ------------------------------------------------------- |
| `logs`     | fmt.Print*, log.*, console.*, print(), logging.*        |
| `debug`    | Debug statements, print statements, debugger statements |
| `errors`   | Error handling: throw, catch, panic, reportError        |
| `todos`    | TODO, FIXME, HACK, XXX, BUG, OPTIMIZE                   |
| `security` | eval, exec, password, secret, token, api_key            |
| `perf`     | Performance anti-patterns                               |

**Flags:**
- `--preset` — logs, todos, errors, security, debug, perf
- `--pattern, -p` — Custom regex
- `--lang, -l` — Languages (go, py, js, ts, etc.)
- `--exclude, -x` — Exclude paths
- `--complexity` — Scan cyclomatic complexity
- `--threshold` — Complexity threshold (default: 15)
- `--multiline, -m` — Multiline mode
- `--dotall, -S` — Dot matches newlines
- `--ignore-case, -i` — Case-insensitive
- `--json` — JSON output
- `--clipboard, -c` — Copy results

### Using Linux grep/ripgrep Directly

For quick line-based searches:

```bash
# ripgrep (recommended)
rg "pattern" src/

# grep
grep -r "pattern" src/

# With context
rg -C 3 "pattern" src/
```

---

## 3. SEARCH — Find by Meaning (Priority 3)

### Semantic Search (Embeddings)

Finds code by **meaning**, not exact keywords. Returns actual code content with similarity scores.

```bash
# Basic semantic search (returns code content)
shiji search "authentication middleware"
shiji search "database connection pool"
shiji search "error handling pattern"

# Control results
shiji search "API endpoint" --top 10
shiji search "cache" --code          # Code files only
shiji search "config" --config        # Config files only
shiji search "settings" --split       # Half code, half config

# Search modes
shiji search "logging" --hash         # Faster hash-based
shiji search "query" --reindex        # Force re-index

# Output
shiji search "auth" --json
shiji search "data" --clipboard
```

**Flags:**
- `--top, -k` — Results count (default: 5)
- `--code` — Source files only
- `--config` — Config files only
- `--mixed` — All files (default)
- `--split` — Half code, half config
- `--hash` — Faster hash-based embeddings
- `--reindex` — Re-index codebase
- `--json` — JSON output
- `--clipboard, -c` — Copy results

### Fuzzy Search (Pattern Matching)

Typo-tolerant text search. Returns code content with match scores.

```bash
# Pattern search (tolerates typos)
shiji fuzzy "usr" --path ./src
shiji fuzzy "handler" --limit 5

# Filter by file type
shiji fuzzy "config" --ext go,ts,py
shiji fuzzy "test" --ext go --exclude test

# Control output
shiji fuzzy "data" --max-content 1000
shiji fuzzy "func" --case            # Case-sensitive

# Scoring
shiji fuzzy "main" --score-algo fuzzy
shiji fuzzy "func.*main" --score-algo regex
shiji fuzzy "auth" --score-threshold 0.8

# Interactive (requires fzf)
shiji fuzzy --fzf "query"
```

**Flags:**
- `--path, -p` — Search path (default: .)
- `--ext, -e` — File extensions
- `--limit, -l` — Max results (default: 10)
- `--context, -c` — Context lines
- `--max-content` — Chars per result (default: 500)
- `--case` — Case-sensitive
- `--ignore-case, -i` — Case-insensitive
- `--score-algo` — fuzzy or regex
- `--score-threshold` — Min score (0.0-1.0)
- `--json` — JSON output
- `--clipboard, -C` — Copy results

### Find — Locate Files

Unix `find` command. Returns file names only (not content).

```bash
# Find files by name pattern
find . -name "*.py"
find . -name "auth*"

# Find in directory
find src/ -name "*.go"

# Find by type
find . -type d          # Directories
find . -type f          # Files

# Find by size
find . -size +100k
```

**Key difference:**
- `find` → Returns file names only
- `ctx`/`scan`/`search` → Returns code/content

---

## 4. MAP — Project Structure (Priority 4)

### Map — Directory Tree

Visualize codebase organization. Returns directory tree structure.

```bash
# Generate directory map
shiji map

# Control depth
shiji map --depth 2                  # Shallow
shiji map --depth 10                 # Deep

# Filter
shiji map --lang go,ts              # Code directories only
shiji map src/ --depth 3

# Show descriptions
shiji map --desc

# Additional ignores
shiji map --ignore "vendor,node_modules"
```

**Flags:**
- `--depth, -d` — Max depth (default: 3)
- `--desc` — Show package/file descriptions
- `--ignore, -i` — Additional ignore patterns
- `--lang` — Filter by language

---

## 5. OVERVIEW — AI Summary (Priority 5)

### Overview — Project Summary

Generate AI-powered comprehensive project overview.

```bash
# Generate overview
shiji overview

# To stdout
shiji overview -s

# Skip sections
shiji overview --skip git,stats

# Control detail
shiji overview --snippets 20 --signatures 50 --depth 4

# Use API/local
shiji overview --api
shiji overview --local
```

**Note:** Use when you need a complete project summary. For quick understanding, `shiji map` is faster.

**Flags:**
- `--output, -o` — Output file
- `--stdout, -s` — Print to stdout
- `--depth, -d` — Tree depth (default: 4)
- `--snippets, -n` — Code snippets (default: 10)
- `--signatures` — API signatures (default: 25)
- `--skip` — Skip sections (summary,map,snippets,api,diagrams,deps,git,todos,stats)
- `--local` — Use local model
- `--api` — Use API provider
- `--json` — JSON output

---

## 6. SLICE & SPLIT — File Division

### Slice — Extract Symbols

Extract specific symbols from files.

```bash
# Extract function by name
shiji slice src/auth.go --name "Login"

# Extract line range
shiji slice src/main.go --lines "10-50"

# Strategies
shiji slice pkg/api/client.go --name "GetUser" --strategy symbol
shiji slice src/handlers.go --name "HandleRequest" --strategy sig

# Keep comments
shiji slice src/auth.go --name "ValidateToken" --keep-comments

# Copy to clipboard
shiji slice src/main.go --name "main" --clipboard
```

**Flags:**
- `--name, -n` — Symbol name
- `--lines, -l` — Line range (N-M)
- `--strategy` — symbol, sig, var, range
- `--keep-comments` — Keep comments
- `--embedding` — Use semantic search
- `--clipboard, -c` — Copy results

### Split — Manual Chunking

Split large files/diffs into pieces for review.

```bash
# Split large diff
shiji split large.diff -n 4

# Get specific part
shiji split large.diff -n 4 --part 2 -c

# Process each part
shiji split large.diff -n 4 --part 1 -c | shiji api "Review part 1"
shiji split large.diff -n 4 --part 2 -c | shiji api "Review part 2"
shiji split large.diff -n 4 --part 3 -c | shiji api "Review part 3"
shiji split large.diff -n 4 --part 4 -c | shiji api "Review part 4"

# Chain with diff
shiji diff + split -n 4 --part 1 -c
```

**Flags:**
- `--num, -n` — Number of parts (default: 4)
- `--part, -p` — Which part (1-indexed)
- `--clipboard, -c` — Copy to clipboard
- `--out, -o` — Output directory
- `--stdin` — Read from clipboard

---

## 7. DIFF — Code Changes

### Diff — Get Changes

Get AI-ready diffs of changes.

```bash
# Current changes
shiji diff

# Specific paths
shiji diff src/auth/

# Staged only
shiji diff --staged

# Compact output
shiji diff --compact

# Filter
shiji diff --include ".go" --exclude "_test.go"

# Raw git diff
shiji diff --raw
```

**Flags:**
- `--staged` — Staged only
- `--compact` — Compact output
- `--include` — Include patterns
- `--exclude` — Exclude patterns
- `--raw` — Raw git diff
- `--json` — JSON output
- `--clipboard, -c` — Copy results

---

## Global Flags

```bash
# Disable clipboard (for scripts)
shiji -n search "query"
shiji -n ctx src/

# Markdown output (clean, no ANSI)
shiji --md ctx src/
shiji --md search "query"

# AI-optimized (markdown + metadata)
shiji --ai ctx src/
shiji --ai overview

# Debug mode
shiji --debug search "query"
```

---

## When to Use What

### Decision Guide

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         WHAT DO YOU WANT?                                    │
└─────────────────────────────────────────────────────────────────────────────┘

  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐
  │ EXTRACT CODE │  │ FIND PATTERNS│  │FIND BY MEANING│  │ FILE STRUCTURE│
  │  ctx         │  │  scan        │  │  search      │  │  map         │
  │              │  │              │  │  fuzzy       │  │  overview    │
  │ --fn, --class│  │ --preset     │  │              │  │              │
  │ --grep       │  │ --pattern    │  │              │  │              │
  └──────────────┘  └──────────────┘  └──────────────┘  └──────────────┘
```

### Quick Reference

| Goal                      | Command                        |
| ------------------------- | ------------------------------ |
| Extract code content      | `shiji ctx <path>`             |
| Extract specific function | `shiji ctx --fn "name"`        |
| Extract specific class    | `shiji ctx --class "name"`     |
| Extract line range        | `shiji ctx --range "N-M"`      |
| Search by regex pattern   | `shiji ctx --grep "pattern"`   |
| Find error patterns       | `shiji scan --preset errors`   |
| Find security issues      | `shiji scan --preset security` |
| Find TODO/FIXME comments  | `shiji scan --preset todos`    |
| Find by semantic meaning  | `shiji search "description"`   |
| Find with typo tolerance  | `shiji fuzzy "pattern"`        |
| Locate files by name      | `find . -name "pattern"`       |
| Show directory tree       | `shiji map`                    |
| Generate AI summary       | `shiji overview`               |
| Auto-fit to token budget  | `shiji ctx --trim`             |
| Split into chunks         | `shiji split <file> -n N`      |

### Handling Large Content

| Problem            | Solution                                               |
| ------------------ | ------------------------------------------------------ |
| Know exact symbol  | `shiji ctx --fn "name"` or `shiji slice --name "name"` |
| Need AI to decide  | `shiji ctx --trim` or `shiji ctx --trim-budget 16k`    |
| Large diff/file    | `shiji split <file> -n 4`                              |
| Group related code | `shiji ctx --strategy clustered`                       |

---

## Strategy Selection

| Strategy     | Description                                              | Example                                              |
| ------------ | -------------------------------------------------------- | ---------------------------------------------------- |
| `auto`       | Auto-select best (default, no query needed)              | `shiji ctx src/`                                     |
| `ensemble`   | Combines tree-sitter + regex + embeddings (no query)     | `shiji ctx src/ --strategy ensemble`                 |
| `clustered`  | Groups related code using embeddings (no query)          | `shiji ctx src/ --strategy clustered`                |
| `tree`       | Tree-sitter based (requires query flag)                  | `shiji ctx src/ --strategy tree --fn "main"`         |
| `algorithm`  | Algorithm-based extraction (requires query flag)         | `shiji ctx src/ --strategy algorithm --fn "main"`    |
| `grep`       | Uses ripgrep for pattern matching (no --strategy needed) | `shiji ctx --grep "pattern"`                         |
| `ripgrep`    | Ripgrep with more context (no --strategy needed)         | `shiji ctx --grep "pattern" --grep-strategy ripgrep` |
| `regex`      | Plain regex extraction (requires --grep or --auto)       | `shiji ctx --strategy regex --grep "pattern"`        |
| `embeddings` | Semantic similarity retrieval (no query needed)          | `shiji ctx --strategy embeddings`                    |

---

## Scenario Workflows

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         UNDERSTAND PROJECT STRUCTURE                         │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  Need quick view?  ──────►  shiji map                                      │
│                                                                             │
│  Need AI summary?  ──────►  shiji overview                                 │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────────┐
│                              FIND CODE                                       │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  Know what it does?  ──────►  shiji search "description"                    │
│                                                                             │
│  Know the name (with typos)?  ──────►  shiji fuzzy "pattern"               │
│                                                                             │
│  Know exact pattern?  ──────►  shiji scan --pattern "regex"                │
│                                                                             │
│  Need presets (errors, security)?  ──────►  shiji scan --preset <type>     │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────────┐
│                            EXTRACT CONTENT                                   │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  Need full code context?  ──────►  shiji ctx <path>                         │
│                                                                             │
│  Need specific function?  ──────►  shiji ctx --fn "name"                   │
│                                                                             │
│  Need specific class?  ──────►  shiji ctx --class "name"                   │
│                                                                             │
│  Need line range?  ──────►  shiji ctx --range "N-M"                        │
│                                                                             │
│  Need imports/tests/constants?  ──────►  shiji ctx --import, --test, etc  │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────────┐
│                          HANDLE LARGE CONTENT                                │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  Context too large for AI?  ──────►  shiji ctx --trim                      │
│                                                                             │
│  Need exact size limit?  ──────►  shiji ctx --trim-budget <tokens>         │
│                                                                             │
│  Need to split file manually?  ──────►  shiji split <file> -n <parts>     │
│                                                                             │
│  Need related code grouped?  ──────►  shiji ctx --strategy clustered       │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────────┐
│                            REVIEW CHANGES                                    │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  See current changes?  ──────►  shiji diff                                  │
│                                                                             │
│  Need to split diff for review?  ──────►  shiji split <diff> -n <parts>    │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

---

## Command Summary

- `ctx` — Extracts code content using multiple strategies (tree-sitter, regex, embeddings)
- `scan` — Searches code for patterns (errors, security, TODOs, logs, etc.)
- `search` — Finds code by semantic meaning using embeddings
- `fuzzy` — Fast typo-tolerant pattern matching
- `find` — Unix find command, locates files by name
- `map` — Shows directory tree structure
- `overview` — Generates AI-powered project summary
- `slice` — Extracts specific symbols (functions, classes) from files
- `split` — Divides large files into chunks
- `diff` — Shows git changes
- `--trim` — Auto-fits content to token budget
- `--tokens` — Shows token count in output
