# Display & Themes

Control ii's visual output — themes, loading animations, spinners, and color detection.

## Themes

| Theme | Config Value | Description |
| --- | --- | --- |
| Default | `default` | Auto-detected from terminal capabilities |
| Dark | `dark` | Optimized for dark terminal backgrounds |
| Light | `light` | Optimized for light terminal backgrounds |
| Monochrome | `monochrome` or `mono` | No colors, text formatting only |

**Resolution order** (highest wins):

1. CLI flag: `ii --theme dark`
2. Config file: `[theme] name = "dark"` in `ii.conf`
3. Environment: `II_THEME=dark`
4. Built-in default: `default`

```bash
# CLI flag
ii htop --theme dark

# Environment variable
II_THEME=dark ii htop

# Config file — add to ii.conf:
# [theme]
# name = "dark"
```

## Loading Animations

Control the loading animation shown during long operations.

| Animation | Config Value |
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

**Configuration:**

```bash
# CLI flag
ii htop --animation moon

# Config file — add to ii.conf:
# loading_animation = "moon"
```

### Demo Mode

Preview animations before committing to one:

```bash
ii --demo                          # default animation
ii --demo --animation pacman       # specific animation
ii --demo --process install        # simulate install process
ii --demo --process compute        # simulate computation
ii --demo --name "Alice"           # custom greeting name
```

## Spinner Themes

Spinners appear during downloads, extractions, and other operations.

| Theme | Config Value | Description |
| --- | --- | --- |
| Ocean | `ocean` | Blue tones (default) |
| Ember | `ember` | Warm/fire tones |
| Mono | `mono` | No colors |

```toml
# ii.conf
[spinner]
theme = "ocean"                  # ocean | ember | mono
min_message_interval_ms = 500    # 50–10000ms, controls update frequency
```

## Color Detection

Color output is auto-detected from environment variables:

| Variable | Effect |
| --- | --- |
| `NO_COLOR` | Set to any value → disable all colors |
| `TERM` | Terminal type for color detection (e.g., `xterm-256color`) |
| `COLORTERM` | Set to `truecolor` or `24bit` → enable true color |

```bash
# Disable colors
NO_COLOR=1 ii htop

# Use monochrome theme (same effect, explicit)
ii htop --theme monochrome
```

## CLI Flags

| Flag | Effect |
| --- | --- |
| `--theme <name>` | Apply theme for this run |
| `--animation <type>` | Set loading animation |
| `--verbose`, `-v` | Enable verbose output |
| `--demo` | Run animation demo |
| `--process <type>` | Demo process type (fetch, install, compute) |
| `--name <name>` | Custom demo greeting |

---

<div align="center">

**[← Configuration](configuration.md)** · **[Cross-Distro Installation →](guides/cross-install.md)**

</div>
