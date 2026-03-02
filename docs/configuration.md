# Configuration Guide

## Directory Structure

The ii configuration follows Linux conventions with user configs in `~/.config/ii/` and system configs in `/etc/ii/`.

### User-local Mode (Default)

```
~/.config/ii/
├── ii.conf              # Main configuration file
├── repos.d/             # Repository configurations (.conf)
│   ├── my-repo.conf
│   └── another-repo.conf
├── apps.d/              # App customizations (.conf)
│   ├── vscode.conf
│   └── firefox.conf
├── user.d/              # User package configurations (.conf)
├── keyrings/            # GPG keyrings
├── build/               # Build directory
└── ii.log               # Log file

~/.local/share/ii/
└── ii.db                # History database

~/.cache/ii/
└── [downloaded packages]
```

### System-wide Mode (Requires root/sudo)

```
/etc/ii/
├── ii.conf              # Main configuration file
├── repos.d/             # Repository configurations (.conf)
├── apps.d/              # App customizations (.conf)
├── system.d/            # System package configurations (.conf)
├── keyrings/            # GPG keyrings
├── build/               # Build directory
└── ii.log               # Log file

/var/lib/ii/
└── ii.db                # History database

/var/cache/ii/
└── [downloaded packages]
```

## Configuration Directories

| Directory   | User Mode               | System Mode         | Purpose                       |
| ----------- | ----------------------- | ------------------- | ----------------------------- |
| `repos.d/`  | `~/.config/ii/repos.d/` | `/etc/ii/repos.d/`  | Repository configurations     |
| `apps.d/`   | `~/.config/ii/apps.d/`  | `/etc/ii/apps.d/`   | App customizations            |
| `user.d/`   | `~/.config/ii/user.d/`  | -                   | User package configurations   |
| `system.d/` | -                       | `/etc/ii/system.d/` | System package configurations |

All configuration files use the `.conf` extension and are written in TOML format for consistency.

## Breaking Changes (v2.0)

This version introduces breaking changes to the configuration system:

### Old Format (No Longer Supported)
- Repository configs: `~/.config/ii/repos/*.toml`
- App configs: `~/.config/ii/apps/*.toml`

### New Format
- Repository configs: `~/.config/ii/repos.d/*.conf` (user) or `/etc/ii/repos.d/*.conf` (system)
- App configs: `~/.config/ii/apps.d/*.conf` (user) or `/etc/ii/apps.d/*.conf` (system)
- User packages: `~/.config/ii/user.d/*.conf`
- System packages: `/etc/ii/system.d/*.conf`

**Migration required:** Existing configurations must be manually moved to the new directories and renamed from `.toml` to `.conf`.

## Repository Configuration

Repository configurations are stored in `repos.d/` with `.conf` extension.

### DEB Repository

```toml
# repos.d/my-repo.conf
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
# repos.d/fedora-repo.conf
name = "fedora-repo"
url = "https://download.fedoraproject.org/pub/fedora/linux/releases"
enabled = true

[repo_type]
type = "rpm"
```

### Tarball Repository

```toml
# repos.d/my-apps.conf
name = "my-apps"
url = "https://example.com/tarballs"
enabled = true

[repo_type]
type = "tarball"
archive_type = "tar.gz"
install_path = "/opt/my-apps"
```

## App Configuration

App customizations are stored in `apps.d/` with `.conf` extension. These customizations allow you to:

- Set custom display names for applications
- Use custom desktop files
- Define post-installation hooks

### App Config File Format

```toml
# apps.d/vscode.conf
package_name = "vscode"
custom_name = "Visual Studio Code"
custom_desktop = "/path/to/custom.desktop"

[post_hook]
type = "post"
script_path = "/path/to/post-install.sh"
enabled = true

[pre_hook]
type = "pre"
script_path = "/path/to/pre-install.sh"
enabled = true
```

### Hook Environment Variables

When hooks are executed, the following environment variables are available:

| Variable         | Description                 |
| ---------------- | --------------------------- |
| `II_INSTALL_DIR` | Installation directory path |
| `II_HOOK_TYPE`   | Hook type (pre or post)     |

### Hook Script Example

```bash
#!/bin/sh
# post-install.sh

echo "Running post-installation hook..."
echo "Install directory: $II_INSTALL_DIR"
echo "Hook type: $II_HOOK_TYPE"

# Your custom commands here
# For example, create symlinks, set permissions, etc.
```

**Note:** App configuration is currently only fully supported for tarball packages. DEB and RPM packages have scaffolds in place but are not fully implemented yet.

**Hook Execution:** Hooks are executed on both initial installation and subsequent updates. You can set up hooks before installing a package by:
1. Adding the repository first
2. Setting up the app configuration with hooks
3. Installing the package (hooks will run automatically)

## Main Config (`ii.conf`)

```toml
loading_animation = "moon"
dry_run = false
worker_user = "nobody"

[spinner]
theme = "ocean"                  # ocean | ember | mono
min_message_interval_ms = 500    # clamps to 50..10000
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

- User directories use `0o755` permissions
- System directories use `0o755` permissions
