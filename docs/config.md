# Configuration

Ferrum reads config from:

```text
~/.config/ferrum/config.toml
```

Ferrum stores runtime data under:

```text
~/.local/share/ferrum/sessions/
~/.local/share/ferrum/history.txt
```

Optional system prompt override:

```text
~/.config/ferrum/system.md
```

Override config directory:

```bash
export FERRUM_CONFIG_DIR=/path/to/config
```

## Performance preference

`perf_enabled = true` enables compact performance summaries by default (off if unset). Interactive `/perf on|off` saves this default and the current session's preference immediately, preserving config comments and unrelated settings. Resumed sessions prefer their own saved setting. `--perf` enables summaries for the opened session without changing the default. Timing samples are not saved. Print-mode summaries use stderr; ACP emits no terminal summaries.

## Markdown tables

`markdown = "auto"` renders assistant markdown for the terminal: GFM pipe tables (header row plus a `|---|` delimiter row) are laid out to the terminal width, ATX headings keep dimmed `#` markers with highlighted text, unordered lists get bullets, block quotes get `│` prefixes, thematic breaks become rule lines, and inline emphasis is styled (`**bold**`, `*italic*`, `` `code` ``, `~~strike~~`, `[text](url)`, `![alt](url)`, `<url>`, escapes, and HTML entities). `markdown = "off"` (default) prints assistant text verbatim.

Fenced code blocks, unmatched markers, tables that are not valid GFM, and anything the renderer does not understand stay byte for byte. Setext headings (`Title` followed by `===` or `---`), indented code blocks, tables nested inside list items, footnotes, and raw HTML are not transformed; a `---` line is always rendered as a thematic break. Links and images are emitted as OSC 8 terminal hyperlinks (both the label and the shown URL), so they are clickable in terminals that support OSC 8; the feature follows the color mode, so `/colors off` prints plain text. Print mode, piped output, and the ACP adapter always print raw markdown, and sessions always store raw markdown. Tables narrower than 24 columns, or tables whose columns cannot fit, fall back to a vertical `- column: value` layout. Interactive `/markdown auto|off` saves this default and the current session's preference immediately, preserving config comments and unrelated settings. Resumed sessions prefer their own saved setting. Print mode, piped output, and ACP keep raw markdown.


Ferrum also loads the nearest `.ferrum/config.toml` from the current working directory or one of its ancestors. A bare project `config.toml` is ignored. ACP resolves this file independently for each session from the canonical `cwd` supplied by the client.

The project file is a restrictive policy layer, not a second user configuration. It cannot select providers or models, configure authentication or endpoints, change session storage, override `system.md`, or enable external skill symlinks. Unknown keys fail loading rather than being ignored.

Precedence is:

```text
project restrictions > CLI runtime choices > restored session preferences > global config > defaults
```

CLI choices and restored session metadata remain effective only when they satisfy the project restrictions. The supported project keys are:

```toml
safety = "high"
max_tool_rounds = 8

[tools]
allow = ["read", "grep", "find", "ls"]
deny = ["bash", "wait", "write", "edit"]
readable_roots = ["."]
writable_roots = [".", "./downloads"]

[skills]
inherit_global = false
allow = ["bridge-help", "city-repair"]
deny = []

[mcp]
enabled = true
allow = ["time", "web-search"]
deny = ["chrome-devtools"]
```

Merge rules:

- `safety` may only raise the effective safety tier.
- A positive `max_tool_rounds` may only lower an existing positive limit; it replaces the unlimited value `0`.
- Tool and skill allowlists intersect broader policy; denylists are additive and win over allowlists.
- `readable_roots` and `writable_roots` must stay within corresponding global roots. When global `readable_roots` is omitted, native read tools are unrestricted until a project sets it.
- `mcp.enabled = false` cannot be re-enabled by CLI or session state. MCP allow/deny filters apply to configured and ACP client-supplied servers.
- Project files cannot define MCP server commands. Configure servers globally or supply them through a trusted ACP client.
- `skills.inherit_global = false` excludes both Ferrum-global and `~/.agents/skills` packages while retaining contained project skills.

