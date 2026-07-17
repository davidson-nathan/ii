# Agent Guide for [PROJECT_NAME]

This document provides essential information for AI agents working in the [PROJECT_NAME] codebase.

## First Rules

- Read existing code before editing. Match local patterns.
- Prefer small, concrete changes over large refactors.
- Use provided build tools (Makefile, scripts, etc.) for standard workflows.
- Always verify changes work before considering them complete.
- When uncertain, ask for clarification rather than making assumptions.
- Never use em dashes (—). Use commas, colons, or parentheses instead.

## CRITICAL: No Autonomous Installs, Downloads, or Dependencies

You are FORBIDDEN from:
- Installing skills, plugins, MCP servers, or packages on your own.
- Downloading anything from the internet (`webfetch`, `curl`, `wget`, `git clone`, package managers).
- Adding dependencies to manifest files (`go.mod`, `package.json`, etc.) without explicit approval.
- Writing plan tasks or todos that involve "download", "install skill", or "set up MCP".

**If something external is needed**: STOP and ask. Create a blocker in `dev/blockers/` if unresolved. Violation = immediate halt.

## CRITICAL: Secrets & Environment Variables — ABSOLUTELY FORBIDDEN

⚠️ **This is the most important rule in this file. Violation exposes sensitive credentials.**

You MUST treat all secrets, credentials, tokens, and environment variables as strictly off-limits. Under no circumstances read, display, transmit, or log them.

### What you must NEVER read or expose

1. **Environment variables** — Never read (`env`, `echo $VAR`, `printenv`, `os.Getenv`) any variable, especially those containing `KEY`, `TOKEN`, `SECRET`, `PASSWORD`, `AUTH`, or whose value looks like a credential (long random string, JWT, base64 blob). Also never read `PATH`, `HOME`, `SHELL`, `USER`, `PWD`.

2. **Secret/credential files** — Never read: `.env*`, `keys/`, `secrets/`, `*.pem`, `*.key`, `*.cert`, `*credentials*`, `*secret*`, `*token*`, `service-account*`, `~/.ssh/`, `~/.aws/`, `~/.gcp/`.

3. **Config files with embedded credentials** — Do not read config files whose contents may contain secrets unless the task explicitly requires analyzing config structure and you have confirmed no credentials are embedded. Use targeted extraction instead of reading the full file.

### What to do instead

- To check if a variable is **set** (not its value): `test -n "${VAR_NAME+x}" && echo "set" || echo "unset"`
- To know which provider is configured: ask the user or read only non-sensitive config parts.
- **If you accidentally expose a secret**: stop immediately, never include it in output, warn the user to rotate it.

### Why this matters

AI output is sent to remote servers, logged, and may train models. Reading an env var = exfiltrating it. **First violation**: halt and warning. **Second**: session terminated.

## Project Overview

[PROJECT_DESCRIPTION — 2-4 sentences about what this project is and does.]

### Key Characteristics

- **[Trait 1]**: [Description]
- **[Trait 2]**: [Description]
- **[Trait 3]**: [Description]

### Dependencies

- **Required**: [List required tools/runtimes: language version, build tools, etc.]
- **Optional**: [List optional dependencies and what they enable]

## Essential Commands

### Building

```bash
# Build everything
[BUILD_COMMAND]

# Build specific components
[BUILD_SUBCOMMANDS]

# Clean build artifacts
[CLEAN_COMMAND]
```

### Testing

```bash
# Run full test suite
[TEST_COMMAND]

# Run specific test suite
[TEST_SUITE_COMMAND]

# Run specific test
[TEST_SINGLE_COMMAND]

# Run with verbose output
[TEST_VERBOSE_COMMAND]
```

### Running

```bash
# Start the application
[RUN_COMMAND]

# With debug flags
[DEBUG_COMMAND]
```

## Code Organization

The repository has two distinct layers: **project source** (varies per project) and the **development workflow** (`dev/`, fixed across all projects).

### Project Source Layout (varies — rename/restructure freely)

