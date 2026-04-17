# Unified Output System

`ii` uses a shared output layer for command rendering, prompts, progress lines, and status labels.

## Core API

The output API is implemented in [`src/cli/output.rs`](../src/cli/output.rs).

- `Output::print`, `Output::blank`: plain output
- `Output::info`, `Output::warning`, `Output::success`, `Output::error`: status labels
- `Output::section_header`, `Output::separator_with`: command sections
- `Output::table`, `Output::transaction`, `Output::progress_line`: structured output helpers

The global output instance can be configured with:
- `configure(verbosity, use_colors, style)`
- `configure_with_theme(verbosity, use_colors, style, theme)`
- `set_theme(theme)`

## Themes

Supported theme names:

- `default` - Auto-detected theme based on terminal capabilities
- `dark` - Dark theme optimized for dark backgrounds
- `light` - Light theme optimized for light backgrounds
- `monochrome` - No colors, only text formatting

Theme resolution order (highest to lowest):

1. CLI `--theme` flag
2. Config file (`theme.name` in `ii.conf`)
3. `II_THEME` environment variable
4. Built-in default

Color usage is auto-detected using `NO_COLOR`, `TERM`, and `COLORTERM` environment variables.

## Loading Animations

`ii` supports various loading animations for long-running operations. You can set the animation type using:

- CLI flag: `--animation <TYPE>`
- Config file: `loading_animation = "TYPE"` in `ii.conf`
- Demo mode: `ii --demo --process <TYPE>`

### Available Animation Types

| Animation | Description |
| --- | --- |
| `dots` | Simple dots animation (...) |
| `moon` | Moon phase animation (🌑 🌒 🌓 🌔 🌕 🌖 🌗 🌘) |
| `bar` | Progress bar animation [=====>] |
| `rainbow` | Rainbow-colored dots |
| `bouncing` | Bouncing ball animation |
| `typing` | Typing indicator animation (...) |
| `pacman` | Pac-Man animation |
| `snake` | Snake animation |
| `moving_dots` | Moving dots animation (default) |
| `random` | Random animation each time |

### Animation Demo

To see the animations in action:

```bash
# Show default animation
ii --demo

# Show specific animation
ii --demo --animation moon

# Simulate different process types
ii --demo --process fetch    # Download animation
ii --demo --process install  # Installation animation
ii --demo --process compute  # Computation animation
```

## Spinner Themes

Spinner themes control the appearance of progress spinners. Available spinner themes:

- `ocean` - Ocean-themed spinner (default)
- `ember` - Ember/fire-themed spinner
- `mono` - Monochrome spinner

Configuration:

```toml
[spinner]
theme = "ocean"                  # ocean | ember | mono
min_message_interval_ms = 500    # clamps to 50..10000
```

### Spinner Configuration Options

| Option | Description | Default | Range |
| --- | --- | --- | --- |
| `theme` | Spinner theme | `ocean` | ocean, ember, mono |
| `min_message_interval_ms` | Minimum interval between message updates | `500` | 50-10000 ms |

## CLI Flags Affecting Output

### Output Control

- `--verbose`, `-v`: enables verbose output
- `--theme <name>`: applies one of the built-in themes (default, dark, light, monochrome)
- `--animation <type>`: sets the loading animation type

### Animation and Demo

- `--demo`: run loading animation demo
- `--process <type>`: choose process type for demo (fetch, install, compute)
- `--name <name>`: set a custom name for demo greeting

### Prompt Control

- `-y`, `--yes`: auto-accept prompts
- `--no-confirm`: bypasses confirmation prompts

## Color Detection

Color output is automatically controlled by the following environment variables:

| Variable | Effect |
| --- | --- |
| `NO_COLOR` | If set (to any value), disable all colors |
| `TERM` | Terminal type for color detection (e.g., `xterm-256color`) |
| `COLORTERM` | Enable true color support (e.g., `truecolor`, `24bit`) |

## Examples

### Setting Theme

```bash
# Using CLI flag
ii install vim --theme dark

# Using environment variable
II_THEME=dark ii install vim

# Using config file
# Add to ii.conf:
# [theme]
# name = "dark"
```

### Setting Animation

```bash
# Using CLI flag
ii install vim --animation moon

# Using config file
# Add to ii.conf:
# loading_animation = "moon"
```

### Disabling Colors

```bash
# Using environment variable
NO_COLOR=1 ii install vim

# Using monochrome theme
ii install vim --theme monochrome
```

### Verbose Output

```bash
ii install vim --verbose
# or
ii install vim -v
```

## Notes

- User-facing command output should use `Output` and app-level output formatters in `src/app/output/`.
- Logging remains in `tracing` for diagnostics and file logging.
- Spinner and loading animations are designed to be non-intrusive and informative.
