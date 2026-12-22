use crate::{atomic_file, config::ColorMode, terminal_text};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::IsTerminal, path::Path};

const PALETTE_FILES: &[(&str, &str)] = &[
    ("ansi-dark.toml", include_str!("../palettes/ansi-dark.toml")),
    (
        "ansi-light.toml",
        include_str!("../palettes/ansi-light.toml"),
    ),
    ("ayu.toml", include_str!("../palettes/ayu.toml")),
    (
        "catppuccin-macchiato.toml",
        include_str!("../palettes/catppuccin-macchiato.toml"),
    ),
    (
        "catppuccin.toml",
        include_str!("../palettes/catppuccin.toml"),
    ),
    ("dracula.toml", include_str!("../palettes/dracula.toml")),
    (
        "everforest.toml",
        include_str!("../palettes/everforest.toml"),
    ),
    ("flexoki.toml", include_str!("../palettes/flexoki.toml")),
    ("gruvbox.toml", include_str!("../palettes/gruvbox.toml")),
    (
        "high-contrast-amber.toml",
        include_str!("../palettes/high-contrast-amber.toml"),
    ),
    (
        "high-contrast-cyberpunk.toml",
        include_str!("../palettes/high-contrast-cyberpunk.toml"),
    ),
    (
        "high-contrast-fire-ice.toml",
        include_str!("../palettes/high-contrast-fire-ice.toml"),
    ),
    (
        "high-contrast-matrix.toml",
        include_str!("../palettes/high-contrast-matrix.toml"),
    ),
    (
        "high-contrast-neon.toml",
        include_str!("../palettes/high-contrast-neon.toml"),
    ),
    (
        "high-contrast-terminal.toml",
        include_str!("../palettes/high-contrast-terminal.toml"),
    ),
    ("kanagawa.toml", include_str!("../palettes/kanagawa.toml")),
    ("monokai.toml", include_str!("../palettes/monokai.toml")),
    ("nord.toml", include_str!("../palettes/nord.toml")),
    ("one-dark.toml", include_str!("../palettes/one-dark.toml")),
    ("opencode.toml", include_str!("../palettes/opencode.toml")),
    ("pi-dark.toml", include_str!("../palettes/pi-dark.toml")),
    ("rosepine.toml", include_str!("../palettes/rosepine.toml")),
    ("solarized.toml", include_str!("../palettes/solarized.toml")),
    (
        "tokyonight.toml",
        include_str!("../palettes/tokyonight.toml"),
    ),
];

/// Palette keys introduced after the first seeded palettes shipped. Older files
/// gain these keys at their built-in values; keys a user removed themselves are
/// left alone because only this list is ever appended.
const PALETTE_ADDED_KEYS: &[&str] = &["heading", "heading_marker", "code", "quote", "link"];

pub fn seed_palettes(config_dir: &Path) {
    let palette_dir = config_dir.join("color-palettes");
    if fs::create_dir_all(&palette_dir).is_err() {
        return;
    }
    for (name, content) in PALETTE_FILES {
        let path = palette_dir.join(name);
        if !path.exists() {
            let _ = atomic_file::replace(&path, content.as_bytes(), None);
            continue;
        }
        let _ = append_missing_palette_keys(&path, content);
    }
}

