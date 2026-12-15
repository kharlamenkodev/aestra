use aestra_server::Failure;

/// Text output boundary of one executed command.
pub trait Report {
    /// Publish one block of command output, preserving write failures.
    fn report(&self, text: &str) -> Result<(), Failure>;

    /// Whether this boundary supports an interactive display on standard error.
    /// Captured, redirected, and silent reports retain plain text output.
    fn interactive(&self) -> bool {
        false
    }
}

/// The process standard output stream, owned by the executable boundary.
pub struct StandardOutput {
    stream: std::io::Stdout,
}

impl StandardOutput {
    /// Bind the standard output stream without writing to it.
    pub fn new(stream: std::io::Stdout) -> Self {
        Self { stream }
    }
}

impl Report for StandardOutput {
    fn report(&self, text: &str) -> Result<(), Failure> {
        use std::io::Write;
        writeln!(self.stream.lock(), "{text}")?;
        Ok(())
    }
}

/// The process standard error stream, owned by the executable boundary and
/// used for progress and diagnostics that must not pollute standard output.
pub struct StandardError {
    stream: std::io::Stderr,
}

impl StandardError {
    /// Bind the standard error stream without writing to it.
    pub fn new(stream: std::io::Stderr) -> Self {
        Self { stream }
    }
}

impl Report for StandardError {
    fn report(&self, text: &str) -> Result<(), Failure> {
        use std::io::Write;
        writeln!(self.stream.lock(), "{text}")?;
        Ok(())
    }

    fn interactive(&self) -> bool {
        use std::io::IsTerminal;
        self.stream.is_terminal()
    }
}

/// The discard boundary for output a command elects to suppress, such as
/// progress a `wait` without `--progress` must never render.
pub struct Silent;

impl Report for Silent {
    fn report(&self, _text: &str) -> Result<(), Failure> {
        Ok(())
    }
}

/// Column-aligned table text contract shared by list commands.
pub trait Render {
    /// The complete table text: header, rows, two-space column gaps.
    fn text(&self) -> Result<String, Failure>;
}

/// A column-aligned table bound to headers and pre-rendered cells.
pub struct Table {
    columns: Vec<&'static str>,
    rows: Vec<Vec<String>>,
}

impl Table {
    /// Bind headers and cells without rendering them.
    pub fn new(columns: Vec<&'static str>, rows: Vec<Vec<String>>) -> Self {
        Self { columns, rows }
    }

    fn widths(&self) -> Vec<usize> {
        let mut widths: Vec<usize> = self
            .columns
            .iter()
            .map(|column| column.chars().count())
            .collect();
        for row in &self.rows {
            for (index, cell) in row.iter().enumerate() {
                if let Some(width) = widths.get_mut(index) {
                    *width = (*width).max(cell.chars().count());
                }
            }
        }
        widths
    }
}

/// One table line: the bound cells padded to the bound column widths.
struct Line<'a> {
    widths: &'a [usize],
    cells: &'a [String],
}

impl Line<'_> {
    fn text(&self) -> Result<String, Failure> {
        if self.cells.len() != self.widths.len() {
            return Err(format!(
                "table row has {} cells for {} columns",
                self.cells.len(),
                self.widths.len(),
            )
            .into());
        }
        let mut text = String::new();
        for (index, (cell, width)) in self.cells.iter().zip(self.widths).enumerate() {
            text.push_str(cell);
            if index + 1 < self.widths.len() {
                let padding = width.saturating_sub(cell.chars().count()) + 2;
                text.push_str(&" ".repeat(padding));
            }
        }
        Ok(text.trim_end().to_owned())
    }
}

impl Render for Table {
    fn text(&self) -> Result<String, Failure> {
        let widths = self.widths();
        let header: Vec<String> = self
            .columns
            .iter()
            .map(|column| (*column).to_owned())
            .collect();
        let mut lines = vec![
            Line {
                widths: &widths,
                cells: &header,
            }
            .text()?,
        ];
        for row in &self.rows {
            lines.push(
                Line {
                    widths: &widths,
                    cells: row,
                }
                .text()?,
            );
        }
        Ok(lines.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::{Render, Table};

    #[test]
    fn aligns_columns_to_the_widest_cell() {
        assert_eq!(
            Table::new(
                vec!["ID", "TICKS"],
                vec![
                    vec!["alpha-scan".to_owned(), "12".to_owned()],
                    vec!["beta".to_owned(), "7".to_owned()],
                ],
            )
            .text()
            .expect("render the table"),
            "ID          TICKS\nalpha-scan  12\nbeta        7",
            "each column must widen to its widest cell with a two-space gap",
        );
    }

    #[test]
    fn trims_the_gap_before_an_empty_final_cell() {
        assert_eq!(
            Table::new(
                vec!["ID", "TAGS"],
                vec![vec!["beta".to_owned(), String::new()]],
            )
            .text()
            .expect("render the table"),
            "ID    TAGS\nbeta",
            "a row with a present-but-empty final cell must not keep trailing spaces",
        );
    }

    #[test]
    fn rejects_a_row_with_a_missing_cell() {
        assert_eq!(
            Table::new(vec!["ID", "TAGS"], vec![vec!["beta".to_owned()]],)
                .text()
                .ok(),
            None,
            "a row shorter than the header must fail rather than render a sentinel cell",
        );
    }
}
