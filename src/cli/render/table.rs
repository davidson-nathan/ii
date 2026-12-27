//! Table Rendering
//!
//! Professional table rendering with fixed-width columns matching pacman style.
//! Supports colored cells, borders, and headers.

use crate::cli::theme::ThemeConfig;

/// Text alignment within a column
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Alignment {
    #[default]
    Left,
    Center,
    Right,
}

/// Color for table cells
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CellColor {
    #[default]
    Default,
    Cyan,
    Green,
    Yellow,
    Red,
    Blue,
    Magenta,
    White,
    Dim,
    Bold,
    Highlight,
}

/// A column definition
#[derive(Debug, Clone)]
pub struct Column {
    pub name: String,
    pub width: usize,
    pub alignment: Alignment,
    pub color: CellColor,
}

impl Column {
    pub fn new(name: impl Into<String>, width: usize) -> Self {
        Self {
            name: name.into(),
            width,
            alignment: Alignment::default(),
            color: CellColor::default(),
        }
    }

    pub fn align(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    pub fn color(mut self, color: CellColor) -> Self {
        self.color = color;
        self
    }
}

/// A single cell in a row
#[derive(Debug, Clone)]
pub struct Cell {
    pub content: String,
    pub color: Option<CellColor>,
}

impl Cell {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            color: None,
        }
    }

    pub fn with_color(mut self, color: CellColor) -> Self {
        self.color = Some(color);
        self
    }
}

impl From<String> for Cell {
    fn from(s: String) -> Self {
        Self::new(s)
    }
}

impl From<&str> for Cell {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

/// A row in the table
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub cells: Vec<Cell>,
}

impl Row {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cell(mut self, content: impl Into<String>) -> Self {
        self.cells.push(Cell::new(content));
        self
    }

    pub fn cell_with_color(mut self, content: impl Into<String>, color: CellColor) -> Self {
        self.cells.push(Cell::new(content).with_color(color));
        self
    }
}

/// A table for displaying data
#[derive(Debug, Clone)]
pub struct Table {
    columns: Vec<Column>,
    rows: Vec<Row>,
    show_header: bool,
    show_borders: bool,
    use_colors: bool,
    alternate_rows: bool,
}

impl Table {
    pub fn new() -> Self {
        Self {
            columns: Vec::new(),
            rows: Vec::new(),
            show_header: true,
            show_borders: false,
            use_colors: true,
            alternate_rows: false,
        }
    }

    pub fn add_column(mut self, name: impl Into<String>, width: usize) -> Self {
        self.columns.push(Column::new(name, width));
        self
    }

    pub fn column(mut self, column: Column) -> Self {
        self.columns.push(column);
        self
    }

    pub fn add_row(mut self, row: Row) -> Self {
        self.rows.push(row);
        self
    }

    pub fn row(mut self) -> Self {
        self.rows.push(Row::new());
        self
    }

    pub fn cell(mut self, content: impl Into<String>) -> Self {
        if let Some(row) = self.rows.last_mut() {
            row.cells.push(Cell::new(content));
        }
        self
    }

    pub fn cell_with_color(mut self, content: impl Into<String>, color: CellColor) -> Self {
        if let Some(row) = self.rows.last_mut() {
            row.cells.push(Cell::new(content).with_color(color));
        }
        self
    }

    pub fn show_header(mut self, show: bool) -> Self {
        self.show_header = show;
        self
    }

    pub fn show_borders(mut self, show: bool) -> Self {
        self.show_borders = show;
        self
    }

    pub fn use_colors(mut self, use_colors: bool) -> Self {
        self.use_colors = use_colors;
        self
    }

    pub fn alternate_rows(mut self, enabled: bool) -> Self {
        self.alternate_rows = enabled;
        self
    }

