# Colors

Ferrum uses a small semantic color palette, not a full theme system. The palette colors UI chrome and interactive display: prompt, separators, assistant text, thinking text, tool headers/results, status notices, warnings/errors, and diff previews.

Tool result content stored in session context is not modified. Raw tool output is not rewritten for the model.

## Color mode

Set the global color mode in `~/.config/ferrum/config.toml`:

```toml
color = "auto"
```

Supported modes:

```text
auto|on|off
```

- `auto`: colorize independently for each output stream when that stream is a terminal
- `on`: force ANSI color output
- `off`: disable all Ferrum UI colors

Interactive command:

```text
/colors
/colors on
/colors off
/colors auto
```

`/colors` opens the color-mode picker. Supplying a mode selects it directly.

## Separator contrast

The `------` separator uses the `hr` palette entry. The default and ANSI palettes
use bold terminal foreground instead of dim or dark gray, so they follow the
terminal's light/dark color scheme. Fixed-RGB built-in palettes use separator
colors tested for at least 3:1 contrast against a dark reference background
(`#202020`); the actual contrast depends on your terminal background.

Existing `colors.toml` and saved palette files are never overwritten by a Ferrum
upgrade. To brighten an existing Monokai setup, change only this entry in
`~/.config/ferrum/colors.toml` and restart Ferrum:

```toml
hr = "#a6a68c"
```

Use `hr = "bold"` to follow the terminal's foreground instead. Custom separator
colors are honored unchanged.

## Custom palette

Create `~/.config/ferrum/colors.toml` to override any palette entry:

```toml
prompt = "DeepSkyBlue1"
hr = "SteelBlue1"
assistant = "Grey100"
thinking = "Orange3"
heading = "bold Gold1"
heading_marker = "dim"
code = "LightSkyBlue3"
quote = "Grey50"
link = "underline DeepSkyBlue1"
tool = "bold LightSkyBlue3"
tool_output = "SkyBlue1"
status = "RoyalBlue1"
highlight = "Gold1"
success = "SpringGreen1"
warning = "Orange1"
error = "OrangeRed1"

diff_added = "SpringGreen1"
diff_removed = "DeepPink1"
diff_hunk = "MediumOrchid1"
diff_meta = "Grey70"
```

Restart Ferrum after editing `colors.toml`; the palette is loaded at startup.

You can also keep reusable palettes in `~/.config/ferrum/color-palettes/*.toml` and switch interactively. Ferrum ships 24 built-in palettes and seeds each missing built-in independently without replacing existing files.

```text
/palette
/palettes
/palette catppuccin
```

### Palettes

Ferrum ships 24 built-in palettes embedded in the binary. On startup it creates
`~/.config/ferrum/color-palettes/` if needed and writes each missing built-in
independently. Users can edit, rename, or delete copies freely; existing files
are never overwritten.

```text
/palette
/palettes
/palette catppuccin
```

Seeded palette files are user-owned. When a new Ferrum version introduces palette
keys, Ferrum appends only those missing keys to existing files and leaves every
existing value, comment, and blank line untouched; files with TOML sections or
invalid content are skipped rather than rewritten.

`/palette` shows the current palette, or `default`/`custom` if it does not match
a named palette. `/palettes` opens the numbered, searchable palette picker.
`/palette <name>` validates `color-palettes/<name>.toml`, applies it to the
running session, and atomically replaces `~/.config/ferrum/colors.toml`.
`/palette default` restores Ferrum's built-in colors.

Missing entries use defaults. Unknown palette keys or invalid color values are
ignored with a warning when Ferrum starts from `colors.toml`; `/palette <name>`
rejects invalid palette files before writing them.

## Resolution order

Each token resolves in this order:

```text
1. color mode off            no ANSI at all; structure such as # markers still prints
2. colors.toml entry         the selected theme writes here, so a theme is not a separate layer
3. built-in default          missing keys fall back instead of turning color off
4. spec "default"/"none"     terminal foreground with no attributes
```

