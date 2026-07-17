# Testing Guide for ii

## Running Tests

```bash
# Run all tests
cargo test

# Run with nextest (faster, better output)
cargo nextest run

# Run only unit/integration tests
cargo test --lib
cargo test --test integration_*
```

## Test Philosophy

**Test business logic, not Rust traits.** Focus on application behavior, not compiler validation.

❌ **Don't test:** Default trait, basic constructors, getters/setters, standard library traits
✅ **Do test:** Parsing, validation, business logic, database ops, error handling, integration workflows

## Test Structure

### Unit Tests (~450 in `src/`)

Test business logic alongside production code:

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn test_parse_git_url() {
        let result = parse_package_type("git:https://github.com/user/repo");
        assert_eq!(result.unwrap(), PackageType::Git);
    }
}
```

Covers: package detection, CLI parsing, formatting, database access, caching, version comparison

### Integration Tests (~30 in `tests/`)

**Top-level:** `integration_privilege_workflow.rs`, `integration_sandbox_fix.rs`, `output_tests.rs`

**Suites:** `tests/integration/database/`, `tests/integration/workflow/`

## Test Fixtures (`tests/fixtures/`)

- **`test_db.rs`** - In-memory SQLite databases
- **`test_environment.rs`** - Temp directories & cleanup
- **`mock_packages.rs`** - Test package data

## Writing Integration Tests

```rust
#[test]
fn test_install_workflow() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let conn = Connection::open(temp_dir.path().join("test.db"))?;
    ii::core::schema::SchemaManager::initialize(&conn)?;

    let result = ii::app::install_package(&config, "vim").await?;

    assert!(result.is_success());
    Ok(())
}
```

## When to Add Tests

✅ **Unit tests:** Complex logic, validation, parsers, edge cases
✅ **Integration tests:** New workflows, bug fixes, schema changes, privilege/sandbox ops
⚠️ **Skip:** Simple data structures, trivial constructors, library delegation

## Test Maintenance

- Keep tests focused on one behavior
- Use descriptive names (`test_parse_git_url_with_subgroups`)
- Document regression prevention
- Remove trivial tests (Default traits, basic constructors)

**Current count:** ~480 tests (unit + integration)
