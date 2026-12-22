//! Terminal rendering for markdown assistant text.
//!
//! Assistant text is displayed verbatim by default. When markdown rendering is
//! enabled, GFM pipe tables (a header row plus a `|---|` delimiter row) are
//! reformatted into aligned, wrapped, terminal-width-aware tables and ATX
//! headings lose their `#` markers. Every other byte of the response is
//! preserved unchanged.
//!
//! Output is returned as [`Piece`] values so callers can style headings
//! without this module knowing about colors.

use unicode_width::UnicodeWidthStr;

/// One display unit of rendered assistant text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Ordinary text, printed with the assistant style.
    Text(String),
    /// ATX heading: `level` is the marker count, `text` the heading text.
    /// Callers render the `#` markers themselves so they can style them apart
    /// from the heading text.
    Heading { level: usize, text: String },
}

/// Tables narrower than this fall back to the vertical field layout.
const MIN_TABLE_WIDTH: usize = 24;
/// Columns never shrink below this width before the vertical layout is used.
const MIN_COLUMN_WIDTH: usize = 6;

/// Formats markdown in `text` for a terminal `width` columns wide.
pub fn format_text(text: &str, width: usize) -> Vec<Piece> {
    let mut formatter = StreamFormatter::new(width);
    let mut pieces = formatter.push(text);
    pieces.extend(formatter.finish());
    pieces
}

/// Incremental formatter used while an assistant response streams to the terminal.
///
/// Ordinary prose is returned as soon as it is complete. Lines that may start a
/// GFM pipe table are held back until the block resolves, so a table can be laid
/// out as a whole while everything around it streams normally.
pub struct StreamFormatter {
    width: usize,
    fence: Option<String>,
    line: String,
    pending: Vec<String>,
}

impl StreamFormatter {
    pub fn new(width: usize) -> Self {
        Self {
            width: width.max(1),
            fence: None,
            line: String::new(),
            pending: Vec::new(),
        }
    }

    /// Feeds a chunk of streamed text and returns the pieces that are ready to print.
    pub fn push(&mut self, chunk: &str) -> Vec<Piece> {
        let mut pieces = Vec::new();
        for ch in chunk.chars() {
            if ch == '\n' {
                let line = std::mem::take(&mut self.line);
                self.handle_line(&line, &mut pieces);
            } else {
                self.line.push(ch);
            }
        }
        pieces
    }

    /// Flushes any held-back text. Call once when the response is complete.
    pub fn finish(&mut self) -> Vec<Piece> {
        let mut pieces = Vec::new();
        if !self.line.is_empty() {
            let line = std::mem::take(&mut self.line);
            self.handle_line(&line, &mut pieces);
        }
        if !self.pending.is_empty() {
            if self.pending.len() >= 2 && is_table(&self.pending) {
                emit_raw(&mut pieces, &format_table(&self.pending, self.width));
            } else {
                emit_raw(&mut pieces, &raw_block(&self.pending));
            }
            self.pending.clear();
        }
        pieces
    }

    fn handle_line(&mut self, line: &str, pieces: &mut Vec<Piece>) {
        if self.fence.is_some() {
            emit_raw_line(pieces, line);
            if closes_fence(line, self.fence.as_deref().unwrap_or_default()) {
                self.fence = None;
            }
            return;
        }
        if let Some(marker) = opens_fence(line) {
            emit_raw_line(pieces, line);
            self.fence = Some(marker);
            return;
        }
        if self.pending.is_empty() {
            if line.contains('|') {
                self.pending.push(line.to_string());
            } else {
                emit_line(pieces, line);
            }
            return;
        }
        if self.pending.len() == 1 {
            let header_cells = split_row(&self.pending[0]).len();
            if is_delimiter_row(line, header_cells) {
                self.pending.push(line.to_string());
                return;
            }
            for pending in self.pending.drain(..) {
                emit_raw_line(pieces, &pending);
            }
            if line.contains('|') {
                self.pending.push(line.to_string());
            } else {
                emit_line(pieces, line);
            }
            return;
        }
        if line.contains('|') {
            self.pending.push(line.to_string());
            return;
        }
        emit_raw(pieces, &format_table(&self.pending, self.width));
        self.pending.clear();
        if line.contains('|') {
            self.pending.push(line.to_string());
        } else {
            emit_line(pieces, line);
        }
    }
}

/// Emits a completed line, turning ATX headings into heading pieces.
fn emit_line(pieces: &mut Vec<Piece>, line: &str) {
    match heading(line) {
        Some((level, text)) => pieces.push(Piece::Heading {
            level,
            text: format!("{text}\n"),
        }),
        None => emit_raw_line(pieces, line),
    }
}

