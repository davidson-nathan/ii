# AppImage Support

`ii` supports AppImage install/remove flows with history tracking and slot-aware records.

## Install

```bash
ii install https://example.com/MyTool-x86_64.AppImage
ii install https://example.com/MyTool-x86_64.AppImage --slot nightly
```

During install, `ii` can:

- download the AppImage
- install it into managed paths
- create launcher/desktop entries when applicable
- record install metadata in SQLite history

## Remove

```bash
ii remove mytool
ii remove mytool@nightly
ii remove mytool --all-slots
```

AppImage removals clean managed launchers/desktop entries and update history records.

## Output and Summary

AppImage output is rendered through [`src/app/output/appimage.rs`](../src/app/output/appimage.rs):

- download progress
- stage progress lines
- final installation summary

## Notes

- Slot support depends on source behavior and validation.
- Prefer non-root installs unless system mode is required.
