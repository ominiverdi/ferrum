# Ferrum

Ferrum is a small Rust-native coding agent for Linux with interactive and print modes.

It provides local file and shell tools, image input, JSONL sessions, AGENTS.md context loading, configurable OpenAI-compatible providers, ChatGPT/Codex OAuth, Agent Skills, and an MCP stdio bridge.

Ferrum is inspired by Pi's agent-harness ideas, but it is a separate Rust project. It does not aim to support Pi extensions, packages, themes, or SDK compatibility.

Status: active beta. Ready for day-to-day Linux coding work, still evolving.

Primary repository and binary releases: https://codeberg.org/ominiverdi/ferrum

GitHub mirror and backup binary releases: https://github.com/ominiverdi/ferrum

## Features

- Linux-native CLI
- Print mode and interactive mode with live streamed responses
- JSONL sessions with resume
- AGENTS.md context loading
- Configurable context budget and thinking level
- Provider-supplied thinking display for supported models
- Image input with optional terminal previews
- Agent Skills-style instruction packages
- MCP stdio tool bridge
- OpenAI Codex / ChatGPT OAuth provider
- OpenAI-compatible providers for remote APIs and local servers
- Config-backed provider registry
- Live model listing for supported providers
- Built-in tools: `read`, writable-root-bound `write`/`edit`, structurally parsed tiered `bash`/`wait`, `grep`, `find`, `ls`
- Model-facing session history tools: `history_search`, `history_read`
- Interactive agent image display tool: `show_image`
- Tool exposure control with `--tools` and config allow/deny lists
- Semantic UI color palette with `~/.config/ferrum/colors.toml` and `/colors auto|on|off`
- Interactive completion and hints for slash commands, selected command arguments, `/image` paths, and `/skill:` names

## Install

### Linux binary

Release binaries support Linux on x86_64 and 64-bit ARM. Download the matching asset from Codeberg:

```bash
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

Debian and RPM packages for both architectures are also available on the release page. Their architecture names are `amd64`/`arm64` for Debian and `x86_64`/`aarch64` for RPM.

### From source

Install with Cargo:

```bash
git clone https://codeberg.org/ominiverdi/ferrum.git
cd ferrum
cargo install --locked --path .
ferrum --help
```

Install the local man page from a source checkout:

```bash
sudo install -Dm644 docs/ferrum.1 /usr/local/share/man/man1/ferrum.1
mandb 2>/dev/null || true
man ferrum
```

## Quick start

Run a one-shot prompt:

```bash
ferrum -p "summarize this repo"
```

Pipe input as the prompt:

```bash
echo "summarize this repo" | ferrum -p
```

Pipe input plus extra instruction:

```bash
cat src/main.rs | ferrum -p "review this file"
```

Attach an image:

```bash
ferrum --image ./screenshot.png -p "describe this image"
```

Limit exposed tools:

```bash
ferrum --tools read grep find -p "inspect this repo"
ferrum --no-tools -p "answer without tools"
```

Start an interactive session:

```bash
ferrum
```

Start the bounded official ACP v1 stdio baseline:

```bash
ferrum acp
```

See [`docs/acp.md`](docs/acp.md) for supported methods and current interoperability limits.

Resume the latest interactive session:

```bash
ferrum --resume
ferrum --continue
```

New sessions record whether they were created by interactive, print, or ACP mode. Bare resume ignores print and ACP sessions. If no resumable tagged interactive session exists after upgrading, Ferrum resumes the newest legacy session and marks it interactive.

Use a named print-mode session for recurring jobs that need prior context:

```bash
ferrum --session port-audit --tools bash -p "compare current open ports with prior observations"
```

`--session NAME -p ...` creates `NAME.jsonl` on first use and resumes it on later runs. In interactive mode, `--session REF` opens an existing session by JSONL path or id prefix. See [`docs/sessions.md`](docs/sessions.md).

## Terminal completion title

Interactive Ferrum displays `Ferrum: <title>` as the terminal title. When an interactive turn finishes, the title becomes `* Ferrum: <title>`. At the next prompt, the first printable character or pasted text clears the `*`; modifier-only keys, Ctrl/Alt shortcuts, navigation keys, deletion keys, and focus changes do not.

This applies to successful turns, handled errors, cancellation, skills, and model-bound `!` commands. Starting another turn also restores the unmarked title. The marker is interactive-only, display-only, and is never saved in session metadata. Non-interactive turns do not emit the completion marker.

## Minimal config

Ferrum reads user configuration from `~/.config/ferrum/config.toml`. This is an example starting point; adjust the provider, model, and context budget for your account and backend. A project may add a restrictive `.ferrum/config.toml` for tool, root, skill, MCP, safety, and turn-limit policy; it cannot change providers or authentication. See [`docs/config.md`](docs/config.md).

An optional system prompt override can live at `~/.config/ferrum/system.md`.

```toml
provider = "openai-codex"
model = "gpt-5.5"
thinking = "off"
safety = "medium"
max_context_tokens = 256000