fn emit_raw_line(pieces: &mut Vec<Piece>, line: &str) {
    emit_raw(pieces, &format!("{line}\n"));
}

fn emit_raw(pieces: &mut Vec<Piece>, text: &str) {
    pieces.push(Piece::Text(text.to_string()));
}

/// Returns the level and text of an ATX heading line (`#`..`######`, space
/// required), with any closing sequence removed.
fn heading(line: &str) -> Option<(usize, &str)> {
    let trimmed = line.trim_start();
    let level = trimmed.len() - trimmed.trim_start_matches('#').len();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = &trimmed[level..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    let text = rest.trim();
    let core = text.trim_end_matches('#');
    let text = if core.len() == text.len() {
        text
    } else if core.is_empty() {
        return None;
    } else if core.ends_with([' ', '\t']) {
        core.trim_end()
    } else {
        text
    };
    if text.is_empty() {
        None
    } else {
        Some((level, text))
    }
}

fn opens_fence(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    for marker in ["```", "~~~"] {
        if trimmed.starts_with(marker) {
            return Some(marker.to_string());
        }
    }
    None
}

fn closes_fence(line: &str, marker: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with(marker) && trimmed.chars().all(|ch| marker.contains(ch))
}

/// Splits a table row into trimmed cells, honoring `\|` escapes and dropping the
/// optional outer pipes.
fn split_row(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for ch in line.chars() {
        match ch {
            _ if escaped => {
                current.push(ch);
                escaped = false;
            }
            '\\' => {
                current.push('\\');
                escaped = true;
            }
            '|' => {
                cells.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    cells.push(current);
    if cells.first().is_some_and(|cell| cell.trim().is_empty()) {
        cells.remove(0);
    }
    if cells.len() > 1 && cells.last().is_some_and(|cell| cell.trim().is_empty()) {
        cells.pop();
    }
    cells
        .into_iter()
        .map(|cell| cell.trim().replace("\\|", "|").replace("\\\\", "\\"))
        .collect()
}

fn is_delimiter_row(line: &str, columns: usize) -> bool {
    let cells = split_row(line);
    if cells.is_empty() || cells.len() != columns {
        return false;
    }
    cells.iter().all(|cell| {
        let cell = cell.trim();
        let cell = cell.strip_prefix(':').unwrap_or(cell);
        let cell = cell.strip_suffix(':').unwrap_or(cell);
        !cell.is_empty() && cell.chars().all(|ch| ch == '-')
    })
}

fn is_table(lines: &[String]) -> bool {
    lines.len() >= 2 && is_delimiter_row(&lines[1], split_row(&lines[0]).len())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Alignment {
    Left,
    Right,
    Center,
}

fn alignments(lines: &[String]) -> Vec<Alignment> {
    split_row(&lines[1])
        .into_iter()
        .map(|cell| {
            let cell = cell.trim();
            match (cell.starts_with(':'), cell.ends_with(':')) {
                (true, true) => Alignment::Center,
                (false, true) => Alignment::Right,
                _ => Alignment::Left,
            }
        })
        .collect()
}

fn format_table(lines: &[String], width: usize) -> String {
    let header = split_row(&lines[0]);
    let alignments = alignments(lines);
    let mut rows: Vec<Vec<String>> = Vec::new();
    for line in &lines[2..] {
        let cells = split_row(line);
        if cells.len() > header.len() {
            return raw_block(lines);
        }
        rows.push(cells);
    }

    let column_count = header.len();
    if column_count == 0 {
        return raw_block(lines);
    }

    let mut natural = vec![1usize; column_count];
    for (index, cell) in header.iter().enumerate() {
        natural[index] = natural[index].max(cell_width(cell));
    }
    for row in &rows {
        for (index, cell) in row.iter().enumerate() {
            natural[index] = natural[index].max(cell_width(cell));
        }
    }

    // Columns are laid out as `| cell | cell |`.
    let overhead = 3 * column_count + 1;
    if width < MIN_TABLE_WIDTH || width < overhead + column_count * MIN_COLUMN_WIDTH {
        return vertical_table(&header, &rows, width);
    }
    let available = width - overhead;
    let widths = fit_widths(&natural, available);

    let mut output = String::new();
    output.push_str(&render_row(&header, &widths, &alignments));
    output.push_str(&render_separator(&widths));
    for row in &rows {
        output.push_str(&render_row(row, &widths, &alignments));
    }
    output
}

/// Shrinks natural widths to the available space, preferring wider columns.
fn fit_widths(natural: &[usize], available: usize) -> Vec<usize> {
    let total: usize = natural.iter().sum();
    if total <= available {
        return natural.to_vec();
    }
    let mut widths = natural
        .iter()
        .map(|value| (*value).min(MIN_COLUMN_WIDTH))
        .collect::<Vec<_>>();
    let mut remaining = available.saturating_sub(widths.iter().sum::<usize>());
    while remaining > 0 {
        let mut best = None;
        for (index, natural_width) in natural.iter().enumerate() {
            if widths[index] >= *natural_width {
                continue;
            }
            let need = natural_width - widths[index];
            match best {
                Some((_, best_need)) if best_need >= need => {}
                _ => best = Some((index, need)),
            }
        }
        let Some((index, _)) = best else {
            break;
        };
        widths[index] += 1;
        remaining -= 1;
    }
    widths
}

fn render_row(cells: &[String], widths: &[usize], alignments: &[Alignment]) -> String {
    let wrapped = (0..widths.len())
        .map(|index| {
            let cell = cells.get(index).map(String::as_str).unwrap_or("");
            wrap_cell(cell, widths[index])
        })
        .collect::<Vec<_>>();
    let height = wrapped.iter().map(Vec::len).max().unwrap_or(1);
    let mut output = String::new();
    for line in 0..height {
        output.push('|');
        for (index, width) in widths.iter().enumerate() {
            let cell = wrapped[index].get(line).map(String::as_str).unwrap_or("");
            let alignment = alignments.get(index).copied().unwrap_or(Alignment::Left);
            output.push(' ');
            output.push_str(&pad(cell, *width, alignment));
            output.push(' ');
            output.push('|');
        }
        output.push('\n');
    }
    output
}

fn render_separator(widths: &[usize]) -> String {
    let mut output = String::from("|");
    for width in widths {
        output.push_str(&"-".repeat(width + 2));
        output.push('|');
    }
    output.push('\n');
    output
}

fn vertical_table(header: &[String], rows: &[Vec<String>], width: usize) -> String {
    let mut output = String::new();
    for (row_index, row) in rows.iter().enumerate() {
        if row_index > 0 {
            output.push('\n');
        }
        for (index, name) in header.iter().enumerate() {
            let value = row.get(index).map(String::as_str).unwrap_or("");
            let label = name.trim();
            let prefix = if index == 0 {
                format!("- {label}: ")
            } else {
                format!("  {label}: ")
            };
            let indent = " ".repeat(cell_width(&prefix));
            let value_width = width.saturating_sub(cell_width(&prefix)).max(8);
            for (value_index, line) in wrap_cell(value, value_width).iter().enumerate() {
                if value_index == 0 {
                    output.push_str(&prefix);
                } else {
                    output.push_str(&indent);
                }
                output.push_str(line);
                output.push('\n');
            }
        }
    }
    output
}

fn raw_block(lines: &[String]) -> String {
    let mut output = lines.join("\n");
    output.push('\n');
    output
}

fn cell_width(cell: &str) -> usize {
    UnicodeWidthStr::width(cell)
}

fn pad(cell: &str, width: usize, alignment: Alignment) -> String {
    let cell_width = cell_width(cell);
    let padding = width.saturating_sub(cell_width);
    match alignment {
        Alignment::Left => format!("{cell}{}", " ".repeat(padding)),
        Alignment::Right => format!("{}{cell}", " ".repeat(padding)),
        Alignment::Center => {
            let left = padding / 2;
            let right = padding - left;
            format!("{}{cell}{}", " ".repeat(left), " ".repeat(right))
        }
    }
}

fn wrap_cell(cell: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![String::new()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in cell.split_whitespace() {
        let word_width = cell_width(word);
        if current.is_empty() {
            if word_width <= width {
                current.push_str(word);
                continue;
            }
            let mut rest = word;
            while cell_width(rest) > width {
                let mut split = 0;
                let mut used = 0;
                for (index, ch) in rest.char_indices() {
                    let ch_width = cell_width(&ch.to_string());
                    if used + ch_width > width {
                        break;
                    }
                    used += ch_width;
                    split = index + ch.len_utf8();
                }
                lines.push(rest[..split].to_string());
                rest = &rest[split..];
            }
            current.push_str(rest);
            continue;
        }
        let candidate_width = cell_width(&current) + 1 + word_width;
        if candidate_width <= width {
            current.push(' ');
            current.push_str(word);
            continue;
        }
        lines.push(std::mem::take(&mut current));
        if word_width <= width {
            current.push_str(word);
        } else {
            let mut rest = word;
            while cell_width(rest) > width {
                let mut split = 0;
                let mut used = 0;
                for (index, ch) in rest.char_indices() {
                    let ch_width = cell_width(&ch.to_string());
                    if used + ch_width > width {
                        break;
                    }
                    used += ch_width;
                    split = index + ch.len_utf8();
                }
                lines.push(rest[..split].to_string());
                rest = &rest[split..];
            }
            current.push_str(rest);
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flatten(pieces: &[Piece]) -> String {
        pieces
            .iter()
            .map(|piece| match piece {
                Piece::Text(text) => text.as_str(),
                Piece::Heading { text, .. } => text.as_str(),
            })
            .collect()
    }

    fn format(text: &str, width: usize) -> String {
        flatten(&format_text(text, width))
    }

    fn push(formatter: &mut StreamFormatter, chunk: &str) -> String {
        flatten(&formatter.push(chunk))
    }

    fn finish(formatter: &mut StreamFormatter) -> String {
        flatten(&formatter.finish())
    }

    #[test]
    fn keeps_prose_and_non_table_content_verbatim() {
        let text = "plain prose\nwith **markdown** and `code | pipe`\n";
        assert_eq!(format(text, 80), text);

        let headers_only = "| a | b |\nno delimiter here\n";
        assert_eq!(format(headers_only, 80), headers_only);

        let mismatched = "| a | b |\n|---|---|---|\n| 1 | 2 |\n";
        assert_eq!(format(mismatched, 80), mismatched);
    }

    #[test]
    fn aligns_and_pads_a_small_table() {
        let text =
            "| Class | Reload touches? |\n|---|---|\n| Canonical | No |\n| Source-owned | Yes |\n";
        let rendered = format(text, 80);
        let lines: Vec<&str> = rendered.lines().collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0], "| Class        | Reload touches? |");
        assert_eq!(lines[1], "|--------------|-----------------|");
        assert_eq!(lines[2], "| Canonical    | No              |");
        assert_eq!(lines[3], "| Source-owned | Yes             |");
        // every rendered line fits the terminal width
        assert!(rendered.lines().all(|line| line.chars().count() <= 80));
    }

    #[test]
    fn wraps_wide_cells_within_the_terminal_width() {
        let text = "| Name | Notes |\n|---|---|\n| alpha | one two three four five six seven eight nine ten |\n";
        let rendered = format(text, 40);
        assert!(
            rendered
                .lines()
                .all(|line| UnicodeWidthStr::width(line) <= 40)
        );
        assert!(rendered.contains("| alpha |"), "{rendered}");
        assert!(rendered.contains("seven"), "{rendered}");
        assert!(rendered.contains("ten"), "{rendered}");
    }

    #[test]
    fn falls_back_to_vertical_layout_on_narrow_terminals() {
        let text = "| Step | Needs #460? |\n|---|---|\n| Plan + rehearse | No - start now |\n";
        let rendered = format(text, 20);
        assert!(!rendered.contains('|'), "{rendered}");
        assert_eq!(
            rendered,
            "- Step: Plan +\n        rehearse\n  Needs #460?: No -\n               start\n               now\n"
        );
        assert!(
            rendered
                .lines()
                .all(|line| UnicodeWidthStr::width(line) <= 20)
        );
    }

    #[test]
    fn honors_alignment_markers() {
        let text = "| n | m |\n|--:|:-:|\n| 1 | x |\n| 22 | yyy |\n";
        let rendered = format(text, 40);
        let lines: Vec<&str> = rendered.lines().collect();
        assert!(lines[2].starts_with("|  1 |  x  |"), "{rendered}");
        assert!(lines[3].starts_with("| 22 | yyy |"), "{rendered}");
    }

    #[test]
    fn preserves_pipes_inside_fenced_code_blocks() {
        let text = "```\n| not | a | table |\n|---|---|\n| 1 | 2 |\n```\n";
        assert_eq!(format(text, 40), text);
        let tilde = "~~~\n| not | a | table |\n|---|\n~~~\n";
        assert_eq!(format(tilde, 40), tilde);
    }

    #[test]
    fn unescapes_escaped_pipes_and_trims_cells() {
        let text = "| a | b |\n|---|---|\n| x \\| y |  spaced  |\n";
        let rendered = format(text, 40);
        assert!(rendered.contains("| x | y |"), "{rendered}");
        assert!(rendered.contains("spaced"), "{rendered}");
    }

    #[test]
    fn supports_tables_without_outer_pipes() {
        let text = "a | b\n--- | ---\n1 | 2\n";
        let rendered = format(text, 40);
        assert_eq!(rendered, "| a | b |\n|---|---|\n| 1 | 2 |\n");
    }

    #[test]
    fn counts_double_width_characters() {
        let text = "| 名前 | value |\n|---|---|\n| あ | 1 |\n";
        let rendered = format(text, 40);
        let lines: Vec<&str> = rendered.lines().collect();
        assert_eq!(
            UnicodeWidthStr::width(lines[0]),
            UnicodeWidthStr::width(lines[2])
        );
    }

    #[test]
    fn streams_prose_immediately_and_holds_back_only_tables() {
        let mut formatter = StreamFormatter::new(80);
        assert_eq!(push(&mut formatter, "hello\n"), "hello\n");
        assert_eq!(push(&mut formatter, "| a | b |\n"), "");
        assert_eq!(push(&mut formatter, "|---|---|\n| 1 | 2 |\n"), "");
        assert_eq!(
            push(&mut formatter, "after\n"),
            "| a | b |\n|---|---|\n| 1 | 2 |\nafter\n"
        );
        assert_eq!(finish(&mut formatter), "");
    }

    #[test]
    fn flushes_held_back_lines_that_never_become_a_table() {
        let mut formatter = StreamFormatter::new(80);
        assert_eq!(push(&mut formatter, "a | b\n"), "");
        assert_eq!(push(&mut formatter, "plain\n"), "a | b\nplain\n");
        assert_eq!(finish(&mut formatter), "");
    }

    #[test]
    fn flushes_a_trailing_table_without_a_final_newline() {
        let mut formatter = StreamFormatter::new(80);
        assert_eq!(push(&mut formatter, "| a | b |\n|---|---|\n| 1 | 2 |"), "");
        assert_eq!(finish(&mut formatter), "| a | b |\n|---|---|\n| 1 | 2 |\n");
    }

    #[test]
    fn keeps_too_many_cells_raw_instead_of_dropping_data() {
        let text = "| a | b |\n|---|---|\n| 1 | 2 | 3 |\n";
        assert_eq!(format(text, 80), text);
    }

    #[test]
    fn renders_atx_headings_without_markers() {
        let text = "# Title\nprose\n## Sub section\n###### Deep\n";
        let pieces = format_text(text, 80);
        assert_eq!(
            pieces,
            vec![
                Piece::Heading {
                    level: 1,
                    text: "Title\n".to_string()
                },
                Piece::Text("prose\n".to_string()),
                Piece::Heading {
                    level: 2,
                    text: "Sub section\n".to_string()
                },
                Piece::Heading {
                    level: 6,
                    text: "Deep\n".to_string()
                },
            ]
        );
    }

    #[test]
    fn strips_closing_heading_hashes_only_after_a_space() {
        assert_eq!(
            format_text("# trailing ###\n", 80),
            vec![Piece::Heading {
                level: 1,
                text: "trailing\n".to_string()
            }]
        );
        assert_eq!(
            format_text("# glued###\n", 80),
            vec![Piece::Heading {
                level: 1,
                text: "glued###\n".to_string()
            }]
        );
    }

    #[test]
    fn leaves_non_heading_lines_alone() {
        for text in [
            "#nospace\n",
            "####### seven hashes\n",
            "#\n",
            "#   \n",
            "text with # inside\n",
            "> # quoted heading\n",
        ] {
            assert_eq!(
                format_text(text, 80),
                vec![Piece::Text(text.to_string())],
                "{text}"
            );
        }
    }

    #[test]
    fn keeps_headings_inside_code_fences_and_tables_raw() {
        let fenced = "```\n# not a heading\n```\n";
        let pieces = format_text(fenced, 80);
        assert_eq!(flatten(&pieces), fenced);
        assert!(pieces.iter().all(|piece| matches!(piece, Piece::Text(_))));

        let table = "| a | b |\n|---|---|\n| # | x |\n";
        let pieces = format_text(table, 80);
        assert!(pieces.iter().all(|piece| matches!(piece, Piece::Text(_))));
    }

    #[test]
    fn streams_headings_as_heading_pieces() {
        let mut formatter = StreamFormatter::new(80);
        assert_eq!(
            formatter.push("## Section\n"),
            vec![Piece::Heading {
                level: 2,
                text: "Section\n".to_string()
            }]
        );
        assert_eq!(formatter.finish(), Vec::<Piece>::new());
    }
}
