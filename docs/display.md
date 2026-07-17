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
ii htop --animation moon
# ii.conf: loading_animation = "moon"
```

### Demo mode

```bash
ii --demo
ii --demo --animation pacman
ii --demo --process install
ii --demo --process compute
ii --demo --name "Alice"
```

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
| `--animation <type>` | Loading animation |
| `-v`, `--verbose` | Verbose output |
| `--demo` | Animation demo |
| `--process <type>` | Demo process type: fetch, install, compute |
| `--name <name>` | Demo greeting name |

---

| Previous | Next |
| :--- | ---: |
| [Configuration](configuration.md) | [Permissions](permissions.md) |

Last reviewed: 2026-07-17