The folders below are examples. Every project differs: source may live in `src/`, `lib/`, `app/`, `cmd/`, `internal/`; tests may be colocated or in `tests/`/`__tests__/`/`test/`; config may be `config/`, `.config/`, or flat files at root. Use whatever convention fits the language and framework.

```
[project-root]/
├── src/                    # Application/library source (name varies: src, lib, app, cmd, internal)
├── tests/                  # Test suites (name/placement varies: tests, test, __tests__, colocated)
├── docs/                   # User and developer documentation
├── samples/                # Example usage (optional; may also be examples/, demos/)
├── config/                 # Configuration files (optional; may be .config/, etc/, or root)
└── scripts/                # Build/utility scripts (optional)
```

### Development Workflow (fixed — do NOT rename or restructure)

The `dev/` tree below is the standardized development workflow. It is identical across all projects. **Do not rename folders, change paths, or add project-specific subfolders here.** Only the contents (plan/issue/task files) change per project.

```
[project-root]/
└── dev/                        # Development workflow (FIXED structure)
    ├── plans/                  # Active implementation plans (kebab-case filenames)
    ├── tasks/                  # Task breakdowns by feature (one subfolder per feature)
    ├── blockers/               # Blocker documentation ({task-id}.md)
    ├── issues/                 # Active drift/bug/improvement reports
    │   ├── critical/           # Must-fix: correctness, security, broken behavior
    │   ├── high/               # Important but non-blocking: architecture, tooling
    │   ├── medium/             # Quality-of-life: documentation gaps, minor fixes
    │   └── low/                # Nice-to-have: optimizations, polish
    └── done/                   # Archive of completed work
        ├── plans/              # Completed plans (moved here when finished)
        └── issues/             # Completed issues (same severity subfolders)
            ├── critical/
            ├── high/
            ├── medium/
            └── low/
```

### Development Artifacts

- All plans go in `dev/plans/{kebab-case-name}.md`
- All tasks go in `dev/tasks/{feature-name}/`
- All blockers go in `dev/blockers/{task-id}.md`
- All issues go in `dev/issues/{severity}/{kebab-case-name}.md` where `{severity}` is one of `critical`, `high`, `medium`, `low`. Include frontmatter (title, status, impact, category, created, last_updated, author) and sections for Problem Statement, Affected Code, Proposed Solution, Phases, Risks, and Success Metrics. Issues document drift, bugs, and improvement opportunities distinct from feature work in `dev/plans/`.
- All documentation files should end with a `Last reviewed: YYYY-MM-DD` footer so freshness is visible at a glance.
- Date fields (`created`, `last_updated`, `Last reviewed` footers) must use the actual current date obtained by running `date +%Y-%m-%d` when needed. Do not hardcode or guess dates.
- Use kebab-case for all filenames.
- When a plan or issue is fully completed, move it to `dev/done/plans/` or `dev/done/issues/{severity}/` respectively.

### Documentation Standards

- Use Mermaid for complex diagrams, ASCII for simple ones
- Maximum information density — no filler words

## Git Workflow (Read-Only)

**Git Commands are FORBIDDEN**
- Never execute ANY git write operations (`git add`, `git stash`, `git commit`, `git push`, `git pull`, `git merge`, `git rebase`, `git checkout`, `git branch`, `git reset`, `git fetch`, `git cherry-pick`, `git tag`, `git blame`, `git clean`, `git restore`, `git revert`, `git submodule`).
- Provide instructions for manual execution only
- All git read operations (status, log, diff, show, branch -l, etc.) are allowed

## Testing Patterns

### Test Structure

Integration tests follow a consistent pattern:

```[LANGUAGE]
// Example test structure — replace with actual project pattern
func TestFeatureName(t *testing.T) {
    // Arrange
    input := ...

    // Act
    result := functionUnderTest(input)

    // Assert
    assert.Equal(t, expected, result)
}
```

### Test Helpers

Refer to existing tests in the test directories for usage patterns.

### Test Output Logs

