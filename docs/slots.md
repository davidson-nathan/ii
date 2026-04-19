# Slot System

Slots let you keep multiple variants of the same package side-by-side.

## Install with Slot

```bash
ii install git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii install https://example.com/app.AppImage --slot stable
```

Without `--slot`, `ii` uses `default`.

## Run with Slot

```bash
ii run lazygit
ii run lazygit@v0.60
ii run lazygit --slot v0.60
```

`package@slot` and `--slot` are both supported.

## Remove with Slot

```bash
ii remove lazygit@v0.60
ii remove lazygit --all-slots
```

## Source Rules

- Slot-aware sources: git tarball/AppImage installs and AppImage installs
- Non-slot sources: native package manager installs and release `deb`/`rpm` assets

If a source does not support slots, `ii` returns a validation/operation error.

## Naming

- `default` keeps the normal launcher name
- named slots usually get a slot suffix (for example `firefox-nightly`)

Slot names are validated before install and must follow source validation rules.
