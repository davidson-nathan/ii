# Repository Management

Manage repositories used by ii to find DEB, RPM and tarball packages. These
commands store ii's repository configuration and synchronize it with its
database. They do not configure your distribution's native package sources.

## Add a repository

Use an HTTPS URL from the repository operator. For signed DEB and RPM sources,
obtain the key URL and verify its fingerprint independently before trusting it.
DEB repositories require a distribution. Supply it with `--dist` or as the
first positional argument after the URL.

```bash
ii repo add deb mozilla https://packages.mozilla.org/apt \
  --dist mozilla --component main \
  --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg
```

For an RPM repository, provide its base URL or a `.repo` file URL. ii attempts
to detect the key when one is not supplied.

```bash
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo \
  --key-url https://dl.google.com/linux/linux_signing_key.pub
```

A tarball repository points to an archive or download endpoint. Set `SHA256` to the trusted digest of the archive before installing it.

```bash
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64' \
  --archive-type tar.gz
ii refresh tar:
ii tar:vscode --checksum "$SHA256"
```

DEB and RPM sources require a key URL or successful key detection. The
`--no-key` option skips that requirement and weakens verification. Use it only
when you understand the risk. See [Signing and verification](../signing-keys.md).

## Inspect and remove repositories

```bash
ii repo list
ii repo search firefox
ii repo status
ii repo sync
ii repo remove mozilla
```

`repo status` reports differences between configuration files and the database.
`repo sync` applies those differences. Repository configuration is stored in
`~/.config/ii/repos.d/` in user mode or `/etc/ii/repos.d/` in system mode.

`ii repo search` searches configured repositories. If a repository search
fails, ii reports the failure even when other repositories return results.
Refresh selected repository types together with `ii refresh deb: rpm:`.

For system package operations, add and refresh ii repositories with sudo.
User-mode repositories are stored separately.

See [Permissions](../reference/permissions.md) and
[Cross-distribution installation](cross-install.md).

[Documentation index](../README.md)