`readable_roots` constrains Ferrum's native `read`, `ls`, `grep`, and `find` tools. Directories containing skills that remain selected after skill filtering are added as native read roots so Ferrum can load those skills. It does not sandbox `bash`, `wait`, or MCP servers; deny those capabilities when workspace-only reads are required. The same limitation applies to operating-system access available through any other executable tool.

Ferrum protects an active `.ferrum/config.toml` from native mutation and rejects directly visible shell mutations targeting it. This is defense in depth, not a host sandbox. Project policy should be managed by the operator rather than generated by the agent.

## Keys

```toml
provider = "openai-codex"
model = "gpt-5.5"
max_context_tokens = 256000
max_tool_rounds = 0
thinking = "off"
mcp_enabled = true
diff_mode = "unified"
markdown = "off"

[tools]
allow = ["read", "grep", "find", "bash", "wait"]
deny = ["write", "edit"]
writable_roots = ["."]

[providers.openai-codex]
type = "openai-codex"
base_url = "https://chatgpt.com/backend-api"
default_model = "gpt-5.5"

[providers.local-infer]
type = "openai-compatible"
base_url = "http://localhost:8192"
default_model = "qwen3.6-27b"

[providers.example-compat]
type = "openai-compatible"
base_url = "https://example.com/v1"
api_key_env = "EXAMPLE_API_KEY"
default_model = "example-model"
streaming = true
stream_usage = true

[models."gpt-5.5-small-context"]
actual_model = "gpt-5.5"
max_context_tokens = 6000

[models.example-tuned]
provider = "example-compat"
actual_model = "example-model"
max_context_tokens = 100000
supports_images = false

[[mcp.servers]]
name = "example"
command = "example-mcp-server"
args = []
env = ["PATH", "HOME"]
enabled = true
```

### system.md

Ferrum has an embedded default system prompt. If `system.md` exists in the config directory, Ferrum uses it instead. This is a full override, not an appended instruction block.

```text
~/.config/ferrum/system.md
```

Ferrum reads the file when starting a new session or resuming/switching sessions, so the latest saved version is used for future runtime context.

Supported placeholders:

```text
{{ferrum_version}}
{{provider}}
{{model}}
{{provider_model}}
{{thinking}}
{{cwd}}
{{config_dir}}
{{max_context_tokens}}
{{max_tool_rounds}}
{{mcp_enabled}}
{{diff_mode}}
{{safety}}
{{readable_roots}}
{{writable_roots}}
{{project_config}}
```

`{{max_tool_rounds}}` remains available to custom system prompts, but Ferrum's default prompt omits harness loop policy. When `max_tool_rounds = 0`, the placeholder renders as `0 (adaptive; no fixed cap; does not disable tools)`; positive limits render as their numeric value.

Unknown placeholders are left unchanged. If the file exists but cannot be read, Ferrum fails clearly.

Do not put secrets in `system.md`. A custom system prompt controls Ferrum's behavior; omitting runtime metadata or tool guidance can degrade agent behavior.

### provider

The active provider name. In normal use this should match a key under `[providers]`.

When neither config nor a CLI override selects a provider, Ferrum uses its fake demo provider but prints a setup notice with the exact `config.toml` path. An explicit fake selection, directly or through a model mapping, keeps the development provider without that onboarding notice.

Provider names like `local`, `minimax`, or `opencode-go` are just config keys. Ferrum does not hardcode vendor-specific provider aliases; define any provider preset you want in `config.toml`.

### providers

Configured providers live under `[providers.<name>]`.

The `<name>` is arbitrary user config. It can be a generic label like `local` or a vendor preset name like `minimax` if you define it in config.

Fields:

