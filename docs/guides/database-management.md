# SQLite database management

The first supported schema ships with ii v0.2.0. Databases from earlier
pre-release builds are unsupported. Create a fresh database for those builds.
Future releases can migrate supported schemas when a database is opened.
Databases from newer releases are refused.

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
The list also marks missing files. Use `ii db status --json` to inspect the
selected database's schema.
A one-command override leaves the saved selection unchanged. Database
selection changes ii's records and can affect future package operations.
Verify the selected path and host state before installing or removing packages.

## Back up and restore

```bash
ii db backup /absolute/path/snapshot.db
ii db restore /absolute/path/snapshot.db --dry-run
ii db restore /absolute/path/snapshot.db
# Or choose a new destination
ii db restore /absolute/path/snapshot.db --to /absolute/path/restored.db
```

Restore creates a new file beside the backup, such as `snapshot.restored.db`.
If that name exists, ii tries a numbered name. The dry run shows the proposed
destination. Use `--to <path>` to choose another destination. Existing files
and symlinks are never replaced. Restore leaves the active selection unchanged.
Register the restored database with `ii db add <name> <path>` after reviewing it.

## Upgrade databases

```bash
ii db upgrade --all --dry-run
ii db upgrade --all
```

The `--all` option processes the existing standard database and registered
databases in the selected scope, counting each file once. The dry run reports
schema versions without migrating files and fails if a database requires a
newer ii. Each database is committed independently. Migration snapshots
are retained beside the database in private `ii-migration-*` directories.
Backups contain sensitive history.

## Coordinate database and ii updates

Before updating ii, back up important databases and preview their schema versions.

```bash
ii db status --json
ii db upgrade --all --dry-run
ii update ii --check
```

The preview is optional and does not guarantee that migration will succeed.
You can continue using ii normally. It migrates each database when it opens it.
Use `ii db upgrade --all` when you want to migrate the databases in this scope
in advance.

## Downgrade before rolling back ii

Use `ii db downgrade --to <schema> --dry-run` to preview a registered
downgrade between supported schemas. The v0.2.0 schema has no supported
downgrade target. Future downgrade steps may discard data and require two
interactive confirmations. A verified snapshot is created before conversion.
Run `ii db upgrade` to resume upgrading a held database.

`ii self-rollback --dry-run` checks the previous binary's recorded schema
compatibility with the selected database. Check other registered databases
separately before using the previous binary with them.

Restore a snapshot to a new file to recover its complete earlier contents.
Review subsequent changes separately.

If migration fails, preserve the original database and its WAL files.
Inspect status and the reported snapshot. Resolve permissions, space or
locking issues before retrying. Never replace a live database with a
snapshot while ii or its workers are running.

[Documentation index](../README.md)
