% FERRUM(1) Ferrum User Manual
% ominiverdi
% 2026-06-05

# NAME

ferrum - small Rust-native coding agent for Linux

# SYNOPSIS

**ferrum** [OPTIONS]

**ferrum** **-p** PROMPT [OPTIONS]

**ferrum** **--resume** [REF] [OPTIONS]

**ferrum** **--continue** [OPTIONS]

**ferrum** **--session** REF [OPTIONS]

**ferrum** **acp**

**ferrum** **login** {openai,openai-codex}

# DESCRIPTION

Ferrum is a Linux-native coding agent. It provides interactive and one-shot
prompt modes, local file and guarded shell tools, model-facing session history lookup,
image input, JSONL sessions,
AGENTS.md context loading, configurable providers, OpenAI Codex / ChatGPT OAuth,
OpenAI-compatible providers, Agent Skills-style instructions, and a minimal MCP
stdio bridge.

Ferrum stores sessions as JSONL files and restores context from previous
sessions when requested. It is provider-neutral: providers translate messages to
remote or local model APIs, while Ferrum owns tools, sessions, context loading,
and the agent loop.

# MODES

**Interactive mode**

: Run **ferrum** without **-p** to start an interactive session.

**Print mode**

: Use **-p**, **--print** to run one prompt and print the answer.

**ACP stdio mode**

: Use **ferrum acp** to run the bounded official ACP v1 newline-delimited
JSON-RPC stdio baseline. stdout remains protocol-only. See **docs/acp.md** for
supported methods and current interoperability limits.

**Resume mode**

: Use **--resume** to resume the latest interactive session for the current directory. If no resumable tagged interactive session exists, Ferrum resumes and promotes the newest legacy session. If no matching session exists, Ferrum starts a new session.

**Print-mode named session mode**

: Use **--session** REF with **-p** to resume or create a named print-mode
session. If REF is a valid session id and no matching session exists, Ferrum
creates **REF.jsonl** in the session data directory.

**Interactive explicit session mode**

: Use **--session** REF or **--resume** REF in interactive mode to open an
existing session by JSONL path or id prefix. Opening a print, ACP, or legacy
session this way marks it interactive.

**Continue mode**

: Use **--continue** as an alias for continuing the latest interactive session for the current directory.

# TERMINAL COMPLETION TITLE

Interactive Ferrum displays `Ferrum: <title>` as the terminal title. When an
interactive turn finishes, the title becomes `* Ferrum: <title>`. At the next
prompt, the first printable character or pasted text clears the `*`;
modifier-only keys, Ctrl/Alt shortcuts, navigation keys, deletion keys, and
focus changes do not.

This applies to successful turns, handled errors, cancellation, skills, and
model-bound **!** commands. Starting another turn also restores the unmarked
title. The marker is interactive-only, display-only, and is never saved in
session metadata. Non-interactive turns do not emit the completion marker.

# OPTIONS

**-p**, **--print** [PROMPT]
: Run a single prompt and print the answer. If PROMPT is omitted, Ferrum reads
it from stdin. If stdin is piped with a PROMPT, Ferrum appends stdin to the
prompt.

**--provider** PROVIDER
: Override the provider configured in config.toml.

**--model** MODEL
: Override the model configured in config.toml.

**--thinking** LEVEL
: Override thinking level. Supported values are **off**, **minimal**, **low**,
**medium**, **high**, **xhigh**, and **max**.

**--safety** LEVEL
: Override tool execution safety level for this process. Supported values are **low**,
**medium**, and **high**.

**--title** TITLE
: Set the session title.

**--perf**
: Enable compact model-performance summaries on stderr after each completed turn, and save that preference in the opened session. Omitting the flag preserves a saved setting. This keeps print-mode stdout pipe-safe.

**--image** PATH
: Attach a local image file. Repeatable. Supported formats are png, jpg, jpeg,
and webp. Images are decoded under bounded validation; per-turn and retained-session count and byte limits apply.

**--mcp** [SERVER ...]
: Enable configured MCP servers for this process. If server names are provided,
only those servers are enabled.

**--no-mcp**
: Disable MCP servers for this process.

**--no-tools**
: Disable all tools for this process.

**--tools** TOOL ...
: Expose only the listed tools to the model.

**Security and safety**
: Ferrum runs tools with the local user's permissions and is not a sandbox. Untrusted terminal text is sanitized, and native context/search/image operations have explicit resource boundaries. See **docs/security.md** and **docs/resource-boundaries.md** for threat-model notes, shell policy, MCP caveats, and higher-risk workflow guidance.

# MODEL TOOLS

Ferrum's default native tool set includes:

**read**, **write**, **edit**, **bash**, **wait**, **grep**, **find**, **ls**,
**history_search**, **history_read**, and interactive **show_image**.

