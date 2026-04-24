#!/usr/bin/env bash
set -euo pipefail

# Run ii database migrations outside runtime code.
#
# Usage:
#   scripts/run_db_migrations.sh /path/to/ii.db

SCHEMA_VERSION=4
DB_PATH="${1:-}"

if [[ -z "$DB_PATH" ]]; then
  echo "Usage: $0 /path/to/ii.db" >&2
  exit 1
fi

if [[ ! -f "$DB_PATH" ]]; then
  echo "Database not found: $DB_PATH" >&2
  exit 1
fi

if ! command -v sqlite3 >/dev/null 2>&1; then
  echo "sqlite3 is required but not installed." >&2
  exit 1
fi

has_table() {
  local table="$1"
  local exists
  exists="$(sqlite3 "$DB_PATH" "SELECT 1 FROM sqlite_master WHERE type='table' AND name='$table' LIMIT 1;")"
  [[ "$exists" == "1" ]]
}

has_column() {
  local table="$1"
  local column="$2"
  local exists
  exists="$(sqlite3 "$DB_PATH" "SELECT 1 FROM pragma_table_info('$table') WHERE name = '$column' LIMIT 1;")"
  [[ "$exists" == "1" ]]
}

ensure_column() {
  local table="$1"
  local column="$2"
  local definition="$3"

  if ! has_table "$table"; then
    return
  fi

  if ! has_column "$table" "$column"; then
    echo "[migrate] adding $table.$column"
    sqlite3 "$DB_PATH" "ALTER TABLE \"$table\" ADD COLUMN \"$column\" $definition;"
  fi
}

ensure_index() {
  local sql="$1"
  sqlite3 "$DB_PATH" "$sql"
}

echo "[migrate] running migrations on $DB_PATH"

# Migrations originally in src/core/schema.rs (v3 -> v4)
ensure_column "git_packages" "asset_name" "TEXT"
ensure_column "git_packages" "asset_format" "TEXT"
ensure_column "git_packages" "desktop_entry_path" "TEXT"
ensure_column "git_packages" "slot" "TEXT NOT NULL DEFAULT 'default'"
ensure_index "CREATE INDEX IF NOT EXISTS idx_git_packages_slot ON git_packages(slot);"

# Compatibility migration: installed_packages source/slot columns for legacy DBs
ensure_column "installed_packages" "source" "TEXT NOT NULL DEFAULT 'native'"
ensure_column "installed_packages" "slot" "TEXT NOT NULL DEFAULT 'default'"
ensure_index "CREATE INDEX IF NOT EXISTS idx_installed_packages_source ON installed_packages(source);"
ensure_index "CREATE INDEX IF NOT EXISTS idx_installed_packages_slot ON installed_packages(slot);"

# Migrations originally in src/core/history.rs (operations columns)
ensure_column "operations" "source" "TEXT NOT NULL DEFAULT 'native'"
ensure_column "operations" "slot" "TEXT DEFAULT 'default'"
ensure_column "operations" "version" "TEXT"
ensure_column "operations" "details" "TEXT"
ensure_column "operations" "undone" "INTEGER DEFAULT 0"
ensure_column "operations" "undone_at" "TEXT"
ensure_column "operations" "undone_by_id" "INTEGER"
ensure_column "operations" "command" "TEXT"
ensure_index "CREATE INDEX IF NOT EXISTS idx_operations_source ON operations(source);"

# Keep schema version metadata in sync after successful migrations.
sqlite3 "$DB_PATH" "
CREATE TABLE IF NOT EXISTS schema_version (
  version INTEGER PRIMARY KEY NOT NULL,
  applied_at TEXT NOT NULL
);
"

version_rows="$(sqlite3 "$DB_PATH" "SELECT COUNT(*) FROM schema_version;")"
if [[ "$version_rows" == "0" ]]; then
  sqlite3 "$DB_PATH" "INSERT INTO schema_version (version, applied_at) VALUES ($SCHEMA_VERSION, datetime('now'));"
else
  sqlite3 "$DB_PATH" "UPDATE schema_version SET version = $SCHEMA_VERSION, applied_at = datetime('now');"
fi

echo "[migrate] complete (schema_version=$SCHEMA_VERSION)"