`/palette <name>` copies `color-palettes/<name>.toml` over `colors.toml`, so
after selection the theme *is* the `colors.toml` entries; there is no stacked
runtime theme to debug. Invalid values warn and are ignored in `colors.toml`,
while `/palette <name>` rejects a palette file before writing it.

Links emit OSC 8 hyperlinks when colors are enabled, so `/colors off` prints plain text. The `link` entry colors the shown URL, not the label.

Markdown inline emphasis layers SGR attributes on the surrounding palette entry:
`**bold**` adds bold, `*italic*` adds italic, and `~~strike~~` adds strikethrough,
while `` `code` `` uses the `code` entry and links use the `link` entry. Attributes
are not separate palette keys, so a theme only chooses the color.

The built-in default for `heading` is `bold magenta`, a hue the default palette
does not otherwise use, so a partial or third-party palette never silently
inherits a color that clashes with warnings or separators. Every shipped
palette defines `heading` from its own accent and `heading_marker` from its own
muted tone.

## Palette keys

```text
prompt       ferrum> prompt
hr           horizontal separator lines
assistant    assistant response text
thinking     provider-supplied thinking/reasoning text
heading      markdown heading text (/markdown auto)
heading_marker  markdown heading markers, the # characters (/markdown auto)
code         inline code spans and fenced code blocks (/markdown auto)
quote        block quote lines (/markdown auto)
link         link and image URLs (/markdown auto)
tool         tool call headers
tool_output  displayed tool output previews
status       status notices
highlight    highlighted labels and titles
success      successful result headers
warning      warnings
error        errors, failed result headers, bash/wait stderr previews

diff_added    inserted diff lines
diff_removed  removed diff lines
diff_hunk     unified diff hunk headers
diff_meta     diff metadata and side-by-side headers
```

Aliases:

```text
separator -> hr
header -> heading
header_marker -> heading_marker
code_text -> code
blockquote -> quote
url -> link
rule      -> hr
```

## Color values

Ferrum accepts standard ANSI-style names, xterm 256-color names, xterm 256-color indexes, RGB hex colors, and simple styles.

Use xterm names for most custom palettes. They are stable, familiar, and avoid inventing Ferrum-specific color names. Numeric indexes remain available when a duplicated xterm name needs an exact index.

ANSI-style names:

```text
black red green yellow blue magenta purple cyan white gray grey
```

Bright ANSI-style names:

```text
bright-black bright-red bright-green bright-yellow
bright-blue bright-magenta bright-cyan bright-white
```

Xterm 256-color names are supported using the conventional xterm 256-color table names, case-insensitively. This is the xterm table with names like `DeepSkyBlue1`, `Orange3`, `SpringGreen1`, `Grey70`, and `MediumOrchid1`; it is not the full CSS/X11 color-name set.

Spaces, dashes, and underscores are ignored, and `gray`/`grey` are equivalent, so these are equivalent:

```toml
thinking = "Orange3"
thinking = "orange3"
thinking = "orange-3"
```

Examples:

```toml
prompt = "DeepSkyBlue1"
thinking = "Orange3"
tool = "bold LightSkyBlue3"
error = "OrangeRed1"
diff_added = "SpringGreen1"
diff_removed = "DeepPink1"
diff_meta = "Grey70"
```

Some xterm names are duplicated in the 256-color table. Ferrum maps a duplicate name to the first matching xterm index; use the numeric index for exact selection. For example, `Orange3` maps to index `172`, while `172` always selects that exact xterm color.

Styles:

```text
bold
dim
italic
underline
```

Styles and colors can be combined:

```toml
tool = "bold LightSkyBlue3"
thinking = "dim Orange3"
prompt = "bold DeepSkyBlue1"
```

Other formats:

```text
#ffaa00     RGB truecolor foreground
245         xterm 256-color foreground index
172         xterm Orange3
default     no explicit color/style
normal      no explicit color/style
none        no explicit color/style
off         no explicit color/style
```

Ferrum maps these values to standard ANSI escape codes. The `colors.toml` file only selects semantic UI roles; the final appearance of ANSI/xterm colors can still depend on the terminal palette.
