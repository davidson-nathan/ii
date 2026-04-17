# AppImage Support

`ii` supports AppImage install and remove flows with history tracking, slot-aware records, and automatic desktop integration.

## Install

```bash
ii install https://example.com/MyTool-x86_64.AppImage
ii install https://example.com/MyTool-x86_64.AppImage --slot nightly
```

During install, `ii`:

- Downloads the AppImage to managed storage
- Creates a launcher symlink in `PATH`
- Generates a `.desktop` entry for desktop integration
- Records install metadata in SQLite history

## Remove

```bash
ii remove mytool
ii remove mytool@nightly
ii remove mytool --all-slots
```

Removal cleans up the launcher, desktop entry, and managed storage, and updates history records.

## Output and Summary

AppImage output is rendered through [`src/app/output/appimage.rs`](../src/app/output/appimage.rs):

- Download progress
- Stage progress lines
- Final installation summary

## Notes

- Slot support depends on source behavior and validation
- Prefer user-local installs unless system-wide mode is required
- Git release AppImage assets also support slots via `git:` URLs (see [Git Releases](./git-releases.md))
