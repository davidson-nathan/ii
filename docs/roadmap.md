# Roadmap

**Install It**: Development roadmap and future direction.

---

## Vision

Install It aims to become the definitive cross-distribution package management tool for Linux, providing seamless installation workflows regardless of package format or distribution boundaries. Our goal is to eliminate the friction of "package not available for my distro" while maintaining system integrity and user control.

---

## Current Status

### Completed Features

- Native package management (Arch, Debian, Fedora, openSUSE, Alpine)
- Cross-distribution installation (tarball, DEB, RPM)
- GitHub release installation
- AppImage lifecycle management
- Flatpak integration
- Transaction history with undo/redo
- Slot-based version management
- Application customization hooks
- Theme system and progress rendering

### Known Limitations

- Cross-repo installation backend implemented for Arch Linux only
- Debian, Ubuntu, and Fedora use conversion tools (alien/debtap) for cross-format packages
- Fuzzy package search not implemented
- No automated update scheduling

---

## Near-Term Goals

### Cross-Distribution Expansion

Enable native cross-repository installation without conversion tools for major distributions.

| Distribution | Current State | Target State | Priority |
|--------------|---------------|--------------|----------|
| Debian | Stub (conversion only) | Native backend | High |
| Ubuntu | Stub (conversion only) | Native backend | High |
| Fedora | Stub (conversion only) | Native backend | High |

**Implementation Details:**

**Debian/Ubuntu**: Implement APT repository integration with native `.deb` handling
- Direct `apt-get` integration for cross-repo packages
- Repository metadata caching
- Dependency resolution via apt internals

**Fedora**: Implement DNF repository integration with native `.rpm` handling
- Direct `dnf` integration for cross-repo packages
- Repository metadata handling
- Dependency resolution via dnf internals

### Enhanced Repository Management

- Repository priority configuration
- Mirror selection and failover
- Repository health checking
- Automatic GPG key rotation

### Improved Error Handling

- Detailed error messages with resolution suggestions
- Dependency conflict visualization
- Rollback verification

---

## Performance & User Experience

### Performance Optimizations

- Parallel package downloads (configurable concurrency)
- Incremental repository metadata updates
- Smart cache invalidation
- Background metadata prefetching

### User Experience

- Improved progress indicators with ETA
- Colorblind-accessible theme
- Compact output mode for scripts
- Shell completion generation (bash, zsh, fish)
- Man page generation

### Search Enhancements

- Search across all configured repositories
- Package description search
- Search history
- Fuzzy matching (optional)

### Configuration Improvements

- Configuration validation command
- Configuration migration between versions
- Per-repository configuration overrides

---

## Architecture Evolution

### Plugin System

- Plugin API for custom package sources
- Plugin discovery and loading
- Plugin sandboxing and security
- Community plugin repository

### Advanced Workflows

- Package bundles (group installations)
- Version pinning with constraints
- Dependency visualization (tree view)
- Conflict resolution strategies

### Security Enhancements

- Signed configuration files
- Package signature verification (all sources)
- Security audit logging
- Vulnerability scanning integration

### Developer Tools

- Package creation wizard
- Build template system
- CI/CD integration helpers
- Development environment management

---

## Future Considerations

Features under evaluation for future releases:

### Distribution Support

| Distribution | Status | Notes |
|--------------|--------|-------|
| openSUSE | Under consideration | Native cross-repo backend |
| Alpine | Under consideration | Enhanced APK integration |
| Gentoo | Not planned | Complex ebuild system |
| Void Linux | Not planned | XBPS limitations |
| BSD variants | Not planned | Architecture differences |

### Feature Candidates

- **GUI Interface**: Optional graphical interface for desktop users
- **Cloud Sync**: Synchronize package lists across machines
- **Container Integration**: Direct container/flatpak/sandbox management
- **Update Scheduling**: Systemd timer integration for automated updates
- **Rollback Snapshots**: Full system state snapshots before operations

### Community Input

Features will be prioritized based on:

- GitHub issue discussions and reactions
- Community feedback and contributions
- Maintenance burden vs. user benefit
- Alignment with project vision

---

## Contributing to the Roadmap

We welcome community input on roadmap priorities. To contribute:

1. **Feature Requests**: Open a GitHub issue with the `enhancement` label
2. **Roadmap Discussion**: Use GitHub Discussions for roadmap-level conversations
3. **Implementation**: Check the roadmap for features marked as help-wanted
4. **Feedback**: React to existing issues to signal priority

---

## Technical Debt

Ongoing maintenance items tracked separately from feature roadmap:

- Test coverage improvement (target: 85%)
- Documentation completeness audit
- Performance benchmarking suite
- Error message standardization
- Code quality metrics integration

---

## References

- [Features Documentation](features.md): Current implementation status
- [Command Reference](commands.md): CLI documentation
- [Configuration Guide](configuration.md): Configuration options
- [GitHub Issues](https://github.com/nathansandev/ii/issues): Issue tracker
