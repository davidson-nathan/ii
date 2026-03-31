# Git Release Installs

`ii` supports installing release assets directly from GitHub and GitLab with the `git:` prefix.

## URL Format

```bash
ii install git:https://github.com/OWNER/REPO
ii install git:https://gitlab.com/GROUP/PROJECT
```

The parser accepts nested GitLab groups and normalizes release API requests automatically.

## Asset Selection

By default, `ii` picks the best asset for the current platform and libc when possible.

Optional selectors:

- `--format <tar.gz|tar.xz|tar.bz2|rpm|deb|appimage>`
- `--asset <NUMBER|NAME>`
- `--version <tag>`
- `--prerelease`
- `--arch <x86_64|aarch64|armv7l|armhf|i686>`
- `--libc <gnu|musl>`

## Architecture and Libc Detection

When not overridden by flags:

- architecture is inferred from the current machine
- libc is inferred on Linux (`gnu` or `musl`)
- non-Linux targets skip libc matching

## Caching

Git release metadata is cached under:

- `<cache_dir>/git-metadata`

Use the cleanup command to clear metadata:

```bash
ii cleanup --git
ii cleanup --expired --git
ii cleanup --all
```

## Slot Support

Git installs support slots for tarball/AppImage assets:

```bash
ii install git:https://github.com/OWNER/REPO --slot nightly
```

For `deb`/`rpm` release assets, slot installs are rejected.