The `bash` and `wait` tools parse complete Bash syntax and apply a tiered execution policy. **Low** grants broad current-user shell authority and bypasses writable roots. The default **medium** tier supports direct trusted-checkout development, rejects dynamic/indirect authority and shell/interpreter payloads, and limits native and recognized shell mutations to `[tools].writable_roots`. **High** is inspection-only and rejects native/shell mutation, networking, interpreters, builds, and unknown executables. Tier-independent resource, cancellation, catastrophic-operation, privilege, protected-credential, target-identity, and atomic-replacement checks remain. Native `read`, `grep`, `find`, and `ls` enforce bounded line/result/traversal behavior, with cancellation and deadlines for searches. Use **--safety low|medium|high** at startup or **/safety low|medium|high** interactively. This policy is not a sandbox.

MCP tool names are namespaced and sanitized as **mcp__SERVER__TOOL**. Ferrum rejects sanitized-name collisions, accepts newline-delimited JSON or **Content-Length** framed inbound MCP messages, rejects oversized incoming frames before allocation, and bounds model-visible MCP metadata.

The history tools are model-facing only. They search or read the current session
JSONL, including entries archived before compaction, and return rendered text
with JSONL line numbers. The interactive `show_image` tool displays a validated
local image in the user's terminal without attaching image bytes to model
context or session history. There are no slash commands for these tools.

**--resume** [REF]
: Resume the latest interactive session for the current directory, or resume a specific session by JSONL path or id prefix.

**--continue**
: Continue the latest interactive session for the current directory.

**--session** REF
: In print mode, resume or create a named session. In interactive mode, open an
existing session by JSONL path or id prefix. Valid named session ids use 1-80
characters from A-Z, a-z, 0-9, '.', '_', or '-', and must not start with '.'.

**-h**, **--help**
: Print command help.

**-V**, **--version**
: Print version.

# INTERACTIVE COMMANDS

Ferrum interactive mode supports slash commands and shell shortcuts.

Input beginning with `/` in column zero is reserved for Ferrum. Unknown slash commands are rejected locally and are not sent to the model. Prefix slash-leading text with a space to send it as a model prompt; Ferrum removes the escape whitespace.

Pickers open an in-place menu: Up/Down move the highlight, Enter selects it, typing a number on its own selects that displayed item, typing any other text filters labels and descriptions, and Esc returns to the prompt without changing anything.

Common slash commands:

**/help**
: Show interactive help.

**/version**
: Show Ferrum version.

**/session**
: Open the numbered, searchable interactive-session picker. Up/Down move the highlight and Enter opens it; press Esc to return to the prompt without switching.

**/session all**
: Include print, ACP, and legacy sessions. Selecting one marks it interactive.

**/session new** [TITLE...]
: Start a new session and optionally set its title before switching.

**/session delete**
: Open an interactive session deletion picker.

**/session info**
: Show detailed current-session information, including reset boundaries.

**/session reset**
: Archive prior conversation behind a durable reset boundary while preserving session identity and metadata. The next request has no prior-conversation tokens; immutable context remains and provider-side caches are not deleted.

**/clear**
: Short alias for **/session reset**, with identical durable reset behavior.

**/rewind**
: Pick a stored user prompt and rewind the conversation to the state just before it, restoring the prompt in the input line for editing and resending. Earlier entries stay in the session file, and rewinding can reach prompts from before a compaction or reset. Files, git state, and tool side effects are not reverted.

**/new** [TITLE...]
: Start a new session and optionally set its title. This is the short alias for **/session new**.

**/title** TEXT
: Set session title.

**/goal** [TEXT|clear]
: Show, replace, or clear the bounded session goal note. The note persists with the session and does not trigger model work.

**/model** \[NAME\]
: Without NAME, fetch models known to the active provider, cache them for Tab completion, and open the numbered, searchable model picker. With NAME, switch directly.

**/login** {openai,openai-codex}
: Run the OpenAI Codex / ChatGPT OAuth flow from the interactive session.

**/provider** \[NAME\]
: Without NAME, open the numbered, searchable provider picker. With NAME, switch directly. If configured model aliases omit **provider**, the **providerless** entry opens those aliases.

**/mcp** on|off|status|list
: Manage MCP server availability for the current session.

**/thinking** [LEVEL]
: Open the thinking-level picker, or set the level directly.

**/safety** [LEVEL]
: Open the safety-level picker, or set the level directly.

**/diff** [MODE]
: Open the diff-mode picker, or set the mode directly.