Failed tests write detailed logs to `[TEST_LOG_DIR]/<package>/<testfile>.log`.
Logs contain: source code, expected output, actual output — useful for debugging without re-running tests.

## Code Style and Conventions

### Naming Conventions

- **[Category 1]**: [Convention — e.g., PascalCase, camelCase, snake_case]
- **[Category 2]**: [Convention]
- **[Category 3]**: [Convention]

### Error Handling

- [Describe the project's error handling philosophy and patterns]

### Comment Standards

**Package-Level Comments:**
Do not modify existing package-level comments unless:
- Creating a new package, or
- Explicitly instructed with clear specification
Preserve all existing package documentation to avoid confusion.

**Code Comments:**
Write professional, technical comments only.
No conversational or draft/dev comments permitted in code.
All comments must be production-ready and formally written.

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

1. Format code
2. Run linters
3. Verify all tests pass
4. Update relevant documentation

### Making Changes

1. **Understand the target**: Which component/layer does this affect?
2. **Locate files**: Use search tools to find relevant code
3. **Check platform constraints**: Are there platform-specific files?
4. **Write tests first**: Add tests to the appropriate test directory
5. **Implement**: Follow existing patterns in similar code
6. **Test**: Run the test suite to verify

## Issue Creation Protocol

When working on implementation tasks, agents may encounter bugs, drift, or improvement opportunities that are out of scope for the current task. Follow this protocol to decide whether to fix immediately or document for later work.

### When to Fix Immediately

Fix the issue directly if it meets these criteria:
- Directly related to the current task
- Small and well-understood (under 30 minutes of work)
- Has clear acceptance criteria
- Blocks completion of the current task
- Affects critical functionality (correctness, security, data integrity)

### When to Create an Issue

Create an issue file in `dev/issues/` if it meets any of these criteria:
- Out of scope for the current task
- Requires significant investigation (over 30 minutes)
- Complex and needs careful planning
- Non-critical (doesn't block current work)
- Affects non-essential features
- Could introduce regressions in other areas
- Needs design discussion

### Issue Creation Process

1. **Determine severity** based on impact:
   - `critical`: Broken core functionality, security issues, data loss
   - `high`: Important features not working, affects multiple tests
   - `medium`: Quality-of-life issues, documentation gaps
   - `low`: Nice-to-have improvements, minor optimizations

2. **Create the issue file** in `dev/issues/{severity}/{kebab-case-name}.md`
   - Use the frontmatter template (title, status, impact, category, created, last_updated, author)
   - Include sections for: Problem Statement, Affected Code, Proposed Solution, Phases, Risks, Success Metrics
   - Use descriptive filenames that summarize the issue

3. **Keep current work focused**
   - Complete the original task as planned
   - Don't mix the issue fix with the current task
   - Update the plan file to reference the new issue if applicable

### Examples

**Fix immediately:**
- Dead code removal that's clearly unreachable
- Typo in error message
- Syntax error causing compilation failure
- Off-by-one error in a loop you're already modifying

**Create an issue:**
- Discovered a bug in an unrelated module while working on a feature
- Found performance issues in a core function while implementing something else
- Noticed missing documentation for an existing feature
- Identified that error messages could be more helpful but the current ones work

## When You're Stuck

1. **Search the codebase**: Use search tools to find relevant code by keyword
2. **Check tests**: Similar features may have tests showing usage patterns
3. **Read docs**: Check `docs/` for guides and examples
4. **Review samples**: Check `samples/` for working examples
5. **Check platform constraints**: Ensure you're editing the right platform file
6. **Run with debug flags**: Enable verbose/debug output to trace execution flow

## Code Review Priorities

- **Safety**: No dangerous operations without confirmation
- **Correctness**: Ensure code does what it's supposed to
- **Performance**: Avoid unnecessary allocations or slow operations
- **Testing**: Good coverage for core logic
- **Documentation**: Clear comments and docs
- **Maintainability**: Follow existing patterns

---

Remember: This is a living document. Update it when you discover new patterns or gotchas. Help future agents by documenting your findings.
