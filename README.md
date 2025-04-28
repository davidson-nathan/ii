# 📦 ii - I Install 🚀

**Universal Linux Package Manager**

**ii** is a simple yet powerful command-line tool designed to unify package management across various Linux distributions. Whether you're on Debian, Fedora, Arch, openSUSE, or Alpine, `ii` acts as a universal wrapper around `apt`, `dnf`, `pacman`, `zypper`, `apk`, and more, with added features like installation/uninstallation, history tracking, and rollback functionality. Say goodbye to memorizing distro-specific commands! 🎉

---

## Features ✨

- **Cross-Distro Support**: Install and remove packages on *any* Linux distro with a single command.
- **History Tracking**: Keep a log of all your installs and uninstalls.
- **Rollback Operations**: Undo any install or uninstall from your history.
- **Lightweight & Fast**: A minimal and efficient Bash script with no unnecessary dependencies.
- **Extensible**: Easily add support for more package managers and features.

---

## Installation ⚙️

1. Clone the repository:

   ```bash
   git clone https://github.com/cryptrunner49/ii.git
   ```

2. Navigate to the directory:

   ```bash
   cd ii
   ```

3. Make the script executable:

   ```bash
   chmod +x ii
   ```

4. (Optional) Move the script to a directory in your `PATH` for global access:

   ```bash
   sudo mv ii /usr/local/bin/
   ```

> **Note**: Requires `bash` and a supported package manager (`apt`, `dnf`, `pacman`, etc.).

---

## Usage 🛠️

Here are some example commands to get you started:

| Command            | Description                          |
|--------------------|--------------------------------------|
| `ii vim`           | Installs `vim` using the detected package manager. |
| `ii install vim`   | Installs `vim` explicitly using the detected package manager. |
| `ii remove vim`    | Removes `vim` from your system.     |
| `ii history`       | Displays a history of install/uninstall actions. |
| `ii undo 10`       | Rolls back the action with ID 10 from the history. |

### Common Commands

- `ii install <package>`: Installs one or more packages.
- `ii remove <package>`: Removes one or more packages.
- `ii update` or `ii u`: Updates all installed packages.
- `ii refresh`: Refreshes the package manager cache.
- `ii ri <package>`: Refreshes the cache and installs the specified package(s).
- `ii history`: Displays the history of actions (install/remove).
- `ii undo <ID>`: Undo an operation with the specified ID from the history.
- `ii version`: Displays the script version and detected Linux distro.

---

## Supported Distributions 📦

- **Debian/Ubuntu**: Uses `apt`.
- **Fedora/Red Hat/CentOS**: Uses `dnf`.
- **Arch Linux**: Uses `pacman`.
- **openSUSE**: Uses `zypper`.
- **Alpine**: Uses `apk`.

---

## Roadmap 🗺️

Here’s what’s in store for `ii - I Install`:

- [ ] **Add support for more package managers**:
  - **Flatpak**: Manage Flatpak packages.
  - **Snap**: Manage Snap packages.
  - **AppImage**: Manage AppImage packages.

- [ ] **Add advanced flags support** for package managers like `pacman`, `dnf`, `apt`, etc.
- [ ] **Text-based user interface (TUI)**: A simple interface for easier navigation.
- [ ] **Enhance history and rollback**:
  - Use system logs like `dnf history` or `apt logs` to improve the accuracy of undo operations.
  - Add more robust error handling for package installations and removals.
- [ ] **Support for more Linux distributions**: Extend support to distros not currently covered.
- [ ] **GitHub project integration**: Manage and install GitHub projects (e.g., CMake, Autotools, Rust, Go, etc.).

---

## How It Works 🔍

`ii - I Install` detects your Linux distribution and automatically selects the appropriate package manager. It logs every action (install, remove) to a history file (e.g., `~/.ii_history.db`) and allows you to undo operations by referencing their unique IDs.

### Example

```bash
ii install vim         # Installs vim
ii history             # Shows: "1: install vim [2025-03-09 10:00]"
ii undo 1              # Uninstalls vim
```

---

## Contributing 🤝

We’d love your help! To contribute:

1. Fork the repo.
2. Create a feature branch (`git checkout -b feature/amazing-idea`).
3. Commit your changes (`git commit -m "Add amazing idea"`).
4. Push to the branch (`git push origin feature/amazing-idea`).
5. Open a pull request!

Check the [Roadmap](#roadmap-🗺️) for ideas or suggest your own! 🌟

---

## License 📜

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

---

## Contact 📬

Got questions? Open an issue or reach out on [Twitter](https://twitter.com/cryptrunner49)!
