# Configuration Guide

## Directory Structure

### User-local Mode (Default)

```
~/.config/ii/
├── config.toml              # Main configuration
├── repos/                   # Repository configurations
│   ├── my-repo.toml
│   └── another-repo.toml
├── keys/                    # GPG keys
├── build/                   # Build directory
└── ii.log                   # Log file

~/.local/share/ii/
└── ii.db                    # History database

~/.cache/ii/
└── [downloaded packages]
```

### System-wide Mode

```
/etc/ii/
├── config.toml
├── repos/
├── keys/
└── build/

/var/lib/ii/
└── ii.db

/var/cache/ii/
└── [downloaded packages]

/var/log/ii/
└── ii.log
```

## Repository Configuration

### DEB Repository

```toml
# repos/my-repo.toml
name = "my-repo"
url = "https://deb.example.com"
enabled = true

[repo_type]
type = "deb"
dist = "jammy"
component = "main"
```

### RPM Repository

```toml
# repos/fedora-repo.toml
name = "fedora-repo"
url = "https://download.fedoraproject.org/pub/fedora/linux/releases"
enabled = true

[repo_type]
type = "rpm"
```

### Tarball Repository

```toml
# repos/my-apps.toml
name = "my-apps"
url = "https://example.com/tarballs"
enabled = true

[repo_type]
type = "tarball"
archive_type = "tar.gz"
install_path = "/opt/my-apps"
```

## Environment Variables

| Variable        | Description             | Default         |
| --------------- | ----------------------- | --------------- |
| `II_CONFIG_DIR` | Custom config directory | `~/.config/ii/` |
| `RUST_LOG`      | Logging level           | `info`          |

## Logging Levels

- `error` - Only errors
- `warn` - Warnings and errors
- `info` - Default level
- `debug` - Debug information
- `trace` - All messages

```bash
RUST_LOG=debug ii install vim
```

## Permissions

All directories use `0o755` permissions (readable/executable by all, writable by owner).
