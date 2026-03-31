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

- `default`
- `dark`
- `light`
- `monochrome`

Theme resolution order:

1. Built-in default
2. `II_THEME` environment variable
3. Config file (`theme.name`)
4. CLI `--theme` (highest)

Color usage is auto-detected using `NO_COLOR`, `TERM`, and `COLORTERM`.

## CLI Flags Affecting Output

- `--verbose`: enables verbose output
- `--theme <name>`: applies one of the built-in themes
- `-y` / `--yes`: auto-accept prompts
- `--no-confirm`: bypasses confirmation prompts

## Notes

- User-facing command output should use `Output` and app-level output formatters in `src/app/output/`.
- Logging remains in `tracing` for diagnostics and file logging.