    /// Format a cell value with alignment and width
    fn format_cell(&self, content: &str, width: usize, alignment: Alignment) -> String {
        let content_len = unicode_width::UnicodeWidthStr::width(content);
        let padding = width.saturating_sub(content_len);

        match alignment {
            Alignment::Left => {
                format!("{}{}", content, " ".repeat(padding))
            }
            Alignment::Right => {
                format!("{}{}", " ".repeat(padding), content)
            }
            Alignment::Center => {
                let left_pad = padding / 2;
                let right_pad = padding - left_pad;
                format!(
                    "{}{}{}",
                    " ".repeat(left_pad),
                    content,
                    " ".repeat(right_pad)
                )
            }
        }
    }

    /// Apply color to text
    fn apply_color(&self, text: &str, color: CellColor) -> String {
        if !self.use_colors {
            return text.to_string();
        }

        match color {
            CellColor::Default => text.to_string(),
            CellColor::Cyan => format!("\x1b[36m{}\x1b[0m", text),
            CellColor::Green => format!("\x1b[32m{}\x1b[0m", text),
            CellColor::Yellow => format!("\x1b[33m{}\x1b[0m", text),
            CellColor::Red => format!("\x1b[31m{}\x1b[0m", text),
            CellColor::Blue => format!("\x1b[34m{}\x1b[0m", text),
            CellColor::Magenta => format!("\x1b[35m{}\x1b[0m", text),
            CellColor::White => format!("\x1b[37m{}\x1b[0m", text),
            CellColor::Dim => format!("\x1b[2m{}\x1b[0m", text),
            CellColor::Bold => format!("\x1b[1m{}\x1b[0m", text),
            CellColor::Highlight => format!("\x1b[1;37m{}\x1b[0m", text),
        }
    }

    fn apply_theme_cell_color(
        &self,
        theme: &ThemeConfig,
        text: &str,
        cell_color: CellColor,
        row_index: usize,
    ) -> String {
        match cell_color {
            CellColor::Default => {
                if self.alternate_rows && row_index % 2 == 1 {
                    theme.style_text(text, theme.dimmed, false, false, self.use_colors)
                } else {
                    text.to_string()
                }
            }
            CellColor::Cyan => theme.style_text(text, theme.primary, false, false, self.use_colors),
            CellColor::Green => theme.style_text(text, "green", false, false, self.use_colors),
            CellColor::Yellow => theme.style_text(text, "yellow", false, false, self.use_colors),
            CellColor::Red => theme.style_text(text, "red", false, false, self.use_colors),
            CellColor::Blue => theme.style_text(text, "blue", false, false, self.use_colors),
            CellColor::Magenta => theme.style_text(text, "magenta", false, false, self.use_colors),
            CellColor::White => theme.style_text(text, "white", false, false, self.use_colors),
            CellColor::Dim => theme.style_text(text, theme.dimmed, false, false, self.use_colors),
            CellColor::Bold => {
                theme.style_text(text, theme.highlight, true, false, self.use_colors)
            }
            CellColor::Highlight => {
                theme.style_text(text, theme.highlight, true, false, self.use_colors)
            }
        }
    }

