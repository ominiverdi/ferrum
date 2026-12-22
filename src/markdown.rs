//! Terminal rendering for markdown assistant text.
//!
//! Assistant text is displayed verbatim by default. When markdown rendering is
//! enabled, GFM pipe tables are laid out for the terminal width, ATX headings
//! render with dimmed markers and highlighted text, lists and block quotes get
//! terminal prefixes, thematic breaks become rule lines, and inline emphasis
//! (`**bold**`, `*italic*`, `` `code` ``, `~~strike~~`) is styled.
//!
//! Everything else is preserved byte for byte, including fenced code blocks,
//! unmatched markers, and any construct this renderer does not understand.
//!
//! Output is returned as [`Piece`] values carrying styled [`Span`]s so callers
//! can map styles onto their palette without this module knowing about colors.

use unicode_width::UnicodeWidthStr;

/// Tables narrower than this fall back to the vertical field layout.
const MIN_TABLE_WIDTH: usize = 24;
/// Columns never shrink below this width before the vertical layout is used.
const MIN_COLUMN_WIDTH: usize = 6;
/// Thematic breaks render as a rule at most this wide.
const MAX_RULE_WIDTH: usize = 60;

/// Inline styling applied to a run of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Emphasis {
    None,
    Bold,
    Italic,
    BoldItalic,
    Code,
    Strike,
    Link,
}

impl Emphasis {
    /// Combines nested emphasis (`*a **b** c*`).
    fn combine(self, other: Self) -> Self {
        use Emphasis::{Bold, BoldItalic, Code, Italic, Link, None, Strike};
        match (self, other) {
            (None, other) => other,
            (other, None) => other,
            (Code, _) | (_, Code) => Code,
            (Link, _) | (_, Link) => Link,
            (Strike, _) | (_, Strike) => Strike,
            (Bold, Italic) | (Italic, Bold) => BoldItalic,
            (BoldItalic, _) | (_, BoldItalic) => BoldItalic,
            (Bold, Bold) => Bold,
            (Italic, Italic) => Italic,
        }
    }
}

/// A run of text with one inline style.
///
/// `target` is set for links and images so callers can emit a terminal
/// hyperlink without parsing the URL back out of the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub emphasis: Emphasis,
    pub target: Option<String>,
}

impl Span {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            emphasis: Emphasis::None,
            target: None,
        }
    }

    fn styled(text: impl Into<String>, emphasis: Emphasis) -> Self {
        Self {
            text: text.into(),
            emphasis,
            target: None,
        }
    }

    fn linked(text: impl Into<String>, emphasis: Emphasis, target: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            emphasis,
            target: Some(target.into()),
        }
    }

    fn width(&self) -> usize {
        UnicodeWidthStr::width(self.text.as_str())
    }
}

/// Line-level styling that applies to a whole rendered line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Assistant,
    Quote,
    Code,
    Rule,
}

/// One rendered line of assistant text, newline included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Line { kind: LineKind, spans: Vec<Span> },
    Heading { level: usize, spans: Vec<Span> },
}

impl Piece {
    fn line(kind: LineKind, spans: Vec<Span>) -> Self {
        Self::Line { kind, spans }
    }

    pub fn text(&self) -> String {
        let spans = match self {
            Self::Line { spans, .. } | Self::Heading { spans, .. } => spans,
        };
        spans.iter().map(|span| span.text.as_str()).collect()
    }
}

/// Formats markdown in `text` for a terminal `width` columns wide.
pub fn format_text(text: &str, width: usize) -> Vec<Piece> {
    let mut formatter = StreamFormatter::new(width);
    let mut pieces = formatter.push(text);
    pieces.extend(formatter.finish());
    pieces
}

