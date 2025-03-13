# 📦 ii - I Install 🚀

**Universal Linux Package Manager**  
**ii** is a simple yet powerful command-line tool designed to unify package management across various Linux distributions. Whether you're on Debian, Fedora, Arch, openSUSE, or Alpine, `ii` acts as a universal wrapper around `apt`, `dnf`, `pacman`, `zypper`, and more, with added features like install/uninstall, history and rollback functionality. Say goodbye to memorizing distro-specific commands! 🎉

---

## Features ✨

- **Cross-Distro Support**: Install and remove packages on *any* Linux distro with a single command.
- **History Tracking**: Keep a log of all your installs and uninstalls.
- **Rollback Operations**: Undo any install or uninstall from your history.
- **Lightweight & Fast**: A minimal and efficient Go-based tool with no unnecessary dependencies.
- **Extensible**: Easily add support for more package managers.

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

3. Install the script:

   ```bash
   sudo make install
   ```

> **Note**: Requires `bash` and a supported package manager (`apt`, `dnf`, `pacman`, etc.).

---

## Usage 🛠️

Here are some example commands to get you started:

| Command            | Description                          |
|--------------------|--------------------------------------|
| `ii vim`          | Installs `vim` using the detected package manager. |
| `ii install`      | Same as above, explicitly installs a package. |
| `ii remove vim`   | Removes `vim` from your system.     |
| `ii history`      | Displays a history of install/uninstall actions. |
| `ii undo 10`      | Rolls back the action with ID 10 from the history. |

---

## Supported Distributions 📦

- **Debian/Ubuntu**: Uses `apt`.
- **Fedora**: Uses `dnf`.
- **Arch Linux**: Uses `pacman` (with optional `yay` or `paru` support).
- **openSUSE**: Uses `zypper` (coming soon).
- **Alpine**: Uses `apk` (coming soon).

---

## Roadmap 🗺️

Here’s what’s in store for `ii - I Install`:

- [ ] Change to Bash or C++ or Rust (Migrate the project to one of the three)
- [ ] **Basic Support**: Add support for Debian (`apt`), Fedora (`dnf`), and Arch (`pacman`).
  - [ ] Install packages.
  - [ ] Remove packages.
- [ ] **AUR (Arch User Repository)**:
  - [ ] Add support for `yay`.
  - [ ] Add support for `paru`.
- [ ] **History Feature**:
  - [ ] Fedora: Leverage `dnf history`.
  - [ ] Debian: Use `apt` logs.
  - [ ] Arch: Parse `/var/log/pacman.log` as an alternative.
- [ ] **Undo Feature**: Rollback installs/uninstalls from history.
- [ ] **Flag Support**:
  - [ ] Add `pacman` flags (e.g., `-Syu` for sync and update).
  - [ ] Add `dnf` flags (e.g., `--refresh`).
- [ ] **TUI Mode**: Add a text-based user interface.
- [ ] **Desktop Environment Installer**: TUI to install window managers or desktop environments.
- [ ] **Additional Distros**:
  - [ ] openSUSE (`zypper`).
  - [ ] Alpine (`apk`).
- [ ] **Add multiple progress animations**: Enhance the CLI with dynamic progress indicators.
- [ ] **Add history to an embedded database and use to undo operations**: Store history in a lightweight database for robust tracking and rollback.
- [ ] **Add Flatpak support**: Install and setup Flatpak, and manage packages (install, update, remove).
- [ ] **Add Snap support**: Install and setup Snap, and manage packages (install, update, remove).
- [ ] **Add AppImage support**: Install and setup AppImages, and manage packages (install, update, remove).
- [ ] **Add CMake GitHub project support**: Install and setup CMake projects from GitHub, and manage packages (install, update, remove).
- [ ] **Add Autotools GitHub project support**: Install and setup Autotools projects from GitHub, and manage packages (install, update, remove).
- [ ] **Add Meson GitHub project support**: Install and setup Meson projects from GitHub, and manage packages (install, update, remove).
- [ ] **Add Go GitHub project support**: Install and setup Go projects from GitHub, and manage packages (install, update, remove).
- [ ] **Add Rust GitHub project support**: Install and setup Rust projects from GitHub, and manage packages (install, update, remove).

---

## How It Works 🔍

`ii - I Install` detects your Linux distribution and selects the appropriate package manager behind the scenes. It logs every action to a history file (e.g., `~/.ii_history`) and allows you to undo operations by referencing their unique IDs.

For example:

```bash
ii vim          # Installs vim
ii history      # Shows: "1: install vim [2025-03-09 10:00]"
ii undo 1       # Uninstalls vim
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

Got questions? Open an issue or reach out on [X](https://x.com/cryptrunner49)!
