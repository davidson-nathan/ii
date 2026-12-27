# SQLite database management

ii upgrades the selected database on first use after an application update.
A current database opens without migration. A database from a newer ii is
refused. Upgrading the binary does not require access to every user's files.

## Select a database

```bash
ii db list
ii db list --json
ii db status --json
ii db create work /absolute/path/work.db
ii db add archive /absolute/path/archive.db
ii db use work
ii --database archive history
ii db use standard
```

Registrations and the default selection are scoped to the current user or
system mode. Use `--user` or `--system` to choose the scope explicitly.
The list shows the standard database and registered databases, the active
selection and the saved default. Use `ii --database <name> db list` to see
the selection for one invocation. `standard` selects the standard path.
A one-command override leaves the saved selection unchanged. Database
selection changes ii's records and can affect future package operations.
Verify the selected path and host state before installing or removing packages.

## Back up and restore

```bash
ii db backup /absolute/path/snapshot.db
ii db restore /absolute/path/snapshot.db --dry-run
ii db restore /absolute/path/snapshot.db
```

Restore creates a new file beside the backup. Use `--to <path>` to choose
another destination. Existing files are never replaced. Register the restored
database with `ii db add <name> <path>` after reviewing it.

## Upgrade databases

```bash
ii db upgrade --all --dry-run
ii db upgrade --all
```

The `--all` option processes the standard and registered databases in the
selected scope. Each database is committed independently. Migration snapshots
are retained beside the database in private `ii-migration-*` directories.
Backups contain sensitive history.

## Coordinate database and ii updates

Before updating ii, back up important databases and preview their schema versions.

```bash
ii db status --json
ii db upgrade --all --dry-run
ii update ii --check
```

The preview does not migrate databases or guarantee that migration will succeed.
Migration occurs when ii opens a database.

## Downgrade before rolling back ii

```bash
ii db downgrade --to 1 --dry-run
ii db downgrade --to 1
```

Schema 2 to 1 discards operation verification evidence. The command displays
the count and requires two interactive confirmations, including a typed
phrase. A verified snapshot is created before conversion. Re-upgrading
creates an empty verification table and cannot reconstruct lost evidence.
The current ii holds the database at the target version until you run
`ii db upgrade`. An older compatible ii can use the downgraded schema.

`ii self-rollback --dry-run` checks the previous binary's recorded schema
compatibility with the selected database. Rollback is refused if the database
is newer than the previous receipt permits. Older receipts may lack schema
information and cause rollback to be refused even after a downgrade. Rollback
preserves the older schema and may skip recording the rollback in history. Keep
the current binary and use a compatible installation or a reviewed backup
for recovery. Check other registered databases separately before using the
older binary with them.

Restore a snapshot to a new file to recover its complete earlier contents.
Review subsequent changes separately.

If migration fails, preserve the original database and its WAL files.
Inspect status and the reported snapshot. Resolve permissions, space or
locking issues before retrying. Never replace a live database with a
snapshot while ii or its workers are running.

[Documentation index](../README.md)