/// Incremental formatter used while an assistant response streams to the terminal.
///
/// Ordinary lines are returned as soon as they are complete. Lines that may
/// start a GFM pipe table are held back until the block resolves, so a table can
/// be laid out as a whole while everything around it streams normally. Fenced
/// code blocks are tracked so their contents are never transformed.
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

    /// Feeds a chunk of streamed text and returns the pieces ready to print.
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
                pieces.extend(format_table(&self.pending, self.width));
            } else {
                for line in self.pending.drain(..) {
                    pieces.push(Piece::line(
                        LineKind::Assistant,
                        vec![Span::plain(format!("{line}\n"))],
                    ));
                }
                return pieces;
            }
            self.pending.clear();
        }
        pieces
    }

    fn handle_line(&mut self, line: &str, pieces: &mut Vec<Piece>) {
        if self.fence.is_some() {
            pieces.push(Piece::line(
                LineKind::Code,
                vec![Span::plain(format!("{line}\n"))],
            ));
            if closes_fence(line, self.fence.as_deref().unwrap_or_default()) {
                self.fence = None;
            }
            return;
        }
        if let Some(marker) = opens_fence(line) {
            pieces.push(Piece::line(
                LineKind::Code,
                vec![Span::plain(format!("{line}\n"))],
            ));
            self.fence = Some(marker);
            return;
        }
        if self.pending.is_empty() {
            if line.contains('|') {
                self.pending.push(line.to_string());
            } else {
                pieces.push(render_line(line, self.width));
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
                pieces.push(Piece::line(
                    LineKind::Assistant,
                    vec![Span::plain(format!("{pending}\n"))],
                ));
            }
            if line.contains('|') {
                self.pending.push(line.to_string());
            } else {
                pieces.push(render_line(line, self.width));
            }
            return;
        }
        if line.contains('|') {
            self.pending.push(line.to_string());
            return;
        }
        pieces.extend(format_table(&self.pending, self.width));
        self.pending.clear();
        if line.contains('|') {
            self.pending.push(line.to_string());
        } else {
            pieces.push(render_line(line, self.width));
        }
    }
}

/// Renders one non-table line: heading, thematic break, list item, quote, or prose.
fn render_line(line: &str, width: usize) -> Piece {
    if let Some((level, text)) = heading(line) {
        return Piece::Heading {
            level,
            spans: with_newline(parse_inline(text)),
        };
    }
    if is_thematic_break(line) {
        let rule_width = width.clamp(3, MAX_RULE_WIDTH);
        return Piece::line(
            LineKind::Rule,
            vec![Span::plain(format!("{}\n", "-".repeat(rule_width)))],
        );
    }
    if let Some((indent, marker, rest)) = list_item(line) {
        let mut spans = vec![Span::plain(format!("{indent}{marker} "))];
        spans.extend(parse_inline(rest));
        return Piece::line(LineKind::Assistant, with_newline(spans));
    }
    if let Some((depth, rest)) = quote_line(line) {
        let prefix = "│ ".repeat(depth);
        let mut spans = vec![Span::plain(prefix)];
        spans.extend(parse_inline(rest));
        return Piece::line(LineKind::Quote, with_newline(spans));
    }
    Piece::line(LineKind::Assistant, with_newline(parse_inline(line)))
}

fn with_newline(mut spans: Vec<Span>) -> Vec<Span> {
    match spans.last_mut() {
        Some(span) => span.text.push('\n'),
        None => spans.push(Span::plain("\n")),
    }
    spans
}