[tools]
allow = ["read", "grep", "find", "bash", "wait"]
deny = ["write", "edit"]
writable_roots = ["."]

[providers.openai-codex]
type = "openai-codex"
base_url = "https://chatgpt.com/backend-api"
default_model = "gpt-5.5"

[providers.example-openai-compatible]
type = "openai-compatible"
base_url = "https://example.com/v1"
api_key_env = "EXAMPLE_API_KEY"
default_model = "example-model"

[models."gpt-5.5-small-context"]
actual_model = "gpt-5.5"
max_context_tokens = 6000
```

OpenAI-compatible providers may use `api_key = "..."` instead of `api_key_env`, but the two fields are mutually exclusive. Inline keys are plaintext in `config.toml`; environment variables are safer. Never commit or share a configuration containing an inline key, and restrict its permissions with `chmod 600 ~/.config/ferrum/config.toml`.

Login for ChatGPT/Codex OAuth:

```bash
ferrum login openai
```

`ferrum login --help` lists accepted provider spellings; `openai-codex` is an alias. When no provider is configured, login fetches the account's available models, asks for a default, writes the `openai-codex` selection to `config.toml`, and switches an active interactive session immediately. Use `--model <MODEL>` when login has no terminal, or `--auth-only` to save credentials without changing provider configuration. An explicitly selected provider is never overwritten.

Before login or when setup is intentionally skipped, Ferrum says explicitly that it is using the fake demo provider instead of silently presenting fake output as a normal backend.

OpenAI-compatible providers use environment-backed keys. Do not put secret values in `config.toml`.

## Colors

Ferrum supports a small semantic UI color palette. Use `color = "auto"` in `config.toml` to colorize only on terminals, and override palette entries in `~/.config/ferrum/colors.toml`:

```toml
prompt = "DeepSkyBlue1"
tool = "bold LightSkyBlue3"
error = "OrangeRed1"
diff_added = "SpringGreen1"
diff_removed = "DeepPink1"
```

See [`docs/colors.md`](docs/colors.md) for all palette keys and supported color values. Ferrum accepts xterm 256-color table names such as `DeepSkyBlue1`, `Orange3`, and `SpringGreen1`.

Reusable palettes can live in `~/.config/ferrum/color-palettes/*.toml`. Ferrum ships 24 built-in palettes and seeds missing built-ins without replacing existing files. In interactive mode, `/palette` shows the current palette, `/palettes` opens the numbered, searchable palette picker, and `/palette <name>` validates and applies one live. `/palette default` restores Ferrum's built-in colors.

## System prompt override

Ferrum has an embedded default system prompt. To fully override it, create:

```text
~/.config/ferrum/system.md
```

Ferrum reads this file when starting or resuming a session. If the file is absent, the embedded default is used.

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
```

`{{max_tool_rounds}}` remains available to custom system prompts. Ferrum's default prompt leaves harness loop policy out of model context.

Do not put secrets in `system.md`. If you override the prompt, keep any runtime metadata and tool guidance you want Ferrum to preserve.

In active interactive turns, `Esc` aborts the current model/tool turn and returns to the prompt. `Ctrl-C` also aborts foreground tool execution such as `wait`.

## Interactive commands

```text
/help
/version
/session
/session all
/session new [title...]
/session delete
/session info
/session reset
/clear
/rewind
/title [text]
/goal [text|clear]
/new [title...]
/model [name]
/login <provider>
/usage [day|week|month]
/hosts [price|cache|latency|throughput|uptime|ctx|out]
/perf [on|off]
/provider [name]
/mcp [on|off|status|list]
/thinking [off|minimal|low|medium|high|xhigh|max]
/safety [low|medium|high]
/diff [unified|compact|full|words|side_by_side]
/markdown [auto|off]
/colors [auto|on|off]
/palette [name]
/palettes
/image <path>
/paste-image
/skills
/skill <name> [args]
/skill:<name> [args]
/<skill-name> [args]
/compact
/quit
/exit
```

`/session` shows interactive sessions; `/session all` includes print, ACP, and legacy sessions; `/session delete` opens the deletion picker; and `/session info` shows detailed current-session diagnostics. `/new` and `/session new` both start a fresh session; `/new <title>` and `/session new <title>` create and title it in one command. `/session reset` archives the current conversation behind a durable JSONL boundary while preserving the same session identity, title, goal, and preferences; `/clear` is its short alias. The next request has zero prior-conversation tokens, although immutable system/tool context remains and provider-side caches are not deleted. `/rewind` opens a picker of the user prompts stored in the session file, rewinds the conversation to the state just before the selected prompt, and restores that prompt in the input line so it can be edited and resent. Older entries stay in the session file, and rewinding can reach prompts from before a compaction or reset. Files, git state, and tool side effects are not reverted. Selecting a non-interactive or legacy session marks it interactive. `/model`, `/provider`, and `/palettes` open numbered, searchable pickers. When configured model aliases omit `provider`, `/provider` includes a `providerless` entry that opens those aliases. `/thinking`, `/safety`, `/diff`, and `/colors` also open pickers when used without an argument. Use Up/Down to move the highlight and Enter to select it. Typing a displayed number on its own selects that item without filtering, while any other text filters labels and descriptions live; press Esc to return to the prompt without changing state. Explicit arguments such as `/model gpt-5` remain available for direct selection.

`/goal` shows one session-scoped note, `/goal <text>` replaces it, and `/goal clear` removes it. The note is limited to 4096 bytes, persists with the session, and does not trigger model work.

`/perf` shows timing and throughput for each completed model request in the last turn. `/perf on|off` toggles a compact summary after each completed turn, and `--perf` enables summaries at startup. Print-mode summaries go to stderr so stdout remains pipe-safe. TTFT and throughput are `n/a` for non-streaming providers; estimated token counts and rates use a `~` prefix. The compact line ends with the `provider:model` that produced the numbers, using the provider id sent upstream. Performance data is process-local and is not written to session history.

Installed skills also run from their own slash name (`/pdf-tools extract file.pdf`); built-in commands keep priority, so a skill whose name matches a command needs the `/skill:<name>` form and `/skills` marks the clash.

Interactive mode also supports command completion and hints via Tab for slash commands, installed skill names, selected command arguments, `/palette`, `/skill:`, and `/image` paths. After the `/model` picker loads successfully, its provider model ids are available to `/model <Tab>` completion until the active provider changes.

Input beginning with `/` in column zero is always handled by Ferrum. Unknown slash commands are rejected locally instead of being sent to the model. Prefix slash-leading text with a space to send it as a model prompt; Ferrum removes that escape whitespace before sending it.

Shell shortcuts:

```text
!<cmd>                              run shell command and send output to model
!!<cmd>                             run shell command and print output only
! --timeout-seconds=600 <cmd>       select a 1-600 second foreground timeout
```

## Documentation

- Architecture/spec: [`docs/spec.md`](docs/spec.md)
- Configuration: [`docs/config.md`](docs/config.md)
- Colors: [`docs/colors.md`](docs/colors.md)
- Providers: [`docs/providers.md`](docs/providers.md)
- Tools: [`docs/tools.md`](docs/tools.md)
- Resource-boundary design: [`docs/resource-boundaries.md`](docs/resource-boundaries.md)
- Safety notes: [`docs/security.md`](docs/security.md) for threat model, execution tiers and shell policy, writable roots, MCP caveats, host-filesystem risk, and higher-risk workflow guidance
- Sessions: [`docs/sessions.md`](docs/sessions.md)
- Usage accounting: [`docs/usage.md`](docs/usage.md)
- Images: [`docs/images.md`](docs/images.md)
- MCP: [`docs/mcp.md`](docs/mcp.md) for stdio server configuration, tool-name namespacing, frame limits, and safety notes
- ACP v1 support and interoperability: [`docs/acp.md`](docs/acp.md)
- Zed External Agent setup: [`docs/zed.md`](docs/zed.md)
- Provider secrets investigation: [`docs/provider-secrets.md`](docs/provider-secrets.md)
- Skills: [`docs/skills.md`](docs/skills.md)
- Background tasks: [`docs/background-tasks.md`](docs/background-tasks.md)
- Roadmap: [`docs/roadmap.md`](docs/roadmap.md)
- Benchmarks: [`docs/benchmarks.md`](docs/benchmarks.md)
- Release process: [`docs/release.md`](docs/release.md)
- Codeberg workflow: [`docs/codeberg.md`](docs/codeberg.md)

## Safety notes

- API keys are read from environment variables or provider OAuth storage.
- Tools run with your local user permissions.
- `bash`, `write`, and `edit` can mutate files. `low` grants broad current-user shell authority and bypasses writable roots; `medium` limits native and recognized shell mutations to configured writable roots; `high` rejects mutation.
- Ferrum has no model-grantable confirmation prompt. At `medium`, a denied path requires a user config change or an action outside Ferrum.
- Use `/safety low|medium|high` to choose structural shell execution policy for `bash`, `wait`, and shell shortcuts. It does not enable tools, and it is not a sandbox. See [`docs/security.md`](docs/security.md) and [`docs/tools.md`](docs/tools.md#bash).
- Provider, MCP, tool, repository, session, image, and filename text is treated as untrusted terminal data and sanitized before rendering. Native inspection and image paths have bounded input/output, count, cancellation, or deadline contracts documented in [`docs/resource-boundaries.md`](docs/resource-boundaries.md).
- Use `--tools` and `[tools] allow`/`deny` to control which tools are exposed to the model.
- See [`docs/security.md`](docs/security.md) for security research notes and Ferrum's current posture.

## Development

```bash
cargo fmt --check
cargo test
cargo build --release
```

## License

MIT. See `LICENSE`.