/// Adds palette keys that the file does not define yet, leaving existing values,
/// comments, and formatting untouched. Returns true when the file was updated.
///
/// Seeded palettes are user-owned: this only appends keys introduced after the
/// file was written, so an older copy keeps its colors and gains the new tokens
/// at their built-in values.
fn append_missing_palette_keys(path: &Path, builtin: &str) -> Result<bool> {
    let (text, identity) = atomic_file::read_text_with_identity(path)?;
    let Ok(existing) = text.parse::<toml::Value>() else {
        return Ok(false);
    };
    let Some(existing) = existing.as_table() else {
        return Ok(false);
    };
    let Ok(builtin_value) = builtin.parse::<toml::Value>() else {
        return Ok(false);
    };
    let Some(builtin_table) = builtin_value.as_table() else {
        return Ok(false);
    };
    if text.lines().any(|line| line.trim_start().starts_with('[')) {
        // Section headers would capture appended keys; leave the file alone.
        return Ok(false);
    }
    let mut additions = Vec::new();
    for key in PALETTE_ADDED_KEYS {
        if existing.contains_key(*key) {
            continue;
        }
        let Some(value) = builtin_table.get(*key).and_then(|value| value.as_str()) else {
            continue;
        };
        additions.push(format!("{key} = \"{value}\""));
    }
    if additions.is_empty() {
        return Ok(false);
    }
    let mut updated = text;
    if !updated.ends_with('\n') {
        updated.push('\n');
    }
    for addition in &additions {
        updated.push_str(addition);
        updated.push('\n');
    }
    atomic_file::replace(path, updated.as_bytes(), Some(identity))?;
    Ok(true)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ColorToken {
    Prompt,
    Hr,
    Assistant,
    Thinking,
    Heading,
    HeadingMarker,
    Code,
    Quote,
    Link,
    Tool,
    ToolOutput,
    Status,
    Highlight,
    Success,
    Warning,
    Error,
    DiffAdded,
    DiffRemoved,
    DiffHunk,
    DiffMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ColorPalette {
    pub prompt: String,
    pub hr: String,
    pub assistant: String,
    pub thinking: String,
    pub heading: String,
    pub heading_marker: String,
    pub code: String,
    pub quote: String,
    pub link: String,
    pub tool: String,
    pub tool_output: String,
    pub status: String,
    pub highlight: String,
    pub success: String,
    pub warning: String,
    pub error: String,
    pub diff_added: String,
    pub diff_removed: String,
    pub diff_hunk: String,
    pub diff_meta: String,
}

impl Default for ColorPalette {
    fn default() -> Self {
        Self {
            prompt: "cyan".to_string(),
            hr: "bold".to_string(),
            assistant: "default".to_string(),
            thinking: "dim".to_string(),
            heading: "bold magenta".to_string(),
            heading_marker: "dim".to_string(),
            code: "cyan".to_string(),
            quote: "dim".to_string(),
            link: "underline cyan".to_string(),
            tool: "cyan".to_string(),
            tool_output: "dim".to_string(),
            status: "dim".to_string(),
            highlight: "yellow".to_string(),
            success: "green".to_string(),
            warning: "yellow".to_string(),
            error: "red".to_string(),
            diff_added: "green".to_string(),
            diff_removed: "red".to_string(),
            diff_hunk: "cyan".to_string(),
            diff_meta: "dim".to_string(),
        }
    }
}

impl ColorPalette {
    pub fn load(config_dir: &Path) -> Result<Self> {
        let path = config_dir.join("colors.toml");
        if !path.exists() {
            return Ok(Self::default());
        }
        Self::load_file_lenient(&path)
    }

    pub fn load_palette_file(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let raw: BTreeMap<String, toml::Value> =
            toml::from_str(&text).with_context(|| format!("failed to parse {}", path.display()))?;
        Self::from_raw_entries(raw, true)
            .with_context(|| format!("invalid palette {}", path.display()))
    }

    fn load_file_lenient(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let raw: BTreeMap<String, toml::Value> =
            toml::from_str(&text).with_context(|| format!("failed to parse {}", path.display()))?;
        Self::from_raw_entries(raw, false)
    }

    fn from_raw_entries(raw: BTreeMap<String, toml::Value>, strict: bool) -> Result<Self> {
        Self::from_entries_impl(
            raw.into_iter().map(|(key, value)| {
                let value = match value {
                    toml::Value::String(value) => Some(value),
                    toml::Value::Integer(value) if (0..=255).contains(&value) => {
                        Some(value.to_string())
                    }
                    _ => None,
                };
                (key, value)
            }),
            strict,
        )
    }

    #[cfg(test)]
    fn from_entries(entries: impl IntoIterator<Item = (String, Option<String>)>) -> Self {
        Self::from_entries_impl(entries, false).expect("lenient palette parsing cannot fail")
    }

    fn from_entries_impl(
        entries: impl IntoIterator<Item = (String, Option<String>)>,
        strict: bool,
    ) -> Result<Self> {
        let mut palette = Self::default();
        for (key, value) in entries {
            let Some(value) = value else {
                let message = format!("{key}: expected string or 0-255 integer");
                if strict {
                    anyhow::bail!(message);
                }
                eprintln!("[colors] ignoring {}", terminal_text::sanitize(&message));
                continue;
            };
            if AnsiStyle::parse(&value).is_none() {
                let message = format!("{key}: unsupported color spec '{value}'");
                if strict {
                    anyhow::bail!(message);
                }
                eprintln!("[colors] ignoring {}", terminal_text::sanitize(&message));
                continue;
            }
            match key.as_str() {
                "prompt" => palette.prompt = value,
                "hr" | "separator" | "rule" => palette.hr = value,
                "assistant" | "assistant_text" => palette.assistant = value,
                "thinking" | "thinking_text" => palette.thinking = value,
                "heading" | "header" => palette.heading = value,
                "heading_marker" | "header_marker" => palette.heading_marker = value,
                "code" | "code_text" => palette.code = value,
                "quote" | "blockquote" => palette.quote = value,
                "link" | "url" => palette.link = value,
                "tool" | "tool_title" => palette.tool = value,
                "tool_output" | "result" => palette.tool_output = value,
                "status" | "notice" => palette.status = value,
                "highlight" => palette.highlight = value,
                "success" => palette.success = value,
                "warning" => palette.warning = value,
                "error" => palette.error = value,
                "diff_added" | "diff_insert" | "diff_inserted" => palette.diff_added = value,
                "diff_removed" | "diff_delete" | "diff_deleted" => palette.diff_removed = value,
                "diff_hunk" => palette.diff_hunk = value,
                "diff_meta" => palette.diff_meta = value,
                _ => {
                    let message = format!("unknown color token '{key}'");
                    if strict {
                        anyhow::bail!(message);
                    }
                    eprintln!("[colors] ignoring {}", terminal_text::sanitize(&message));
                }
            }
        }
        Ok(palette)
    }

    /// Extra SGR attributes layered on top of a palette entry.
    pub fn paint_styled(
        &self,
        token: ColorToken,
        mode: ColorMode,
        attributes: &[Attribute],
        text: impl AsRef<str>,
    ) -> String {
        self.paint_styled_for(token, mode, OutputStream::Stderr, attributes, text)
    }

    pub fn paint_styled_stdout(
        &self,
        token: ColorToken,
        mode: ColorMode,
        attributes: &[Attribute],
        text: impl AsRef<str>,
    ) -> String {
        self.paint_styled_for(token, mode, OutputStream::Stdout, attributes, text)
    }

    pub fn prefix_suffix_styled_stdout(
        &self,
        token: ColorToken,
        mode: ColorMode,
        attributes: &[Attribute],
    ) -> (String, &'static str) {
        if !color_enabled_for(mode, OutputStream::Stdout) {
            return (String::new(), "");
        }
        let Some(style) = self.style(token, attributes) else {
            return (String::new(), "");
        };
        style.prefix_suffix()
    }

    pub fn paint_stdout_styled(
        &self,
        token: ColorToken,
        mode: ColorMode,
        attributes: &[Attribute],
        text: impl AsRef<str>,
    ) -> String {
        self.paint_styled_for(token, mode, OutputStream::Stdout, attributes, text)
    }

    fn paint_styled_for(
        &self,
        token: ColorToken,
        mode: ColorMode,
        stream: OutputStream,
        attributes: &[Attribute],
        text: impl AsRef<str>,
    ) -> String {
        let text = terminal_text::sanitize(text.as_ref());
        if !color_enabled_for(mode, stream) {
            return text;
        }
        let Some(style) = self.style(token, attributes) else {
            return text;
        };
        style.paint(&text)
    }

    fn style(&self, token: ColorToken, attributes: &[Attribute]) -> Option<AnsiStyle> {
        let mut style = AnsiStyle::parse(self.spec(token))?;
        for attribute in attributes {
            let code = attribute.code().to_string();
            if !style.codes.contains(&code) {
                style.codes.push(code);
            }
        }
        Some(style)
    }

    pub fn paint(&self, token: ColorToken, mode: ColorMode, text: impl AsRef<str>) -> String {
        self.paint_for(token, mode, OutputStream::Stderr, text)
    }

    pub fn paint_stdout(
        &self,
        token: ColorToken,
        mode: ColorMode,
        text: impl AsRef<str>,
    ) -> String {
        self.paint_for(token, mode, OutputStream::Stdout, text)
    }

    fn paint_for(
        &self,
        token: ColorToken,
        mode: ColorMode,
        stream: OutputStream,
        text: impl AsRef<str>,
    ) -> String {
        let text = terminal_text::sanitize(text.as_ref());
        if !color_enabled_for(mode, stream) {
            return text;
        }
        let Some(style) = AnsiStyle::parse(self.spec(token)) else {
            return text;
        };
        style.paint(&text)
    }

    pub fn prefix_suffix_stdout(
        &self,
        token: ColorToken,
        mode: ColorMode,
    ) -> (String, &'static str) {
        self.prefix_suffix_for(token, mode, OutputStream::Stdout)
    }

    fn prefix_suffix_for(
        &self,
        token: ColorToken,
        mode: ColorMode,
        stream: OutputStream,
    ) -> (String, &'static str) {
        if !color_enabled_for(mode, stream) {
            return (String::new(), "");
        }
        let Some(style) = AnsiStyle::parse(self.spec(token)) else {
            return (String::new(), "");
        };
        style.prefix_suffix()
    }

    pub fn spec(&self, token: ColorToken) -> &str {
        match token {
            ColorToken::Prompt => &self.prompt,
            ColorToken::Hr => &self.hr,
            ColorToken::Assistant => &self.assistant,
            ColorToken::Thinking => &self.thinking,
            ColorToken::Heading => &self.heading,
            ColorToken::HeadingMarker => &self.heading_marker,
            ColorToken::Code => &self.code,
            ColorToken::Quote => &self.quote,
            ColorToken::Link => &self.link,
            ColorToken::Tool => &self.tool,
            ColorToken::ToolOutput => &self.tool_output,
            ColorToken::Status => &self.status,
            ColorToken::Highlight => &self.highlight,
            ColorToken::Success => &self.success,
            ColorToken::Warning => &self.warning,
            ColorToken::Error => &self.error,
            ColorToken::DiffAdded => &self.diff_added,
            ColorToken::DiffRemoved => &self.diff_removed,
            ColorToken::DiffHunk => &self.diff_hunk,
            ColorToken::DiffMeta => &self.diff_meta,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputStream {
    Stdout,
    Stderr,
}

pub fn color_enabled_for(mode: ColorMode, stream: OutputStream) -> bool {
    let is_terminal = match stream {
        OutputStream::Stdout => std::io::stdout().is_terminal(),
        OutputStream::Stderr => std::io::stderr().is_terminal(),
    };
    color_enabled_for_terminal(mode, is_terminal)
}

fn color_enabled_for_terminal(mode: ColorMode, is_terminal: bool) -> bool {
    match mode {
        ColorMode::Auto => is_terminal,
        ColorMode::On => true,
        ColorMode::Off => false,
    }
}

/// SGR attributes layered on a palette entry by inline markdown styling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribute {
    Bold,
    Italic,
    Strike,
}

impl Attribute {
    fn code(self) -> &'static str {
        match self {
            Self::Bold => "1",
            Self::Italic => "3",
            Self::Strike => "9",
        }
    }
}

struct AnsiStyle {
    codes: Vec<String>,
}

impl AnsiStyle {
    fn parse(spec: &str) -> Option<Self> {
        let spec = spec.trim();
        if spec.is_empty() || matches!(spec, "default" | "normal" | "none" | "off") {
            return Some(Self { codes: Vec::new() });
        }
        if let Some(hex) = spec.strip_prefix('#') {
            let (r, g, b) = parse_hex_rgb(hex)?;
            return Some(Self {
                codes: vec![format!("38;2;{r};{g};{b}")],
            });
        }
        if let Ok(index) = spec.parse::<u8>() {
            return Some(Self {
                codes: vec![format!("38;5;{index}")],
            });
        }

        let normalized = spec.replace(['_', '-'], " ").to_ascii_lowercase();
        let parts = normalized.split_whitespace().collect::<Vec<_>>();
        if parts.is_empty() {
            return Some(Self { codes: Vec::new() });
        }

        let mut codes = Vec::new();
        let mut color_parts = Vec::new();
        let mut index = 0;
        while index < parts.len() {
            match parts[index] {
                "bold" => codes.push("1".to_string()),
                "dim" => codes.push("2".to_string()),
                "italic" => codes.push("3".to_string()),
                "underline" => codes.push("4".to_string()),
                "strikethrough" | "strike" | "crossed-out" | "crossedout" => {
                    codes.push("9".to_string())
                }
                "bright" if index + 1 < parts.len() => {
                    codes.push(named_color_code(parts[index + 1], true)?.to_string());
                    index += 1;
                }
                color => color_parts.push(color),
            }
            index += 1;
        }

        if !color_parts.is_empty() {
            if color_parts.len() == 1
                && let Some(code) = named_color_code(color_parts[0], false)
            {
                codes.push(code.to_string());
                return Some(Self { codes });
            }
            let color_name = color_parts.join("");
            if let Some(hex) = color_name.strip_prefix('#') {
                let (r, g, b) = parse_hex_rgb(hex)?;
                codes.push(format!("38;2;{r};{g};{b}"));
                return Some(Self { codes });
            }
            if let Ok(index) = color_name.parse::<u8>() {
                codes.push(format!("38;5;{index}"));
                return Some(Self { codes });
            }
            let index = xterm_color_index(&color_name)?;
            codes.push(format!("38;5;{index}"));
        }
        Some(Self { codes })
    }

    fn paint(&self, text: &str) -> String {
        if self.codes.is_empty() {
            return text.to_string();
        }
        format!("\x1b[{}m{text}\x1b[0m", self.codes.join(";"))
    }

    fn prefix_suffix(&self) -> (String, &'static str) {
        if self.codes.is_empty() {
            return (String::new(), "");
        }
        (format!("\x1b[{}m", self.codes.join(";")), "\x1b[0m")
    }
}

fn named_color_code(color: &str, bright: bool) -> Option<u8> {
    let base = match color {
        "black" => 30,
        "red" => 31,
        "green" => 32,
        "yellow" => 33,
        "blue" => 34,
        "magenta" | "purple" => 35,
        "cyan" => 36,
        "white" => 37,
        "gray" | "grey" => 90,
        _ => return None,
    };
    Some(if bright && (30..=37).contains(&base) {
        base + 60
    } else {
        base
    })
}

fn normalize_xterm_color_name(name: &str) -> String {
    name.chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect::<String>()
        .replace("grey", "gray")
}

fn xterm_color_index(name: &str) -> Option<u8> {
    match normalize_xterm_color_name(name).as_str() {
        "black" => Some(0),
        "maroon" => Some(1),
        "green" => Some(2),
        "olive" => Some(3),
        "navy" => Some(4),
        "purple" => Some(5),
        "teal" => Some(6),
        "silver" => Some(7),
        "gray" => Some(8),
        "red" => Some(9),
        "lime" => Some(10),
        "yellow" => Some(11),
        "blue" => Some(12),
        "fuchsia" => Some(13),
        "aqua" => Some(14),
        "white" => Some(15),
        "gray0" => Some(16),
        "navyblue" => Some(17),
        "darkblue" => Some(18),
        "blue3" => Some(19),
        "blue1" => Some(21),
        "darkgreen" => Some(22),
        "deepskyblue4" => Some(23),
        "dodgerblue3" => Some(26),
        "dodgerblue2" => Some(27),
        "green4" => Some(28),
        "springgreen4" => Some(29),
        "turquoise4" => Some(30),
        "deepskyblue3" => Some(31),
        "dodgerblue1" => Some(33),
        "green3" => Some(34),
        "springgreen3" => Some(35),
        "darkcyan" => Some(36),
        "lightseagreen" => Some(37),
        "deepskyblue2" => Some(38),
        "deepskyblue1" => Some(39),
        "springgreen2" => Some(42),
        "cyan3" => Some(43),
        "darkturquoise" => Some(44),
        "turquoise2" => Some(45),
        "green1" => Some(46),
        "springgreen1" => Some(48),
        "mediumspringgreen" => Some(49),
        "cyan2" => Some(50),
        "cyan1" => Some(51),
        "darkred" => Some(52),
        "deeppink4" => Some(53),
        "purple4" => Some(54),
        "purple3" => Some(56),
        "blueviolet" => Some(57),
        "orange4" => Some(58),
        "gray37" => Some(59),
        "mediumpurple4" => Some(60),
        "slateblue3" => Some(61),
        "royalblue1" => Some(63),
        "chartreuse4" => Some(64),
        "darkseagreen4" => Some(65),
        "paleturquoise4" => Some(66),
        "steelblue" => Some(67),
        "steelblue3" => Some(68),
        "cornflowerblue" => Some(69),
        "chartreuse3" => Some(70),
        "cadetblue" => Some(72),
        "skyblue3" => Some(74),
        "steelblue1" => Some(75),
        "palegreen3" => Some(77),
        "seagreen3" => Some(78),
        "aquamarine3" => Some(79),
        "mediumturquoise" => Some(80),
        "chartreuse2" => Some(82),
        "seagreen2" => Some(83),
        "seagreen1" => Some(84),
        "aquamarine1" => Some(86),
        "darkslategray2" => Some(87),
        "darkmagenta" => Some(90),
        "darkviolet" => Some(92),
        "lightpink4" => Some(95),
        "plum4" => Some(96),
        "mediumpurple3" => Some(97),
        "slateblue1" => Some(99),
        "yellow4" => Some(100),
        "wheat4" => Some(101),
        "gray53" => Some(102),
        "lightslategray" => Some(103),
        "mediumpurple" => Some(104),
        "lightslateblue" => Some(105),
        "darkolivegreen3" => Some(107),
        "darkseagreen" => Some(108),
        "lightskyblue3" => Some(109),
        "skyblue2" => Some(111),
        "darkseagreen3" => Some(115),
        "darkslategray3" => Some(116),
        "skyblue1" => Some(117),
        "chartreuse1" => Some(118),
        "lightgreen" => Some(119),
        "palegreen1" => Some(121),
        "darkslategray1" => Some(123),
        "red3" => Some(124),
        "mediumvioletred" => Some(126),
        "magenta3" => Some(127),
        "darkorange3" => Some(130),
        "indianred" => Some(131),
        "hotpink3" => Some(132),
        "mediumorchid3" => Some(133),
        "mediumorchid" => Some(134),
        "mediumpurple2" => Some(135),
        "darkgoldenrod" => Some(136),
        "lightsalmon3" => Some(137),
        "rosybrown" => Some(138),
        "gray63" => Some(139),
        "mediumpurple1" => Some(141),
        "gold3" => Some(142),
        "darkkhaki" => Some(143),
        "navajowhite3" => Some(144),
        "gray69" => Some(145),
        "lightsteelblue3" => Some(146),
        "lightsteelblue" => Some(147),
        "yellow3" => Some(148),
        "darkseagreen2" => Some(151),
        "lightcyan3" => Some(152),
        "lightskyblue1" => Some(153),
        "greenyellow" => Some(154),
        "darkolivegreen2" => Some(155),
        "darkseagreen1" => Some(158),
        "paleturquoise1" => Some(159),
        "deeppink3" => Some(161),
        "magenta2" => Some(165),
        "hotpink2" => Some(169),
        "orchid" => Some(170),
        "mediumorchid1" => Some(171),
        "orange3" => Some(172),
        "lightpink3" => Some(174),
        "pink3" => Some(175),
        "plum3" => Some(176),
        "violet" => Some(177),
        "lightgoldenrod3" => Some(179),
        "tan" => Some(180),
        "mistyrose3" => Some(181),
        "thistle3" => Some(182),
        "plum2" => Some(183),
        "khaki3" => Some(185),
        "lightgoldenrod2" => Some(186),
        "lightyellow3" => Some(187),
        "gray84" => Some(188),
        "lightsteelblue1" => Some(189),
        "yellow2" => Some(190),
        "darkolivegreen1" => Some(191),
        "honeydew2" => Some(194),
        "lightcyan1" => Some(195),
        "red1" => Some(196),
        "deeppink2" => Some(197),
        "deeppink1" => Some(198),
        "magenta1" => Some(201),
        "orangered1" => Some(202),
        "indianred1" => Some(203),
        "hotpink" => Some(205),
        "darkorange" => Some(208),
        "salmon1" => Some(209),
        "lightcoral" => Some(210),
        "palevioletred1" => Some(211),
        "orchid2" => Some(212),
        "orchid1" => Some(213),
        "orange1" => Some(214),
        "sandybrown" => Some(215),
        "lightsalmon1" => Some(216),
        "lightpink1" => Some(217),
        "pink1" => Some(218),
        "plum1" => Some(219),
        "gold1" => Some(220),
        "navajowhite1" => Some(223),
        "mistyrose1" => Some(224),
        "thistle1" => Some(225),
        "yellow1" => Some(226),
        "lightgoldenrod1" => Some(227),
        "khaki1" => Some(228),
        "wheat1" => Some(229),
        "cornsilk1" => Some(230),
        "gray100" => Some(231),
        "gray3" => Some(232),
        "gray7" => Some(233),
        "gray11" => Some(234),
        "gray15" => Some(235),
        "gray19" => Some(236),
        "gray23" => Some(237),
        "gray27" => Some(238),
        "gray30" => Some(239),
        "gray35" => Some(240),
        "gray39" => Some(241),
        "gray42" => Some(242),
        "gray46" => Some(243),
        "gray50" => Some(244),
        "gray54" => Some(245),
        "gray58" => Some(246),
        "gray62" => Some(247),
        "gray66" => Some(248),
        "gray70" => Some(249),
        "gray74" => Some(250),
        "gray78" => Some(251),
        "gray82" => Some(252),
        "gray85" => Some(253),
        "gray89" => Some(254),
        "gray93" => Some(255),
        _ => None,
    }
}

fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let bytes = hex.as_bytes();
    if bytes.len() != 6 || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let component = |pair: &[u8]| {
        let text = std::str::from_utf8(pair).ok()?;
        u8::from_str_radix(text, 16).ok()
    };
    Some((
        component(&bytes[0..2])?,
        component(&bytes[2..4])?,
        component(&bytes[4..6])?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_named_and_hex_colors() {
        assert_eq!(
            AnsiStyle::parse("bold bright-blue").unwrap().codes,
            vec!["1", "94"]
        );
        assert_eq!(
            AnsiStyle::parse("#ffaa00").unwrap().codes,
            vec!["38;2;255;170;0"]
        );
        assert_eq!(AnsiStyle::parse("245").unwrap().codes, vec!["38;5;245"]);
        assert_eq!(AnsiStyle::parse("orange3").unwrap().codes, vec!["38;5;172"]);
        assert_eq!(
            AnsiStyle::parse("bold LightSkyBlue3").unwrap().codes,
            vec!["1", "38;5;109"]
        );
        assert_eq!(
            AnsiStyle::parse("light-sky-blue-3").unwrap().codes,
            vec!["38;5;109"]
        );
        assert_eq!(AnsiStyle::parse("grey93").unwrap().codes, vec!["38;5;255"]);
        assert_eq!(
            AnsiStyle::parse("bold #ffaa00").unwrap().codes,
            vec!["1", "38;2;255;170;0"]
        );
        assert_eq!(
            AnsiStyle::parse("dim 245").unwrap().codes,
            vec!["2", "38;5;245"]
        );
        assert!(AnsiStyle::parse("not-a-color").is_none());
        assert!(AnsiStyle::parse("#aéxxx").is_none());
        assert!(AnsiStyle::parse("#１２３").is_none());
    }

    #[test]
    fn heading_tokens_default_to_bold_magenta_and_dim_markers() {
        let palette = ColorPalette::default();
        assert_eq!(palette.spec(ColorToken::Heading), "bold magenta");
        assert_eq!(palette.spec(ColorToken::HeadingMarker), "dim");
        assert_eq!(
            palette.paint_stdout(ColorToken::Heading, ColorMode::On, "Title"),
            "\x1b[1;35mTitle\x1b[0m"
        );
        assert_eq!(
            palette.paint_stdout(ColorToken::HeadingMarker, ColorMode::On, "## "),
            "\x1b[2m## \x1b[0m"
        );
        assert_eq!(
            palette.paint_stdout(ColorToken::Heading, ColorMode::Off, "Title"),
            "Title"
        );
    }

    #[test]
    fn heading_tokens_accept_keys_and_aliases() {
        let palette = ColorPalette::from_entries([
            ("header".to_string(), Some("magenta".to_string())),
            ("header_marker".to_string(), Some("245".to_string())),
        ]);
        assert_eq!(palette.heading, "magenta");
        assert_eq!(palette.heading_marker, "245");

        let palette = ColorPalette::from_entries([
            ("heading".to_string(), Some("cyan".to_string())),
            ("heading_marker".to_string(), Some("bold".to_string())),
        ]);
        assert_eq!(palette.heading, "cyan");
        assert_eq!(palette.heading_marker, "bold");
    }

    #[test]
    fn loads_partial_palette_entries() {
        let palette = ColorPalette::from_entries([
            ("prompt".to_string(), Some("magenta".to_string())),
            ("separator".to_string(), Some("245".to_string())),
            ("unknown".to_string(), Some("red".to_string())),
            ("error".to_string(), Some("bogus".to_string())),
        ]);
        assert_eq!(palette.prompt, "magenta");
        assert_eq!(palette.hr, "245");
        assert_eq!(palette.error, ColorPalette::default().error);
    }

    #[test]
    fn default_separator_is_bold_and_respects_color_mode() {
        let palette = ColorPalette::default();
        assert_eq!(palette.spec(ColorToken::Hr), "bold");
        assert_eq!(
            palette.paint_stdout(ColorToken::Hr, ColorMode::On, "------"),
            "\x1b[1m------\x1b[0m"
        );
        assert_eq!(
            palette.prefix_suffix_stdout(ColorToken::Hr, ColorMode::On),
            ("\x1b[1m".to_string(), "\x1b[0m")
        );
        assert_eq!(
            palette.paint_stdout(ColorToken::Hr, ColorMode::Off, "------"),
            "------"
        );
        assert_eq!(
            palette.prefix_suffix_stdout(ColorToken::Hr, ColorMode::Off),
            (String::new(), "")
        );
    }

    #[test]
    fn custom_separator_color_is_not_replaced() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("colors.toml"), "hr = \"#1e1f1c\"\n").unwrap();
        let palette = ColorPalette::load(temp.path()).unwrap();
        assert_eq!(palette.hr, "#1e1f1c");
        assert_eq!(
            palette.paint_stdout(ColorToken::Hr, ColorMode::On, "------"),
            "\x1b[38;2;30;31;28m------\x1b[0m"
        );
    }

    #[test]
    fn built_in_separators_have_contrast_on_a_dark_reference_background() {
        fn luminance((r, g, b): (u8, u8, u8)) -> f64 {
            let linear = |channel: u8| {
                let channel = f64::from(channel) / 255.0;
                if channel <= 0.04045 {
                    channel / 12.92
                } else {
                    ((channel + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
        }

        let background = luminance((0x20, 0x20, 0x20));
        for (name, content) in PALETTE_FILES {
            let raw = toml::from_str(content).unwrap();
            let palette = ColorPalette::from_raw_entries(raw, true).unwrap();
            for (key, value) in [
                ("heading", &palette.heading),
                ("heading_marker", &palette.heading_marker),
                ("code", &palette.code),
                ("quote", &palette.quote),
                ("link", &palette.link),
            ] {
                assert!(!value.trim().is_empty(), "{name}: missing {key}");
            }
            assert_ne!(palette.heading, palette.hr, "{name}: heading matches hr");
            let heading_style = AnsiStyle::parse(&palette.heading).unwrap();
            assert!(
                !heading_style.codes.iter().any(|code| code == "2"),
                "{name}: dim heading"
            );
            if let Some(hex) = palette.heading.strip_prefix('#') {
                let foreground = luminance(parse_hex_rgb(hex).unwrap());
                let contrast =
                    (foreground.max(background) + 0.05) / (foreground.min(background) + 0.05);
                assert!(
                    contrast >= 3.0,
                    "{name}: heading contrast is {contrast:.2}:1"
                );
            }
            let style = AnsiStyle::parse(&palette.hr).unwrap();
            assert!(
                !style.codes.iter().any(|code| code == "2"),
                "{name}: dim separator"
            );
            if let Some(hex) = palette.hr.strip_prefix('#') {
                let foreground = luminance(parse_hex_rgb(hex).unwrap());
                let contrast =
                    (foreground.max(background) + 0.05) / (foreground.min(background) + 0.05);
                assert!(
                    contrast >= 3.0,
                    "{name}: separator contrast is {contrast:.2}:1"
                );
            } else if matches!(*name, "ansi-dark.toml" | "ansi-light.toml") {
                // ANSI colors depend on the terminal palette; inherit its foreground.
                assert_eq!(palette.hr, "bold", "{name}");
            }
        }
    }

    #[test]
    fn appends_new_palette_keys_to_existing_seeded_files() {
        let temp = tempfile::tempdir().unwrap();
        let palette_dir = temp.path().join("color-palettes");
        fs::create_dir_all(&palette_dir).unwrap();
        let path = palette_dir.join("monokai.toml");
        fs::write(
            &path,
            "# my comment\nthinking = \"#111111\"\nhighlight = \"#222222\"\nhr = \"#333333\"\n",
        )
        .unwrap();

        seed_palettes(temp.path());

        let updated = fs::read_to_string(&path).unwrap();
        assert!(updated.contains("# my comment"), "{updated}");
        assert!(updated.contains("thinking = \"#111111\""), "{updated}");
        assert!(updated.contains("heading = \"bold #a6e22e\""), "{updated}");
        assert!(
            updated.contains("heading_marker = \"#75715e\""),
            "{updated}"
        );
        assert!(updated.contains("code = \"#fd971f\""), "{updated}");
        assert!(updated.contains("quote = \"#75715e\""), "{updated}");
        assert!(
            updated.contains("link = \"underline #66d9ef\""),
            "{updated}"
        );
        let palette = ColorPalette::load_palette_file(&path).unwrap();
        assert_eq!(palette.thinking, "#111111");
        assert_eq!(palette.heading, "bold #a6e22e");
        assert_eq!(palette.hr, "#333333");
    }

    #[test]
    fn palette_migration_is_idempotent_and_keeps_user_values() {
        let temp = tempfile::tempdir().unwrap();
        let palette_dir = temp.path().join("color-palettes");
        fs::create_dir_all(&palette_dir).unwrap();
        let path = palette_dir.join("nord.toml");
        fs::write(&path, "heading = \"bold cyan\"\n").unwrap();

        seed_palettes(temp.path());
        let first = fs::read_to_string(&path).unwrap();
        seed_palettes(temp.path());
        let second = fs::read_to_string(&path).unwrap();

        assert_eq!(first, second);
        assert_eq!(first.matches("heading =").count(), 1);
        assert!(first.contains("heading = \"bold cyan\""), "{first}");
        assert!(first.contains("heading_marker ="), "{first}");
    }

    #[test]
    fn palette_migration_skips_files_with_sections_or_broken_toml() {
        let temp = tempfile::tempdir().unwrap();
        let palette_dir = temp.path().join("color-palettes");
        fs::create_dir_all(&palette_dir).unwrap();
        let sectioned = palette_dir.join("gruvbox.toml");
        fs::write(&sectioned, "hr = \"#333333\"\n\n[extra]\nnote = \"x\"\n").unwrap();
        let broken = palette_dir.join("dracula.toml");
        fs::write(&broken, "hr = \"#333333\"\nbroken =\n").unwrap();

        seed_palettes(temp.path());

        assert_eq!(
            fs::read_to_string(&sectioned).unwrap(),
            "hr = \"#333333\"\n\n[extra]\nnote = \"x\"\n"
        );
        assert_eq!(
            fs::read_to_string(&broken).unwrap(),
            "hr = \"#333333\"\nbroken =\n"
        );
    }

    #[test]
    fn repairs_partial_palette_seed_without_overwriting_existing_files() {
        let temp = tempfile::tempdir().unwrap();
        let palette_dir = temp.path().join("color-palettes");
        fs::create_dir_all(&palette_dir).unwrap();
        fs::write(palette_dir.join("ansi-dark.toml"), "custom = true\n").unwrap();

        seed_palettes(temp.path());

        // Existing content is preserved; only the added palette keys are appended.
        let seeded = fs::read_to_string(palette_dir.join("ansi-dark.toml")).unwrap();
        assert!(seeded.starts_with("custom = true\n"), "{seeded}");
        assert!(
            seeded.contains("heading = \"bold bright-magenta\""),
            "{seeded}"
        );
        assert!(seeded.contains("heading_marker = \"gray\""), "{seeded}");
        assert!(palette_dir.join("tokyonight.toml").is_file());
        assert_eq!(
            ColorPalette::load_palette_file(&palette_dir.join("monokai.toml"))
                .unwrap()
                .hr,
            "#a6a68c"
        );
    }

    #[test]
    fn paint_sanitizes_untrusted_terminal_controls() {
        let palette = ColorPalette::default();
        let painted = palette.paint(
            ColorToken::Assistant,
            ColorMode::Off,
            "ok\x1b]52;c;x\x07end",
        );
        assert_eq!(painted, "okend");
    }

    #[test]
    fn auto_color_uses_the_selected_stream_terminal_state() {
        assert!(color_enabled_for_terminal(ColorMode::Auto, true));
        assert!(!color_enabled_for_terminal(ColorMode::Auto, false));
        assert!(color_enabled_for_terminal(ColorMode::On, false));
        assert!(!color_enabled_for_terminal(ColorMode::Off, true));
    }

    #[test]
    fn strict_palette_loading_rejects_invalid_entries() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("bad.toml");
        fs::write(&path, "prompt = \"DeepSkyBlue1\"\nerror = \"bogus\"\n").unwrap();

        let error = ColorPalette::load_palette_file(&path).unwrap_err();
        assert!(error.to_string().contains("invalid palette"));
    }
}
