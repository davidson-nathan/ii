# Display and Themes

Themes, loading animations, spinners, and color detection.

## Themes

| Theme | Config value | Description |
| --- | --- | --- |
| Default | `default` | Auto-detected from terminal capabilities |
| Dark | `dark` | Dark terminal backgrounds |
| Light | `light` | Light terminal backgrounds |
| Monochrome | `monochrome` or `mono` | No colors; text formatting only |

**Resolution order** (highest wins):

1. CLI: `ii --theme dark`
2. Config: `[theme] name = "dark"` in `ii.conf`
3. Environment: `II_THEME=dark`
4. Built-in default: `default`

```bash
ii htop --theme dark
II_THEME=dark ii htop
```

## Output styles

`polished` is the default styled presentation. `compact` uses concise headings
and lowercase error labels. Both styles can use terminal colors. `Plain` is an
internal no-ANSI style used when color output is disabled; it is not a user
configuration value.

```toml
# ~/.config/ii/ii.conf
[output]
style = "compact"
```

Use `--output-style` to override the saved style for one invocation. This
command prints the demo greeting to stdout:

```bash
ii --output-style compact demo --name "Ada"
```

The accepted CLI values are `polished` and `compact`. The configuration value
`default` is accepted as a compatibility alias for `polished`.

## Loading animations

| Animation | Config value |
| --- | --- |
| Braille spinner (default) | `moving_dots` |
| Simple dots | `dots` |
| Moon phases | `moon` |
| ASCII progress bar | `bar` |
| Color-cycling bar | `rainbow` |
| Bouncing dots | `bouncing` |
| Typing indicator | `typing` |
| Pac-Man | `pacman` |
| Snake | `snake` |
| Random each run | `random` |

```bash
ii demo --animation moon
# ii.conf: loading_animation = "moon"
```

### Demo mode

```bash
ii demo
ii demo --animation pacman
ii demo --process install
ii demo --process compute
ii demo --name "Alice"
```

## Non-native install and remove flow

ii-managed sources (git, url, AppImage, tar, Flatpak, cross DEB/RPM/ZST) share one
visual language:

1. **Plan block**: package, version/source, slot, target path, asset, mode (user/system)
2. **Phases**: `:: Resolving...`, `:: Downloading...`, `:: Extracting...`, `:: Linking...`, `:: Recording...` (subset per source)
3. **Result**: stable lines such as `Installed foo v1.2.3 (git)` or `Removed bar (appimage)`
4. **Multi-package tally**: `Installed 2/2` or `Removed 2, failed 1`

Remove confirmation lists install path, launcher, and desktop entries when known
(path lists are capped; remainder shown as a count). Quiet mode suppresses operation
and phase lines but keeps the final success/error line. Spinners already skip
animation when stdout is not a TTY.

Native package manager install/remove still uses the distro PM's own output.

## Spinner themes

Used during downloads, extractions, and similar work.

| Theme | Config value | Description |
| --- | --- | --- |
| Ocean | `ocean` | Blue tones (default) |
| Ember | `ember` | Warm tones |
| Mono | `mono` | No colors |

```toml
# ii.conf
[spinner]
theme = "ocean"                  # ocean | ember | mono
min_message_interval_ms = 500    # 50-10000
```

## Color detection

| Variable | Effect |
| --- | --- |
| `NO_COLOR` | Any value disables colors |
| `TERM` | Terminal type for detection (for example `xterm-256color`) |
| `COLORTERM` | `truecolor` or `24bit` enables true color |

```bash
NO_COLOR=1 ii htop
ii htop --theme monochrome
```

## CLI flags

| Flag | Effect |
| --- | --- |
| `--theme <name>` | Theme for this run |
| `--output-style <style>` | Output style for this run: polished or compact |
| `--no-color` | Disable ANSI colors for this run |
| `--no-progress` | Disable progress indicators |
| `-v`, `--verbose` | Verbose output |
| `-q`, `--quiet` | Suppress normal stdout |
| `ii demo` | Animation demo command |
| `demo --animation <type>` | Loading animation (demo only) |
| `demo --process <type>` | Demo process type: fetch, install, compute |
| `demo --name <name>` | Demo greeting name |

---

| Previous | Next |
| :--- | ---: |
| [Configuration](configuration.md) | [Permissions](permissions.md) |

## Quiet and non-interactive output

`ii --quiet` (or `ii -q`) suppresses normal stdout output while preserving errors on stderr. Quiet takes priority over `--verbose`. Centralized Output messages, spinners, loading-animation demos, and download progress honor this setting or non-interactive stdout. Legacy direct output outside these terminal UI owners is intentionally outside this scope.

When stdout is not a terminal, spinners and download bars are hidden and loading demos print one static completed line without animation delay.

## Error output

Errors are written to stderr. In color-capable terminals, the ii `Error:` label
is red. Error reports retain the backend diagnostic or internal cause, followed
by a command-specific `Fix:` instruction such as `sudo ii refresh` when root
privileges are required.

## History tables

`ii history` uses the shared table renderer and the active theme for headers
and status cells: green `● ok`, red `● failed`, and yellow `◌ undone`.
`ii history --plain` disables ANSI styling and always uses the stable wide
columns. `ii history --json` is machine output and contains only a JSON array
on stdout. Package text is truncated by Unicode codepoint, not terminal display
width. CJK double-width alignment is therefore a known limitation.

Last reviewed: 2026-07-29
