# Command Reference

Complete command documentation for ii v2.0.

## Installation Commands

### install

Install packages from native or configured repositories.

```bash
ii install <package> [package...]
```

**Examples:**

```bash
ii install htop
ii install htop git curl
ii install --verbose htop
ii install ./package.deb
ii install https://example.com/downloads/package.deb
ii install deb:vscode
ii install tar:vscode
ii install rpm:vscode
```

### remove

Remove installed packages.

```bash
ii remove <package> [package...]
```

### update

Update all installed packages to their latest versions.

```bash
ii update
```

### refresh

Refresh package cache from configured repositories.

```bash
ii refresh
```

### ri

Refresh and install packages in one command.

```bash
ii ri <package> [package...]
```

---

## Repository Commands

### repo add

Add a new repository to the configuration.

```bash
ii repo add <type> <name> <url> [options]
```

**DEB Repository:**

```bash
ii repo add deb <name> <url> <dist> <component>
# Example: ii repo add deb vscode https://packages.microsoft.com/repos/vscode stable main
```

**RPM Repository:**

```bash
ii repo add rpm <name> <url>
# Example: ii repo add rpm fedora https://download.fedoraproject.org/pub/fedora/linux/releases
```

**Tarball Repository:**

```bash
ii repo add tarball <name> <url> [archive_type] [install_path]
# Example: ii repo add tarball my-apps https://example.com/tarballs
```

**Note:** Quote URLs containing special characters (`&`, `?`, spaces):

```bash
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64'
```

### repo list

List all configured repositories.

```bash
ii repo list
```

### repo remove

Remove a configured repository.

```bash
ii repo remove <name>
```

### repo search

Search for packages in configured repositories.

```bash
ii repo search <package>
```

---

## Cross-Distro Commands

### cross list

List all configured cross-distro packages with their status.

```bash
ii cross list
```

### cross refresh

Refresh metadata from DEB/RPM repos and check tarball latest versions.

```bash
ii cross refresh
```

Rate limiting is applied (1 request per 2 seconds per domain).

### cross update

Update cross-distro packages to their latest versions.

```bash
ii cross update [package]
# Update all: ii cross update
# Update specific: ii cross update vscode
```

---

## App Configuration Commands

### app-config list

List all packages with customizations.

```bash
ii app-config list
```

### app-config show

Show configuration for a specific package.

```bash
ii app-config show <package>
# Example: ii app-config show vscode
```

### app-config set

Set configuration for a package.

```bash
ii app-config set <package> [options]
```

**Options:**

| Option             | Description                   |
| ------------------ | ----------------------------- |
| `--custom-name`    | Custom display name           |
| `--custom-desktop` | Custom desktop file path      |
| `--post-hook`      | Post-installation hook script |

**Examples:**

```bash
# Set custom name
ii app-config set vscode --custom-name "Visual Studio Code"

# Set custom desktop file
ii app-config set vscode --custom-desktop /path/to/custom.desktop

# Set post hook
ii app-config set vscode --post-hook /path/to/post-install.sh

# Set multiple options
ii app-config set vscode --custom-name "VS Code" --post-hook /path/to/hook.sh
```

**Workflow Example:**

```bash
# 1. Add a tarball repository
ii repo add tarball vscode https://code.visualstudio.com/sha/download?build=stable&os=linux-x64

# 2. Set up app configuration with hooks BEFORE installing
ii app-config set vscode --custom-name "Visual Studio Code" --post-hook ~/.config/ii/hooks/vscode-post.sh

# 3. Install the package (hooks will run automatically)
ii cross install tar:vscode
```

### app-config edit

Edit configuration for a package using the default editor.

```bash
ii app-config edit <package>
# Example: ii app-config edit vscode
```

### app-config delete

Delete configuration for a package.

```bash
ii app-config delete <package>
# Example: ii app-config delete vscode
```

**Note:** App configuration is currently only supported for tarball packages. DEB and RPM packages have scaffolds in place but are not fully implemented yet.

**Hook Execution:** Hooks are executed on both initial installation and subsequent updates. You can set up hooks before installing a package by:
1. Adding the repository first
2. Setting up the app configuration with hooks
3. Installing the package (hooks will run automatically)

---

## History Commands

### history

Show operation history.

```bash
ii history [--limit <n>]
# Default limit: 20 entries
```

### undo

Reverse a previous operation.

```bash
ii undo <id>
```

---

## Build Commands

### build

Build a package from a PKGBUILD file.

```bash
ii build <path> [--install]
```

---

## Utility Commands

### search

Search for packages across all repositories.

```bash
ii search <package>
```

### version

Display version information.

```bash
ii version
```

---

## Global Options

| Option            | Description               |
| ----------------- | ------------------------- |
| `--verbose`, `-v` | Enable verbose output     |
| `--quiet`, `-q`   | Suppress non-error output |
| `--help`, `-h`    | Display help information  |

---

## Environment Variables

| Variable        | Description                                     |
| --------------- | ----------------------------------------------- |
| `RUST_LOG`      | Logging level (error, warn, info, debug, trace) |
| `II_CONFIG_DIR` | Custom configuration directory                  |

```bash
RUST_LOG=debug ii install htop
II_CONFIG_DIR=/custom/path ii install htop
```

---

## Exit Codes

| Code | Description         |
| ---- | ------------------- |
| 0    | Success             |
| 1    | General error       |
| 2    | Invalid usage       |
| 3    | Package not found   |
| 4    | Build failed        |
| 5    | Download failed     |
| 6    | Verification failed |