    fn render_internal(&self, theme: Option<&ThemeConfig>) -> String {
        let mut output = String::new();

        // Render header
        if self.show_header && !self.columns.is_empty() {
            if self.show_borders {
                output.push_str(&self.render_border());
                output.push('\n');
            }

            let mut header_parts = Vec::new();
            for col in &self.columns {
                let formatted = self.format_cell(&col.name, col.width, col.alignment);
                if let Some(theme) = theme {
                    header_parts.push(theme.style_text(
                        &formatted,
                        theme.table_header,
                        true,
                        false,
                        self.use_colors,
                    ));
                } else {
                    header_parts.push(self.apply_color(&formatted, CellColor::Bold));
                }
            }

            if self.show_borders {
                output.push_str("| ");
                output.push_str(&header_parts.join(" | "));
                output.push_str(" |");
            } else {
                output.push_str(&header_parts.join("  "));
            }
            output.push('\n');

            if self.show_borders {
                output.push_str(&self.render_border());
                output.push('\n');
            }
        }

        // Render rows
        for (row_index, row) in self.rows.iter().enumerate() {
            let mut row_parts = Vec::new();
            for (i, cell) in row.cells.iter().enumerate() {
                let col = self.columns.get(i);
                let width = col.map(|c| c.width).unwrap_or(10);
                let alignment = col.map(|c| c.alignment).unwrap_or_default();

                let formatted = self.format_cell(&cell.content, width, alignment);
                let cell_color = if let Some(color) = cell.color {
                    color
                } else if let Some(col) = col {
                    col.color
                } else {
                    CellColor::Default
                };
                let colored = if let Some(theme) = theme {
                    self.apply_theme_cell_color(theme, &formatted, cell_color, row_index)
                } else {
                    self.apply_color(&formatted, cell_color)
                };
                row_parts.push(colored);
            }

            if self.show_borders {
                output.push_str("| ");
                output.push_str(&row_parts.join(" | "));
                output.push_str(" |");
            } else {
                output.push_str(&row_parts.join("  "));
            }
            output.push('\n');
        }

        if self.show_borders && !self.rows.is_empty() {
            output.push_str(&self.render_border());
            output.push('\n');
        }

        output
    }

    /// Render the table as a string using built-in cell colors only.
    pub fn render(&self) -> String {
        self.render_internal(None)
    }

    /// Render the table as a string using a theme for headers and highlights.
    pub fn render_with_theme(&self, theme: &ThemeConfig) -> String {
        self.render_internal(Some(theme))
    }

    /// Render with a theme and explicit ANSI setting supplied by Output.
    pub fn render_with_theme_and_colors(&self, theme: &ThemeConfig, use_colors: bool) -> String {
        let mut table = self.clone();
        table.use_colors = use_colors;
        table.render_internal(Some(theme))
    }

    /// Fit columns to their contents. Stack fields on narrow terminals so
    /// package names, versions and recovery instructions remain copyable.
    pub(crate) fn polished(
        &self,
        theme: &ThemeConfig,
        colors: bool,
        width: Option<usize>,
    ) -> String {
        use unicode_width::UnicodeWidthStr;
        let mut table = self.clone();
        table.use_colors = colors;
        table.show_borders = false;
        table.alternate_rows = false;
        for (i, col) in table.columns.iter_mut().enumerate() {
            col.width = table
                .rows
                .iter()
                .filter_map(|row| row.cells.get(i))
                .map(|cell| cell.content.width())
                .fold(col.name.width(), usize::max);
        }
        let required = table.columns.iter().map(|col| col.width).sum::<usize>()
            + table.columns.len().saturating_sub(1) * 2;
        if width.is_some_and(|available| required > available) {
            let mut result = String::new();
            for row in &table.rows {
                for (col, cell) in table.columns.iter().zip(&row.cells) {
                    if cell.content.is_empty() {
                        continue;
                    }
                    let label = theme.style_text(&col.name, theme.dimmed, false, false, colors);
                    let value = table.apply_theme_cell_color(
                        theme,
                        &cell.content,
                        cell.color.unwrap_or(col.color),
                        0,
                    );
                    result.push_str(&format!("{label}  {value}\n"));
                }
                result.push('\n');
            }
            return result;
        }
        let mut palette = *theme;
        palette.table_header = theme.dimmed;
        table.render_internal(Some(&palette))
    }

    fn render_border(&self) -> String {
        let mut border = String::new();
        border.push('+');
        for col in &self.columns {
            border.push('-');
            border.push_str(&"-".repeat(col.width));
            border.push('-');
            border.push('+');
        }
        border
    }
}

impl Default for Table {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::theme::ThemeConfig;