**/markdown** [auto|off]
: Render markdown for the terminal (**auto**) or print assistant text verbatim (**off**, the default). GFM pipe tables are laid out to the terminal width, ATX headings keep dimmed **#** markers with highlighted text, unordered lists get bullets, block quotes get **|** prefixes, thematic breaks become rule lines, and inline emphasis is styled: **bold**, *italic*, `code`, strikethrough, links, images, escapes, and HTML entities. Fenced code blocks, unmatched markers, invalid tables, and unknown constructs stay byte for byte, and the session keeps raw markdown. Links and images are emitted as OSC 8 terminal hyperlinks (label and shown URL), so they are clickable where OSC 8 is supported; disabling colors with **/colors off** prints plain text. Headings use the **heading**/**heading_marker** palette entries, inline code uses **code**, quotes use **quote**, and links use **link**. Print mode, piped output, and ACP stay verbatim. Tables that do not fit fall back to a vertical `- column: value` layout. The setting is saved for the current session and as the default for new sessions.

**/colors** [MODE]
: Open the color-mode picker, or set the mode directly.

**/palette** \[NAME\]
: Show the current palette, or validate, apply, and persist a palette to **~/.config/ferrum/colors.toml**. Use **default** to restore Ferrum's built-in colors.

**/palettes**
: Open the numbered, searchable palette picker using **~/.config/ferrum/color-palettes/**.

**/usage** [day|week|month]
: Show token usage summary.

**/hosts** [price|cache|latency|throughput|uptime|ctx|out]
: List the upstream hosts serving the current model on providers that support host listings (OpenRouter), sorted by the given key, and open a picker. Empty values sort last; when the key has no data, price order is used and a notice is printed. Selecting a host pins it for the current session through the provider routing `only` field; selecting the pinned host unpins it. It prints the host detail block after selection. Hosts without tool support are marked no-tools and cannot be pinned. Providers that do not support host listing show the single-host details instead. Session pins are saved in the session and cleared when you switch providers. Configure persistent routing preferences in `[providers.<name>]` with `routing = { ... }`.

**/perf** [on|off]
: Show model performance for the last completed turn, or toggle automatic summaries and save the setting in the current session and user-config default for fresh sessions. Resume and session switching prefer the session's saved setting; `/new` inherits the current setting. Timing samples remain process-local. Compact TTFT and t/s triplets are low/average/high across measured completed requests; a single measured request shows one value. TTFT includes the first non-empty reasoning, text, or tool-call activity; its average is arithmetic. Each rate covers first output to request completion; average t/s is generation-time weighted. `tot` sums output tokens across recorded requests, including thinking and tool calls; provider totals are not counted twice. Interrupted requests contribute to `tot` but not to completed-request timing statistics. Provider-reported cached input is shown as a weighted `cached/input` percentage; missing cache data is not estimated. Unavailable timings are `n/a`; estimated token counts and rates use `~`. `ctx` shows current context tokens over the configured window after the turn, using the same boundary-aware accounting as `/session info`; local estimates are marked with `~` and detailed output names the accounting source. The compact line ends with `provider:model` for the provider id sent upstream, so a copied line identifies the source. Detailed output includes measured counts and per-request values.

**/skills**
: List discovered skills.

**/skill** NAME [ARGS]
: Load a skill.

**/skill:**NAME [ARGS]
: Load a skill.

**/**SKILL-NAME [ARGS]
: Load a skill by name. Built-in commands take priority, so a skill named like
  a command must use **/skill:**NAME.


**/image** PATH
: Attach an image.

**/image-paste**
: Attach an image from the clipboard.

**/paste-image**
: Attach an image from the clipboard.

**/compact**
: Ask the model to compact session context.

**/quit**, **/exit**
: Exit Ferrum.

Shell shortcuts:

**!**COMMAND
: Run a shell command and send its output to the model.

**!!**COMMAND
: Run a shell command and show the output only to the user.

Prefix either command body with **--timeout-seconds=**N to select a foreground timeout from 1 through 600 seconds. The default is 120 seconds.

# CONFIGURATION

Ferrum reads configuration from:

**$XDG_CONFIG_HOME/ferrum/config.toml**

or, if XDG_CONFIG_HOME is unset:

**~/.config/ferrum/config.toml**

The nearest ancestor **.ferrum/config.toml** may add restrictive project policy for safety, tool exposure, native readable/writable roots, skills, MCP selection, and tool-round limits. It cannot configure providers, models, authentication, endpoints, or MCP executable definitions. ACP resolves this project policy separately from each session working directory.

A minimal OpenAI-compatible provider configuration looks like:

```toml
provider = "local"
model = "local-model"

[providers.local]
type = "openai-compatible"
base_url = "http://localhost:8080"
default_model = "local-model"
```

Providers that require keys should prefer environment variables:

```toml
[providers.example]
type = "openai-compatible"
base_url = "https://api.example.com/v1"
api_key_env = "EXAMPLE_API_KEY"
default_model = "example-model"
```

Alternatively, set `api_key = "..."`. The two key fields are mutually
exclusive. Inline keys are plaintext in **config.toml**; never commit or share
that file, and restrict it with `chmod 600 ~/.config/ferrum/config.toml`.

Ferrum supports a small semantic UI color palette. Set the color mode in
**config.toml**:

```toml
color = "auto"
```

Supported modes are **auto**, **on**, and **off**. Override palette entries in
**~/.config/ferrum/colors.toml**:

```toml
prompt = "DeepSkyBlue1"
tool = "bold LightSkyBlue3"
error = "OrangeRed1"
diff_added = "SpringGreen1"
diff_removed = "DeepPink1"
```

Supported color values include ANSI-style names such as **red**, **green**, and
**cyan**, bright names such as **bright-red**, xterm 256-color table names such
as **Orange3** and **DeepSkyBlue1**, styles such as **bold** and **dim**, RGB
hex values such as **#ffaa00**, and xterm 256-color indexes such as **245**.
Xterm names are matched case-insensitively. Spaces, dashes, and underscores are
ignored, and **gray**/**grey** are equivalent. Duplicate xterm names map to the
first matching xterm index; use numeric indexes for exact selection. Reusable
palettes can live in **~/.config/ferrum/color-palettes/\*.toml**; **/palette**
shows the current palette, **/palettes** opens the palette picker, and
**/palette NAME** validates and applies one live. **/palette default** restores
Ferrum's built-in colors. See **docs/colors.md** for all palette keys and color
values.

# FILES

**~/.config/ferrum/config.toml**
: User configuration.

**~/.config/ferrum/colors.toml**
: Optional semantic UI color palette.

**~/.config/ferrum/color-palettes/\*.toml**
: Optional reusable UI palettes selectable with **/palette** and **/palettes**.

**~/.local/share/ferrum/sessions/**
: JSONL session store, unless data directory is overridden by XDG variables.

**AGENTS.md**
: Project and user instruction files loaded from the current directory tree and
configuration directory.

# INSTALLATION

## Release binary

Release binaries support Linux on x86_64 and 64-bit ARM. Download the matching tarball from Codeberg, verify it, and install the binary and man page:

```sh
case "$(uname -m)" in
  x86_64) target=x86_64-unknown-linux-gnu ;;
  aarch64|arm64) target=aarch64-unknown-linux-gnu ;;
  *) echo "unsupported architecture: $(uname -m)" >&2; exit 1 ;;
esac
archive="ferrum-v0.7.17-${target}.tar.gz"
curl -LO "https://codeberg.org/ominiverdi/ferrum/releases/download/v0.7.17/${archive}"
curl -LO "https://codeberg.org/ominiverdi/ferrum/releases/download/v0.7.17/${archive}.sha256"
sha256sum -c "${archive}.sha256"
tar xzf "$archive"
sudo install -Dm755 "${archive%.tar.gz}/ferrum" /usr/local/bin/ferrum
sudo install -Dm644 "${archive%.tar.gz}/docs/ferrum.1" /usr/local/share/man/man1/ferrum.1
sudo mandb 2>/dev/null || true
ferrum --help
man ferrum
```

## From source

Install with Cargo:

```sh
git clone https://codeberg.org/ominiverdi/ferrum.git
cd ferrum
cargo install --locked --path .
ferrum --help
```

## System-wide man page

If a release tarball was extracted, the main install command above installs the included man page. From a source checkout, install **docs/ferrum.1** with:

```sh
sudo install -Dm644 docs/ferrum.1 /usr/local/share/man/man1/ferrum.1
sudo mandb 2>/dev/null || true
man ferrum
```

If only **docs/ferrum.1.md** is present, generate the man page with pandoc:

```sh
pandoc -s -t man docs/ferrum.1.md -o docs/ferrum.1
```

# EXAMPLES

Run a one-shot prompt:

```sh
ferrum -p "summarize this repo"
```

Pipe input into a prompt:

```sh
cat src/main.rs | ferrum -p "review this file"
```

Use a local OpenAI-compatible provider:

```sh
ferrum --provider local -p "say hello"
```

Resume the latest interactive session for the current directory:

```sh
ferrum --resume
```

Attach an image:

```sh
ferrum --image ./screenshot.png -p "describe this image"
```

Limit tool exposure:

```sh
ferrum --tools read grep find -p "inspect this repo"
ferrum --no-tools -p "answer without tools"
```

# SEE ALSO

**cargo**(1), **git**(1), **pandoc**(1)

Project repository: https://codeberg.org/ominiverdi/ferrum