/// Returns the text of a thematic break (`---`, `***`, `___`).
fn is_thematic_break(line: &str) -> bool {
    let trimmed = line.trim();
    for marker in ['-', '*', '_'] {
        let mut count = 0;
        let mut only_marker = true;
        for ch in trimmed.chars() {
            if ch == marker {
                count += 1;
            } else if !ch.is_whitespace() {
                only_marker = false;
                break;
            }
        }
        if only_marker && count >= 3 {
            return true;
        }
    }
    false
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

/// Returns `(indent, bullet, rest)` for list items. Ordered markers keep their
/// number and are normalized to `1.`; unordered markers become a bullet.
fn list_item(line: &str) -> Option<(String, String, &str)> {
    let indent_len = line.len() - line.trim_start().len();
    let indent = &line[..indent_len];
    if indent.contains('\t') {
        return None;
    }
    let rest = &line[indent_len..];
    for marker in ['-', '*', '+'] {
        if let Some(after) = rest.strip_prefix(marker)
            && let Some(after) = after.strip_prefix(' ')
        {
            return Some((indent.to_string(), "•".to_string(), after.trim_start()));
        }
    }
    let digits = rest.chars().take_while(|ch| ch.is_ascii_digit()).count();
    if digits > 0 {
        let after = &rest[digits..];
        if let Some(after) = after.strip_prefix('.').or_else(|| after.strip_prefix(')'))
            && let Some(after) = after.strip_prefix(' ')
        {
            return Some((
                indent.to_string(),
                format!("{}.", &rest[..digits]),
                after.trim_start(),
            ));
        }
    }
    None
}

/// Returns `(depth, text)` for block quote lines, including nested `>>`.
fn quote_line(line: &str) -> Option<(usize, &str)> {
    let mut rest = line.trim_start();
    if !rest.starts_with('>') {
        return None;
    }
    let mut depth = 0;
    while let Some(after) = rest.strip_prefix('>') {
        depth += 1;
        rest = after.strip_prefix(' ').unwrap_or(after);
    }
    Some((depth, rest))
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

/// Parses inline markdown into styled spans. Unmatched markers stay literal.
fn parse_inline(text: &str) -> Vec<Span> {
    parse_spans(text, Emphasis::None)
}

fn parse_spans(text: &str, base: Emphasis) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut index = 0;
    while index < text.len() {
        let rest = &text[index..];
        let ch = rest.chars().next().unwrap_or_default();

        if ch == '\\'
            && let Some(next) = rest.chars().nth(1)
        {
            push_span(&mut spans, next.to_string(), base);
            index += 1 + next.len_utf8();
            continue;
        }

        if ch == '`'
            && let Some((content, end)) = parse_code_span(text, index)
        {
            push_span(&mut spans, content, Emphasis::Code);
            index = end;
            continue;
        }

        if ch == '!'
            && rest.starts_with("![")
            && let Some((alt, url, end)) = parse_link(text, index + 1)
        {
            spans.extend(linked_spans(&format!("[image] {alt}"), base, url));
            push_span(&mut spans, " ", base);
            push_linked(&mut spans, format!("({url})"), Emphasis::Link, url);
            index = end;
            continue;
        }

        if ch == '['
            && let Some((label, url, end)) = parse_link(text, index)
        {
            spans.extend(linked_spans(label, base, url));
            push_span(&mut spans, " ", base);
            push_linked(&mut spans, format!("({url})"), Emphasis::Link, url);
            index = end;
            continue;
        }

        if ch == '<'
            && let Some((url, end)) = parse_autolink(text, index)
        {
            push_linked(&mut spans, url.to_string(), Emphasis::Link, url);
            index = end;
            continue;
        }

        if let Some((emphasis, content, end)) = parse_emphasis(text, index) {
            spans.extend(parse_spans(content, base.combine(emphasis)));
            index = end;
            continue;
        }

        if ch == '&'
            && let Some((decoded, end)) = decode_entity(text, index)
        {
            push_span(&mut spans, decoded, base);
            index = end;
            continue;
        }

        push_span(&mut spans, ch.to_string(), base);
        index += ch.len_utf8();
    }
    spans
}

fn push_span(spans: &mut Vec<Span>, text: impl Into<String>, emphasis: Emphasis) {
    let text = text.into();
    if text.is_empty() {
        return;
    }
    match spans.last_mut() {
        Some(last) if last.emphasis == emphasis && last.target.is_none() => {
            last.text.push_str(&text)
        }
        _ => spans.push(Span::styled(text, emphasis)),
    }
}

fn push_linked(spans: &mut Vec<Span>, text: impl Into<String>, emphasis: Emphasis, target: &str) {
    let text = text.into();
    if text.is_empty() {
        return;
    }
    match spans.last_mut() {
        Some(last) if last.emphasis == emphasis && last.target.as_deref() == Some(target) => {
            last.text.push_str(&text);
        }
        _ => spans.push(Span::linked(text, emphasis, target)),
    }
}

/// Parses `label` and marks every span as pointing at `target`.
fn linked_spans(label: &str, base: Emphasis, target: &str) -> Vec<Span> {
    parse_spans(label, base)
        .into_iter()
        .map(|mut span| {
            span.target = Some(target.to_string());
            span
        })
        .collect()
}

/// Parses a backtick code span. Returns the content and the index after it.
fn parse_code_span(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let run = run_length(bytes, start, b'`');
    let mut cursor = start + run;
    while cursor < text.len() {
        if bytes[cursor] == b'`' {
            let closing = run_length(bytes, cursor, b'`');
            if closing == run {
                let raw = &text[start + run..cursor];
                let content = if raw.len() > 2
                    && raw.starts_with(' ')
                    && raw.ends_with(' ')
                    && !raw.trim().is_empty()
                {
                    &raw[1..raw.len() - 1]
                } else {
                    raw
                };
                if !content.is_empty() {
                    return Some((content.to_string(), cursor + closing));
                }
            }
            cursor += closing;
            continue;
        }
        cursor += next_char_len(text, cursor);
    }
    None
}

fn run_length(bytes: &[u8], start: usize, marker: u8) -> usize {
    let mut length = 0;
    while start + length < bytes.len() && bytes[start + length] == marker {
        length += 1;
    }
    length
}

fn next_char_len(text: &str, index: usize) -> usize {
    text[index..]
        .chars()
        .next()
        .map(|ch| ch.len_utf8())
        .unwrap_or(1)
}

/// Parses `[label](url)`; returns `(label, url, index after)`.
fn parse_link(text: &str, start: usize) -> Option<(&str, &str, usize)> {
    let rest = text.get(start..)?;
    if !rest.starts_with('[') {
        return None;
    }
    let label_end = find_unescaped(rest, "](")?;
    let label = &rest[1..label_end];
    let url_start = label_end + 2;
    let url_end = find_unescaped(&rest[url_start..], ")")? + url_start;
    let url = rest[url_start..url_end].trim();
    if label.is_empty() || url.is_empty() {
        return None;
    }
    let url = url.split_whitespace().next().unwrap_or(url);
    Some((label, url, start + url_end + 1))
}

/// Parses `<https://...>` autolinks.
fn parse_autolink(text: &str, start: usize) -> Option<(&str, usize)> {
    let rest = text.get(start..)?;
    let end = rest.find('>')?;
    let inner = &rest[1..end];
    let looks_like_url = inner.contains("://")
        || inner.starts_with("mailto:")
        || inner.starts_with("www.")
        || !inner.contains(' ') && inner.contains('@') && inner.contains('.');
    if !looks_like_url || inner.contains(' ') {
        return None;
    }
    Some((inner, start + end + 1))
}

fn find_unescaped(text: &str, needle: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index + needle.len() <= text.len() {
        if bytes[index] == b'\\' {
            index += 1 + next_char_len(text, index + 1);
            continue;
        }
        if text[index..].starts_with(needle) {
            return Some(index);
        }
        index += next_char_len(text, index);
    }
    None
}

/// Parses emphasis and strikethrough. Returns `(emphasis, content, index after)`.
fn parse_emphasis(text: &str, start: usize) -> Option<(Emphasis, &str, usize)> {
    const DELIMITERS: &[(&str, Emphasis)] = &[
        ("***", Emphasis::BoldItalic),
        ("___", Emphasis::BoldItalic),
        ("**", Emphasis::Bold),
        ("__", Emphasis::Bold),
        ("~~", Emphasis::Strike),
        ("*", Emphasis::Italic),
        ("_", Emphasis::Italic),
    ];
    let rest = text.get(start..)?;
    let bytes = text.as_bytes();
    let marker = *bytes.get(start)?;
    for (delimiter, emphasis) in DELIMITERS {
        if !rest.starts_with(delimiter) {
            continue;
        }
        if run_length(bytes, start, marker) != delimiter.len() {
            continue;
        }
        if delimiter.starts_with('_') && !underscore_opens(text, start) {
            continue;
        }
        let content_start = start + delimiter.len();
        if text[content_start..].starts_with(char::is_whitespace) {
            continue;
        }
        let mut search = content_start;
        while let Some(close) = find_closing(text, search, delimiter) {
            if delimiter.starts_with('_') && !underscore_closes(text, close) {
                search = close + 1;
                continue;
            }
            let content = &text[content_start..close];
            if content.is_empty() || content.ends_with(char::is_whitespace) {
                search = close + 1;
                continue;
            }
            return Some((*emphasis, content, close + delimiter.len()));
        }
    }
    None
}

/// Finds the next closing delimiter whose marker run has exactly the delimiter
/// length, skipping escaped characters.
fn find_closing(text: &str, from: usize, delimiter: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let marker = *delimiter.as_bytes().first()?;
    let mut index = from;
    while index + delimiter.len() <= text.len() {
        if bytes[index] == b'\\' {
            index += 1 + next_char_len(text, index + 1);
            continue;
        }
        let starts_run = index == 0 || bytes[index - 1] != marker;
        if bytes[index] == marker
            && starts_run
            && run_length(bytes, index, marker) == delimiter.len()
        {
            return Some(index);
        }
        index += next_char_len(text, index);
    }
    None
}

fn char_before(text: &str, index: usize) -> Option<char> {
    text[..index].chars().next_back()
}

fn char_after(text: &str, index: usize) -> Option<char> {
    text[index..].chars().next()
}

/// `_` only opens emphasis at a word boundary.
fn underscore_opens(text: &str, index: usize) -> bool {
    match char_before(text, index) {
        None => true,
        Some(ch) => !ch.is_alphanumeric(),
    }
}

/// `_` only closes emphasis at a word boundary.
fn underscore_closes(text: &str, index: usize) -> bool {
    match char_after(text, index + 1) {
        None => true,
        Some(ch) => !ch.is_alphanumeric(),
    }
}

fn decode_entity(text: &str, start: usize) -> Option<(String, usize)> {
    let rest = text.get(start..)?;
    let end = rest.find(';')?;
    if end > 12 {
        return None;
    }
    let entity = &rest[1..end];
    let decoded = match entity {
        "amp" => "&".to_string(),
        "lt" => "<".to_string(),
        "gt" => ">".to_string(),
        "quot" => "\"".to_string(),
        "apos" => "'".to_string(),
        "nbsp" => " ".to_string(),
        "mdash" => "—".to_string(),
        "ndash" => "–".to_string(),
        "hellip" => "…".to_string(),
        _ => {
            let code = entity.strip_prefix('#')?;
            let value = match code.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => code.parse::<u32>().ok()?,
            };
            char::from_u32(value)?.to_string()
        }
    };
    Some((decoded, start + end + 1))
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

fn format_table(lines: &[String], width: usize) -> Vec<Piece> {
    let header = row_spans(&lines[0]);
    let alignments = alignments(lines);
    let mut rows: Vec<Vec<Vec<Span>>> = Vec::new();
    for line in &lines[2..] {
        let cells = split_row(line);
        if cells.len() > header.len() {
            return raw_lines(lines);
        }
        rows.push(cells.iter().map(|cell| parse_inline(cell)).collect());
    }

    let column_count = header.len();
    if column_count == 0 {
        return raw_lines(lines);
    }

    let mut natural = vec![1usize; column_count];
    for (index, cell) in header.iter().enumerate() {
        natural[index] = natural[index].max(spans_width(cell));
    }
    for row in &rows {
        for (index, cell) in row.iter().enumerate() {
            natural[index] = natural[index].max(spans_width(cell));
        }
    }

    let overhead = 3 * column_count + 1;
    if width < MIN_TABLE_WIDTH || width < overhead + column_count * MIN_COLUMN_WIDTH {
        return vertical_table(&header, &rows, width);
    }
    let widths = fit_widths(&natural, width - overhead);

    let mut pieces = vec![Piece::line(
        LineKind::Assistant,
        render_row(&header, &widths, &alignments),
    )];
    pieces.push(Piece::line(
        LineKind::Assistant,
        vec![Span::plain(render_separator(&widths))],
    ));
    for row in &rows {
        pieces.push(Piece::line(
            LineKind::Assistant,
            render_row(row, &widths, &alignments),
        ));
    }
    pieces
}

fn row_spans(line: &str) -> Vec<Vec<Span>> {
    split_row(line)
        .iter()
        .map(|cell| parse_inline(cell))
        .collect()
}

fn raw_lines(lines: &[String]) -> Vec<Piece> {
    lines
        .iter()
        .map(|line| Piece::line(LineKind::Assistant, vec![Span::plain(format!("{line}\n"))]))
        .collect()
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

fn render_row(cells: &[Vec<Span>], widths: &[usize], alignments: &[Alignment]) -> Vec<Span> {
    let wrapped = (0..widths.len())
        .map(|index| {
            let cell = cells.get(index).map(Vec::as_slice).unwrap_or(&[]);
            wrap_spans(cell, widths[index])
        })
        .collect::<Vec<_>>();
    let height = wrapped.iter().map(Vec::len).max().unwrap_or(1);
    let mut spans = Vec::new();
    for line in 0..height {
        spans.push(Span::plain("|"));
        for (index, width) in widths.iter().enumerate() {
            let empty = Vec::new();
            let cell = wrapped[index].get(line).unwrap_or(&empty);
            let alignment = alignments.get(index).copied().unwrap_or(Alignment::Left);
            spans.push(Span::plain(" "));
            spans.extend(pad_spans(cell, *width, alignment));
            spans.push(Span::plain(" |"));
        }
        spans.push(Span::plain("\n"));
    }
    spans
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

fn vertical_table(header: &[Vec<Span>], rows: &[Vec<Vec<Span>>], width: usize) -> Vec<Piece> {
    let header_text: Vec<String> = header.iter().map(|cell| plain_text(cell)).collect();
    let mut pieces = Vec::new();
    for (row_index, row) in rows.iter().enumerate() {
        if row_index > 0 {
            pieces.push(Piece::line(LineKind::Assistant, vec![Span::plain("\n")]));
        }
        for (index, name) in header_text.iter().enumerate() {
            let cell = row.get(index).map(Vec::as_slice).unwrap_or(&[]);
            let prefix = if index == 0 {
                format!("- {name}: ")
            } else {
                format!("  {name}: ")
            };
            let indent = " ".repeat(UnicodeWidthStr::width(prefix.as_str()));
            let value_width = width
                .saturating_sub(UnicodeWidthStr::width(prefix.as_str()))
                .max(8);
            for (line_index, line) in wrap_spans(cell, value_width).iter().enumerate() {
                let mut spans = vec![Span::plain(if line_index == 0 {
                    prefix.clone()
                } else {
                    indent.clone()
                })];
                spans.extend(line.clone());
                spans.push(Span::plain("\n"));
                pieces.push(Piece::line(LineKind::Assistant, spans));
            }
        }
    }
    pieces
}

fn plain_text(spans: &[Span]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

fn spans_width(spans: &[Span]) -> usize {
    spans.iter().map(Span::width).sum()
}

fn pad_spans(spans: &[Span], width: usize, alignment: Alignment) -> Vec<Span> {
    let padding = width.saturating_sub(spans_width(spans));
    let (before, after) = match alignment {
        Alignment::Left => (0, padding),
        Alignment::Right => (padding, 0),
        Alignment::Center => (padding / 2, padding - padding / 2),
    };
    let mut padded = Vec::new();
    if before > 0 {
        padded.push(Span::plain(" ".repeat(before)));
    }
    padded.extend(spans.iter().cloned());
    if after > 0 {
        padded.push(Span::plain(" ".repeat(after)));
    }
    padded
}

/// Wraps styled text to `width` columns, preserving span styles across lines.
fn wrap_spans(spans: &[Span], width: usize) -> Vec<Vec<Span>> {
    if width == 0 {
        return vec![Vec::new()];
    }
    let mut lines: Vec<Vec<Span>> = Vec::new();
    let mut current: Vec<Span> = Vec::new();
    let mut current_width = 0usize;

    for (word, emphasis) in words(spans) {
        let word_width = UnicodeWidthStr::width(word.as_str());
        if current_width > 0 && current_width + 1 + word_width <= width {
            push_span(&mut current, format!(" {word}"), emphasis);
            current_width += 1 + word_width;
            continue;
        }
        if current_width > 0 {
            lines.push(std::mem::take(&mut current));
        }
        let mut remaining = word;
        loop {
            let remaining_width = UnicodeWidthStr::width(remaining.as_str());
            if remaining_width <= width {
                push_span(&mut current, remaining, emphasis);
                current_width = remaining_width;
                break;
            }
            let (head, tail) = split_word(&remaining, width);
            lines.push(vec![Span::styled(head, emphasis)]);
            remaining = tail;
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

/// Splits spans into whitespace-separated words with their emphasis.
fn words(spans: &[Span]) -> Vec<(String, Emphasis)> {
    let mut result: Vec<(String, Emphasis)> = Vec::new();
    let mut current: Option<(String, Emphasis)> = None;
    for span in spans {
        for ch in span.text.chars() {
            if ch.is_whitespace() {
                if let Some(word) = current.take() {
                    result.push(word);
                }
                continue;
            }
            match &mut current {
                Some((text, emphasis)) if *emphasis == span.emphasis => text.push(ch),
                Some(_) => {
                    if let Some(word) = current.take() {
                        result.push(word);
                    }
                    current = Some((ch.to_string(), span.emphasis));
                }
                None => current = Some((ch.to_string(), span.emphasis)),
            }
        }
    }
    if let Some(word) = current {
        result.push(word);
    }
    result
}

/// Splits a word at `width` display columns.
fn split_word(word: &str, width: usize) -> (String, String) {
    let mut consumed = String::new();
    let mut used = 0;
    for (index, ch) in word.char_indices() {
        let ch_width = UnicodeWidthStr::width(ch.to_string().as_str());
        if used + ch_width > width {
            return (consumed, word[index..].to_string());
        }
        used += ch_width;
        consumed.push(ch);
    }
    (consumed, String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flatten(pieces: &[Piece]) -> String {
        pieces.iter().map(Piece::text).collect()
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

    fn styles(text: &str) -> Vec<(String, Emphasis)> {
        parse_inline(text)
            .into_iter()
            .map(|span| (span.text, span.emphasis))
            .collect()
    }

    fn kinds(pieces: &[Piece]) -> Vec<LineKind> {
        pieces
            .iter()
            .map(|piece| match piece {
                Piece::Line { kind, .. } => *kind,
                Piece::Heading { .. } => LineKind::Assistant,
            })
            .collect()
    }

    #[test]
    fn keeps_plain_prose_verbatim() {
        let text = "plain prose\nwith punctuation: a-b, 1.5, x|y\n";
        assert_eq!(format(text, 80), text);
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
        assert!(rendered.contains("seven"), "{rendered}");
        assert!(rendered.contains("ten"), "{rendered}");
    }

    #[test]
    fn falls_back_to_vertical_layout_on_narrow_terminals() {
        let text = "| Step | Needs #460? |\n|---|---|\n| Plan + rehearse | No - start now |\n";
        let rendered = format(text, 20);
        assert!(!rendered.contains('|'), "{rendered}");
        assert!(rendered.contains("- Step: Plan +"), "{rendered}");
        assert!(rendered.contains("Needs #460?:"), "{rendered}");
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
    fn preserves_fenced_code_blocks() {
        for text in [
            "```\n| not | a | table |\n|---|---|\n# not a heading\n```\n",
            "~~~\n- not a list\n> not a quote\n~~~\n",
        ] {
            let pieces = format_text(text, 40);
            assert_eq!(flatten(&pieces), text);
            assert!(kinds(&pieces).iter().all(|kind| *kind == LineKind::Code));
        }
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
        assert_eq!(format(text, 40), "| a | b |\n|---|---|\n| 1 | 2 |\n");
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
    fn keeps_malformed_tables_raw() {
        let no_delimiter = "| a | b |\nno delimiter here\n";
        assert_eq!(format(no_delimiter, 80), no_delimiter);
        let mismatched = "| a | b |\n|---|---|---|\n| 1 | 2 |\n";
        assert_eq!(format(mismatched, 80), mismatched);
        let extra_cells = "| a | b |\n|---|---|\n| 1 | 2 | 3 |\n";
        assert_eq!(format(extra_cells, 80), extra_cells);
    }

    #[test]
    fn renders_headings_with_levels_and_stripped_closers() {
        let pieces = format_text("# Title\nprose\n## Sub ###\n###### Deep\n", 80);
        let headings: Vec<(usize, String)> = pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Heading { level, spans } => Some((*level, plain_text(spans))),
                Piece::Line { .. } => None,
            })
            .collect();
        assert_eq!(
            headings,
            vec![
                (1, "Title\n".to_string()),
                (2, "Sub\n".to_string()),
                (6, "Deep\n".to_string()),
            ]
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
            let pieces = format_text(text, 80);
            assert!(
                !pieces
                    .iter()
                    .any(|piece| matches!(piece, Piece::Heading { .. })),
                "{text}"
            );
        }
    }

    #[test]
    fn renders_bullet_and_ordered_lists() {
        let rendered = format("- first\n  - nested\n1. one\n2) two\n", 80);
        assert_eq!(rendered, "• first\n  • nested\n1. one\n2. two\n");
    }

    #[test]
    fn keeps_task_list_checkboxes() {
        assert_eq!(
            format("- [ ] todo\n- [x] done\n", 80),
            "• [ ] todo\n• [x] done\n"
        );
    }

    #[test]
    fn renders_block_quotes_with_depth_prefixes() {
        let pieces = format_text("> quoted\n>> nested\n", 80);
        assert_eq!(flatten(&pieces), "│ quoted\n│ │ nested\n");
        assert_eq!(kinds(&pieces), vec![LineKind::Quote, LineKind::Quote]);
    }

    #[test]
    fn renders_thematic_breaks() {
        for text in ["---\n", "***\n", "___\n", "- - -\n"] {
            let pieces = format_text(text, 30);
            assert_eq!(flatten(&pieces), format!("{}\n", "-".repeat(30)), "{text}");
            assert_eq!(kinds(&pieces), vec![LineKind::Rule], "{text}");
        }
        let wide = format("---\n", 200);
        assert_eq!(wide, format!("{}\n", "-".repeat(MAX_RULE_WIDTH)));
    }

    #[test]
    fn styles_bold_italic_and_code_spans() {
        assert_eq!(
            styles("a **bold** b"),
            vec![
                ("a ".to_string(), Emphasis::None),
                ("bold".to_string(), Emphasis::Bold),
                (" b".to_string(), Emphasis::None),
            ]
        );
        assert_eq!(
            styles("*italic* and _also_"),
            vec![
                ("italic".to_string(), Emphasis::Italic),
                (" and ".to_string(), Emphasis::None),
                ("also".to_string(), Emphasis::Italic),
            ]
        );
        assert_eq!(styles("`code`"), vec![("code".to_string(), Emphasis::Code)]);
        assert_eq!(
            styles("``a ` b``"),
            vec![("a ` b".to_string(), Emphasis::Code)]
        );
    }

    #[test]
    fn styles_bold_italic_strike_and_nesting() {
        assert_eq!(
            styles("***both***"),
            vec![("both".to_string(), Emphasis::BoldItalic)]
        );
        assert_eq!(
            styles("~~gone~~"),
            vec![("gone".to_string(), Emphasis::Strike)]
        );
        assert_eq!(
            styles("*a **b** c*"),
            vec![
                ("a ".to_string(), Emphasis::Italic),
                ("b".to_string(), Emphasis::BoldItalic),
                (" c".to_string(), Emphasis::Italic),
            ]
        );
    }

    #[test]
    fn keeps_unmatched_markers_literal() {
        for text in [
            "**unclosed",
            "a * b",
            "snake_case_name",
            "50% * 2 = 100%",
            "`unclosed",
        ] {
            let spans = styles(text);
            assert_eq!(plain_text(&raw(spans)), text, "{text}");
        }
    }

    fn raw(spans: Vec<(String, Emphasis)>) -> Vec<Span> {
        spans
            .into_iter()
            .map(|(text, emphasis)| Span {
                text,
                emphasis,
                target: None,
            })
            .collect()
    }

    #[test]
    fn renders_links_images_and_autolinks() {
        assert_eq!(
            styles("[docs](https://example.test/a)"),
            vec![
                ("docs".to_string(), Emphasis::None),
                (" ".to_string(), Emphasis::None),
                ("(https://example.test/a)".to_string(), Emphasis::Link),
            ]
        );
        assert_eq!(
            styles("![diagram](https://example.test/d.png)"),
            vec![
                ("[image] diagram".to_string(), Emphasis::None),
                (" ".to_string(), Emphasis::None),
                ("(https://example.test/d.png)".to_string(), Emphasis::Link),
            ]
        );
        assert_eq!(
            styles("<https://example.test>"),
            vec![("https://example.test".to_string(), Emphasis::Link)]
        );
    }

    #[test]
    fn links_carry_their_target_for_terminal_hyperlinks() {
        let spans = parse_inline("see [docs](https://example.test/a) and <https://example.test/b>");
        let targets: Vec<Option<&str>> = spans.iter().map(|span| span.target.as_deref()).collect();
        assert_eq!(
            targets,
            vec![
                None,
                Some("https://example.test/a"),
                None,
                Some("https://example.test/a"),
                None,
                Some("https://example.test/b"),
            ]
        );
        // The space between the label and the URL is not part of the link.
        assert_eq!(spans[2].text, " ");
        assert!(spans[3].text.starts_with('('), "{:?}", spans[3]);

        let image = parse_inline("![d](https://example.test/d.png)");
        let linked: Vec<&Span> = image.iter().filter(|span| span.target.is_some()).collect();
        assert_eq!(linked.len(), 2);
        assert!(
            linked
                .iter()
                .all(|span| span.target.as_deref() == Some("https://example.test/d.png"))
        );
        assert!(
            image
                .iter()
                .any(|span| span.text == " " && span.target.is_none())
        );
    }

    #[test]
    fn plain_text_never_carries_a_target() {
        let spans = parse_inline("no links here, just **bold** and `code`");
        assert!(spans.iter().all(|span| span.target.is_none()));
    }

    #[test]
    fn decodes_escapes_and_entities() {
        assert_eq!(
            styles("\\*not italic\\*"),
            vec![("*not italic*".to_string(), Emphasis::None)]
        );
        assert_eq!(
            styles("a &amp; b &lt;c&gt; &#65;"),
            vec![("a & b <c> A".to_string(), Emphasis::None)]
        );
    }

    #[test]
    fn styles_inline_markdown_inside_table_cells() {
        let text = "| item | note |\n|---|---|\n| `code` | **bold** |\n";
        let pieces = format_text(text, 60);
        let row = pieces
            .iter()
            .find(|piece| piece.text().contains("code"))
            .expect("row");
        let Piece::Line { spans, .. } = row else {
            panic!("expected line");
        };
        assert!(spans.iter().any(|span| span.emphasis == Emphasis::Code));
        assert!(spans.iter().any(|span| span.emphasis == Emphasis::Bold));
    }

    #[test]
    fn streams_prose_immediately_and_buffers_tables() {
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
    fn streams_inline_styles_as_they_arrive() {
        let mut formatter = StreamFormatter::new(80);
        let pieces = formatter.push("**bold** text\n");
        assert_eq!(flatten(&pieces), "bold text\n");
        let Piece::Line { spans, .. } = &pieces[0] else {
            panic!("expected line");
        };
        assert_eq!(spans[0].emphasis, Emphasis::Bold);
    }
}