- `type`: `openai-codex`, `openai-compatible`, or `fake`
- `base_url`: provider endpoint
- `api_key_env`: optional environment variable containing the API key for `openai-compatible` providers
- `api_key`: optional inline API key for `openai-compatible` providers; mutually exclusive with `api_key_env`
- `default_model`: model selected when `/provider <name>` switches to this provider, and used at startup when top-level `model` is omitted
- `streaming`: optional OpenAI-compatible streaming toggle; defaults to `true`
- `stream_usage`: optional `stream_options.include_usage` toggle for OpenAI-compatible streaming; defaults to `true`
- `timeout_seconds`: optional OpenAI-compatible inference timeout override, an integer from 1 to 86400. Sets the wait for response headers, the idle gap between streaming chunks, and idle/total non-streaming body deadlines. When omitted, defaults remain 60s / 90s / 30s / 120s respectively. Model listing, OAuth, Codex, error-body limits, cancellation, and response-size limits are unchanged. See [slow local inference](providers.md#slow-local-inference-and-timeouts).
- `allow_insecure_http`: explicit opt-in for sending credentials to a non-loopback `http://` base URL; defaults to `false`

When both `api_key_env` and `api_key` are omitted, Ferrum sends no `Authorization` header. Inline keys are stored as plaintext in `config.toml`; environment variables are safer. Never commit or share a configuration containing an inline key, and restrict its permissions with `chmod 600 ~/.config/ferrum/config.toml`.

```toml
[providers.example-inline]
type = "openai-compatible"
base_url = "https://example.com/v1"
api_key = "replace-with-provider-key"
default_model = "example-model"
```

Authenticated provider URLs must use HTTPS unless the host is loopback or `allow_insecure_http = true` is set explicitly. Authless OpenAI-compatible endpoints may use remote HTTP, although HTTPS is still preferred.

Set `stream_usage = false` for OpenAI-compatible providers known to reject usage-in-streaming options. Otherwise Ferrum retries once without `stream_options.include_usage` when a provider rejects it, then records estimated usage if provider usage is absent.

### model

Selected Ferrum model name. This can be either a provider-specific model id or a configured model alias under `[models]`.

Examples:

```toml
model = "gpt-5.5"
model = "example-model"
model = "gpt-4.1"
model = "gpt-5.5-small-context"
```

### models

Optional model aliases live under `[models.<name>]`. Quote names that contain dots or hyphens:

```toml
[models."gpt-5.5-small-context"]
actual_model = "gpt-5.5"
max_context_tokens = 6000

[models.example-tuned]
provider = "example-compat"
actual_model = "example-model"
max_context_tokens = 100000
supports_images = false
```

Fields:

- `provider`: optional provider switch when this alias is selected
- `actual_model`: model id sent to the provider; defaults to the alias name
- `max_context_tokens`: model-specific operating context budget
- `supports_images`: set to `false` for a model that cannot accept image input; defaults to `true`

This lets each model or alias use a tuned context budget while preserving friendly names for interactive `/model` selection. The `/model` picker is scoped to the active provider: aliases with an explicit `provider` appear for that provider, while aliases without one appear only when their `actual_model` is returned by the active provider's live model query. The `/provider` picker adds a `providerless` entry when such aliases exist; selecting it opens their complete configured list. `/model <Tab>` starts with configured aliases and the current model; after the `/model` picker loads successfully it also completes bounded, command-safe single-token model ids returned by the active provider. The cache is process-local and cleared when the active provider changes.

### max_context_tokens

`max_context_tokens` is the fallback operating context budget. A model alias can override it with `[models.<name>].max_context_tokens`.

Ferrum estimates tokens as:

```text
text characters / 4
```

Default:

```toml
max_context_tokens = 256000
```

Ferrum warns as context usage rises: 75-84% every 5%, 85-91% every 3%, and 92-94% every 1%. It compacts automatically at 95%, before the configured budget is fully exhausted. `/session info` shows estimated tokens, max context tokens, and context usage percent.

### max_tool_rounds

Tool-loop safety mode.

Default:

```toml
max_tool_rounds = 0
```

`0` means adaptive loop guard: Ferrum does not stop normal long tasks at a low fixed round count. Consecutive identical calls trigger guidance at 4 calls and final synthesis at 7; consecutive tool errors trigger guidance at 5 and final synthesis at 8. A hard emergency limit of 256 tool rounds still applies.

Ferrum also detects repeated sequences of 2–16 tool calls with identical arguments and unchanged results: 2 consecutive copies trigger guidance; 3 trigger final synthesis with tools disabled. Successful native `write`/`edit` calls and deliberate `wait` calls break sequence adjacency. Changed results distinguish useful retries. Detection runs after completed tool batches and resets for each user turn; it does not block individual calls or impose file-read/search ceilings.

Model reasoning and answer streams are checked for 3 adjacent verbatim copies of an 80-character (reasoning) or 100-character (answer) minimum block, up to 2,048 characters per block. Whitespace-only repetition and fenced code are ignored; similar paragraph openings alone do not trigger detection. The detector keeps only a 6,144-character tail and also checks buffered responses.

A detected stream loop interrupts only the current model request. Partial output, reasoning signatures, and unexecuted tool calls are discarded rather than replayed or saved as completed messages. Already displayed text cannot be retracted. Ferrum allows one recovery request, then one tools-disabled final synthesis; repetition during final synthesis stops with an explicit error. User cancellation always takes priority. Interrupted requests remain in usage/performance accounting, estimated when provider usage is unavailable. These guards are independent of `/safety` and do not change execution authority.

Set a positive value to restore an explicit fixed round cap for debugging or benchmarks:

```bash
FERRUM_MAX_TOOL_ROUNDS=16 ferrum -p "finish this larger refactor"
```

### mcp_enabled

Global MCP switch.

Default:

```toml
mcp_enabled = true
```

Disable MCP for a single process:

```bash
ferrum --no-mcp -p "fix this without external MCP tools"
```

Enable all configured MCP servers explicitly:

```bash
ferrum --mcp -p "debug this browser issue"
```

Enable only selected configured MCP servers:

```bash
ferrum --mcp chrome-devtools web-search -p "debug this browser issue"
```

Interactive:

```text
/mcp
/mcp on
/mcp off
/mcp status
/mcp list
```

When MCP is off, Ferrum does not start configured MCP servers and does not expose MCP tool schemas to the model. Native tools remain available.

### tools

Tool exposure can be narrowed per process:

```bash
ferrum --tools read grep find -p "inspect this repo"
ferrum --no-tools -p "answer without tools"
```

Semantics:

```text
--tools omitted       => default available tools
--no-tools            => no tools
--tools read grep find => exactly those tools, subject to config policy
```

Config policy:

```toml
[tools]
allow = ["read", "grep", "find", "bash", "wait"]
deny = ["write", "edit"]
readable_roots = ["."]
writable_roots = ["."]
```

`allow` is optional. When present, it is the maximum allowed tool set. `deny` removes tools from the default or requested set. If `--tools` requests an unknown, denied, or not-allowed tool, Ferrum fails before the model request. `wait` is available only when `bash` is available. Include `history_search`, `history_read`, and `show_image` in `allow` if you want those model-facing tools while using an allow list. `show_image` is still exposed only during interactive turns.

`readable_roots` is optional and defaults to unrestricted native reads. When set, native `read`, `ls`, `grep`, `find`, and `show_image` paths must remain under one of its roots after symlink resolution. Selected skill directories are added as read roots. This policy does not constrain `bash`, `wait`, or MCP processes.

`writable_roots` defaults to `["."]`. Relative roots are resolved from Ferrum's working directory. At `medium`, native `write`/`edit` calls and statically recognized shell mutations must remain under a configured root after existing-ancestor and symlink resolution. `low` bypasses writable roots and grants the model the invoking user's host filesystem authority. `high` rejects native and shell mutation. Project policy can narrow global roots but cannot broaden them.

Ferrum stores the resolved tool list in session metadata for visibility and audit. Resuming or switching sessions uses the current process/config tool policy, so newly added default tools appear automatically unless `--tools`, `--no-tools`, `[tools] allow`, or `[tools] deny` limits them.

### Colors

Ferrum supports a global color mode plus a small semantic palette.

Mode in `~/.config/ferrum/config.toml`:

```toml
color = "auto"
```

Supported mode values:

```text
auto|on|off
```

Interactive:

```text
/colors
/colors on
/colors off
/colors auto
```

Semantics:
- `auto`: colorize only when stderr is a terminal
- `on`: force color output
- `off`: disable color output

Color mode is stored in session metadata and restored on resume or session switch.

Palette in `~/.config/ferrum/colors.toml`:

```toml
prompt = "cyan"
hr = "dim"
assistant = "default"
thinking = "dim"
tool = "cyan"
tool_output = "dim"
status = "dim"
highlight = "yellow"
success = "green"
warning = "yellow"
error = "red"

diff_added = "green"
diff_removed = "red"
diff_hunk = "cyan"
diff_meta = "dim"
```

Missing `colors.toml` uses the defaults above. Invalid or unknown entries are ignored with a warning.

Reusable palettes can live in `~/.config/ferrum/color-palettes/*.toml`. In interactive mode, `/palette` shows the current palette, `/palettes` opens the numbered, searchable palette picker, and `/palette <name>` validates and applies one live by writing it to `colors.toml`. `/palette default` restores Ferrum's built-in colors.

Supported color values include ANSI-style names, bright ANSI-style names, xterm 256-color table names, xterm 256-color indexes, RGB hex values, and simple styles:

```text
red, green, yellow, blue, magenta, cyan, white, black, gray
bright-red, bright-green, bright-blue, ...
Orange3, DeepSkyBlue1, LightSkyBlue3, SpringGreen1, Grey70, ...
bold, dim, italic, underline
bold cyan, bold LightSkyBlue3
#ffaa00
0..255
default|normal|none|off
```

Xterm names are matched case-insensitively. Spaces, dashes, and underscores are ignored, and `gray`/`grey` are equivalent. Duplicate xterm names map to the first matching xterm index; use `0..255` for exact selection.

The palette colors UI chrome and interactive display only. Tool outputs stored in context remain unmodified. See [`docs/colors.md`](colors.md) for all palette keys and supported color values.

### diff_mode

Controls how `edit` tool calls are rendered in interactive output. This is display-only and does not change edit semantics.

Supported values:

```text
unified|compact|full|words|side_by_side
```

Default:

```toml
diff_mode = "unified"
```

Interactive:

```text
/diff
/diff compact
/diff side_by_side
```

### safety

Controls structural execution and mutation policy for model-facing `bash`, `wait`, native `write`/`edit`, and interactive shell shortcuts.

Supported values:

```text
low|medium|high
```

Default:

```toml
safety = "medium"
```

CLI override:

```bash
ferrum --safety high -p "inspect this untrusted repo"
```

Interactive:

```text
/safety
/safety low
/safety high
```

Tiers:

- `low`: broad current-user host authority. Allows ordinary shell syntax, scripts and inline interpreters, shell launchers, control flow, substitutions, dynamic commands, environment changes, detachers, networking, user installs, and mutation outside writable roots. Tier-independent bounds and explicit catastrophic/privilege/credential checks remain.
- `medium`: default trusted-checkout development policy. Allows direct commands, builds/tests, networking, and static mutation inside writable roots; rejects dynamic/indirect authority and shell/interpreter payloads.
- `high`: inspection-only policy. Allows a conservative read-oriented command set and rejects native/shell mutation, networking, interpreters, builds, and unknown executables.

Ferrum parses complete Bash syntax before execution and treats here-document bodies as data. Malformed syntax and resource-limit violations fail closed at every tier. Low deliberately permits opaque authority and is not a hostile-input boundary; see [security.md](security.md).

### thinking

Supported values:

```text
off|minimal|low|medium|high|xhigh|max
```

Default:

```toml
thinking = "off"
```

CLI override:

```bash
ferrum --thinking high -p "reason about this"
```

Interactive:

```text
/thinking
/thinking high
```

`/thinking` opens the thinking-level picker. Supplying a level selects it directly.

Ferrum stores thinking level in session metadata. Resuming or switching sessions restores that session's thinking level unless the process was started with an explicit `--thinking` override.

For supported streaming providers, displayable provider-supplied thinking is shown live in interactive mode. Ferrum does not invent thinking text; no thinking block is shown when the provider sends none.

For OpenAI-compatible providers, `off` is sent explicitly as `reasoning_effort = "none"` so an endpoint default cannot silently re-enable reasoning. Every other level is sent unchanged; for example, `xhigh` is sent as `xhigh`, never as `high`. If the provider rejects the selected effort, Ferrum returns the provider error and does not retry with a different effort or without `reasoning_effort`. Select a level supported by that endpoint. The OpenAI Codex adapter has its own explicit wire mapping: `off` omits reasoning, `minimal` sends `low`, and the remaining levels are sent unchanged.

## Skills

By default, symlinked skills in global roots must remain inside their declared root. To explicitly permit global skill links to resolve elsewhere:

```toml
[skills]
allow_external_global_symlinks = true
```

The default is `false`. Project-controlled skill links can never escape their project skill root, regardless of this setting or the selected safety tier. See [skills.md](skills.md).

## MCP servers

Ferrum supports MCP stdio servers configured in TOML:

```toml
[[mcp.servers]]
name = "filesystem"
command = "npx"
args = ["-y", "@modelcontextprotocol/server-filesystem", "/home/ominiverdi/github"]
env = ["PATH", "HOME"]
enabled = true
```

Each MCP child starts with a filtered baseline containing common process and
desktop-session variables such as `PATH`, `HOME`, locale variables, XDG paths,
and display/session-bus addresses. The optional `env` array adds explicit
variable names copied from Ferrum's environment. Provider keys, OAuth tokens,
SSH agent sockets, and unrelated ambient credentials are not inherited unless
named here.

Only stdio MCP is supported initially. HTTP/SSE MCP is not implemented.

Discovered MCP tools are exposed with namespaced names:

```text
mcp__filesystem__read_file
```

## Environment variables

Core:

```text
FERRUM_CONFIG_DIR
FERRUM_OFFLINE
FERRUM_CODEX_CLIENT_VERSION
FERRUM_MAX_TOOL_ROUNDS
```

Development/testing:

```text
FERRUM_FAKE_SCRIPT
FERRUM_METRICS
```

`FERRUM_FAKE_SCRIPT` is only used with the fake provider for deterministic local harness tests. Current scripts: `repeat_read`, `missing_read`, `mixed_write_read`, `edit_preview`, `show_image`, and `history_search_read`.

`FERRUM_METRICS=1` prints developer-oriented per-request model/tool metrics to stderr, including message bytes, tool schema bytes, estimated payload tokens, model latency, tool latency, and result bytes. For OpenAI-compatible requests it also reports the normalized leading-system, tool, and message segment sizes and per-process keyed digests, plus the first segment that differs from the preceding request. Prompt, schema, image, and credential content is never printed; the keyed digests are comparable only within the current process. Compaction is labeled as an expected prefix reset. Model-end lines report both `response_tool_calls` for that individual provider response and cumulative `turn_tool_calls`, so a final text-only response does not hide tool calls made by earlier requests in the same turn. For compact user-facing TTFT, throughput, and provider-reported cache-hit reporting, use `--perf` or interactive `/perf [on|off]` instead.

OpenAI-compatible providers read API keys from the environment variable named by `api_key_env`.

Example:

```toml
[providers.example]
type = "openai-compatible"
base_url = "https://example.com/v1"
api_key_env = "EXAMPLE_API_KEY"
default_model = "example-model"
```

```bash
export EXAMPLE_API_KEY=...
```

Legacy shorthand provider names still resolve without a `[providers]` entry:

```text
openai, openai-compatible   OPENAI_API_KEY, OPENAI_BASE_URL
openai-codex                OPENAI_CODEX_BASE_URL
fake                        built-in fake provider, no credentials
```