    #[test]
    fn polished_fits_unicode_and_preserves_values_when_stacked() {
        let table = Table::new()
            .add_column("Name", 24)
            .add_column("Slot", 18)
            .add_row(Row::new().cell("工具").cell("nightly"))
            .add_row(Row::new().cell("bat").cell("default"));
        let theme = ThemeConfig::default_theme();
        assert_eq!(
            table.polished(&theme, false, Some(13)),
            "Name  Slot   \n工具  nightly\nbat   default\n"
        );
        let narrow = table.polished(&theme, false, Some(12));
        assert!(narrow.contains("Name  工具\nSlot  nightly"));
        assert!(!narrow.contains('\x1b'));
        assert!(table.polished(&theme, true, None).contains("\x1b["));
    }

    #[test]
    fn test_table_basic() {
        let table = Table::new()
            .add_column("Package", 20)
            .add_column("Version", 15)
            .add_row(Row::new().cell("vim").cell("9.0.0"))
            .add_row(Row::new().cell("curl").cell("8.0.0"));

        let output = table.render();
        assert!(output.contains("Package"));
        assert!(output.contains("Version"));
        assert!(output.contains("vim"));
        assert!(output.contains("curl"));
    }

    #[test]
    fn test_table_alignment() {
        let table = Table::new()
            .column(Column::new("Name", 10).align(Alignment::Left))
            .column(Column::new("Size", 10).align(Alignment::Right))
            .add_row(Row::new().cell("vim").cell("15M"));

        let output = table.render();
        assert!(output.contains("vim"));
        assert!(output.contains("15M"));
    }

    #[test]
    fn test_table_colors() {
        let table = Table::new()
            .use_colors(true)
            .add_column("Package", 15)
            .add_row(Row::new().cell_with_color("vim", CellColor::Cyan));

        let output = table.render();
        assert!(output.contains("vim"));
    }

    #[test]
    fn test_table_render_with_theme() {
        let table = Table::new()
            .use_colors(true)
            .add_column("Package", 15)
            .add_row(Row::new().cell("vim"));

        let output = table.render_with_theme(&ThemeConfig::dark_theme());
        assert!(output.contains("vim"));
        assert!(output.contains("\x1b["));
    }

    #[test]
    fn test_table_no_colors() {
        let table = Table::new()
            .use_colors(false)
            .add_column("Package", 15)
            .add_row(Row::new().cell_with_color("vim", CellColor::Cyan));

        let output = table.render();
        assert!(!output.contains("\x1b["));
    }

    #[test]
    fn test_table_borders() {
        let table = Table::new()
            .show_borders(true)
            .add_column("Package", 10)
            .add_column("Version", 10)
            .add_row(Row::new().cell("vim").cell("9.0.0"));

        let output = table.render();
        assert!(output.contains('+'));
        assert!(output.contains('|'));
    }

    #[test]
    fn test_table_fluent_api() {
        let table = Table::new()
            .add_column("Name", 20)
            .add_column("Version", 15)
            .row()
            .cell("htop")
            .cell("3.2.0")
            .row()
            .cell("vim")
            .cell("9.0.0");

        let output = table.render();
        assert!(output.contains("htop"));
        assert!(output.contains("vim"));
        assert!(output.contains("3.2.0"));
        assert!(output.contains("9.0.0"));
    }

    #[test]
    fn test_table_alternating_rows() {
        let table = Table::new()
            .use_colors(true)
            .alternate_rows(true)
            .add_column("Name", 10)
            .add_row(Row::new().cell("row1"))
            .add_row(Row::new().cell("row2"));

        let output = table.render_with_theme(&ThemeConfig::default_theme());
        assert!(output.contains("row1"));
        assert!(output.contains("row2"));
        assert!(output.contains("\x1b["));
    }

    #[test]
    fn test_table_highlighted_cell_uses_theme() {
        let table = Table::new()
            .use_colors(true)
            .add_column("Package", 15)
            .add_row(Row::new().cell_with_color("vim", CellColor::Highlight));

        let output = table.render_with_theme(&ThemeConfig::default_theme());
        assert!(output.contains("vim"));
        assert!(output.contains("\x1b["));
    }
}
