# Ferrum Roadmap

Ferrum is an early Linux-native Rust coding agent. This roadmap tracks shipped work and likely next steps; it is not a compatibility plan for Pi.

## Shipped

### v0.1-v0.2: Core agent
- Rust crate, CLI, config loading, and provider/model overrides.
- Print mode with provider-neutral tool loop.
- JSONL sessions and resume.
- AGENTS.md context loading.
- Built-in tools: `read`, `write`, `edit`, `bash`, `wait`, `grep`, `find`, `ls`.
- Safer file/tool behavior: path normalization, exact edit validation, output truncation.

### v0.3: Interactive, MCP, images
- Interactive REPL with history and slash commands.
- Context budget tracking and compaction.
- Thinking levels.
- MCP stdio tool bridge.
- Image input via CLI, `/image`, and `/paste-image`.
- Terminal image previews when supported.
- Local release and validation workflows for x86_64 and 64-bit ARM Linux.

### v0.4: Providers, live models, skills
- Config-backed provider registry with `[providers.<name>]`.
- Searchable `/provider` and live `/model` selection.
- Live OpenAI Codex / ChatGPT model catalog discovery.
- OpenAI-compatible providers for remote APIs and local servers.
- Agent Skills discovery and Pi-style `/skill:<name> [args]` expansion.
- Pi-like shell shortcuts: `!<cmd>` and `!!<cmd>`.
- Runtime self-awareness context.
- Current-directory session picker/switching with `/session`.
- Model-generated compaction with recent-context retention.
- Plain multiline tool rendering, bounded tool-result previews, session-aware colors, and unified diff-style `edit` rendering.
- Final no-tools synthesis when the adaptive loop guard or an explicit tool-round cap ends a tool phase.
- Lowercase `agents.md` context loading alongside `AGENTS.md`.
- Core tool hardening for `find`, `grep`, `ls`, `bash`, and `wait`:
  - `find`: glob patterns, limits, hidden config directories, ignore files, relative paths, noisy-directory skips.
  - `grep`: glob filters, ignore-case, literal search, context lines, limits, hidden files, noisy-directory skips.
  - `ls`: dotfiles, case-insensitive sorting, directory suffixes, entry limits, limit notices.
  - `bash`: bounded in-memory previews with private incremental spooling and explicit incomplete-output diagnostics.
- Tool exposure policy with `--tools`, `[tools] allow`/`deny`, no-tools mode, and session-visible resolved tool lists that update under the current policy.
- Model aliases with per-model context budgets, provider model mapping, context-pressure warnings, and 95% automatic compaction.
- Harness loop hardening:
  - adaptive loop guard for repeated identical tool calls and consecutive tool errors.
  - `max_tool_rounds = 0` adaptive default with positive values available as explicit caps.
  - parallel execution for safe read-only built-in tool batches.
  - deterministic fake-provider scripts for local harness tests.
- Streaming turns with Esc/Ctrl-C abort, configurable interactive diff colors, and usage accounting with `/usage`.
- Named print-mode sessions, authless OpenAI-compatible providers, and the Ferrum man page.

### v0.5: Wait, colors, and interactive polish
- Foreground `wait` tool for delayed bash checks and bounded repeated monitoring up to 7 days.
- Process-group isolation for `bash` commands and clean reported outcomes for aborted tool calls.
- Semantic UI color palette, xterm color names, `/palette`/`/palettes` switching, and reworked interactive output separators.
- Slash-command completion, argument hints, and improved interactive command UX.
- Linux package release script and tarball man page installation.

### v0.6: Safety levels and hardening
- `/safety low|medium|high` execution tiers with a documented shell policy contract.
- Session history tools `history_search` and `history_read` for archived and active messages.
- External security review follow-up: bounded provider responses and streams, MCP server handling, skill discovery, session path resolution, image temp files, and usage/session JSONL compatibility.
- Rewritten security documentation with an explicit threat model.

### v0.7.0: Hardening release (issues #20-#25)
- Structural shell execution and writable-root policy replacing the command denylist.
- Tier-independent resource and terminal boundaries for tools, images, context, and output.
- Transactional persistence for sessions, usage, auth, and configuration.
- Hardened provider HTTP, streaming, retries, and response budgets.
- Reworked MCP transport with bounded, cancellation-safe framing.
- Complete tool cancellation with cgroup-v2 descendant containment and process-group fallback.

### v0.7.x: ACP, project policy, and interactive features
- ACP v1 stdio baseline: durable session lifecycle, client-supplied stdio MCP servers, session commands, and opt-in client permission prompts.
- Restrictive `.ferrum/config.toml` project policy layer.
- Searchable pickers for sessions, providers, models, thinking, safety, diff, palettes, and colors.
- Persistent session goal note, `/new` alias, and session previews.
- Prompt shortcuts (Alt+I/S/P/M/C/T/D/G) and clipboard image attachment.
- Loop guard protections with bounded recovery synthesis.
- Opt-in model performance reporting (`--perf`, `/perf`) with reworked turn summaries.
- `max` thinking level, inline provider `api_key` config, and provider timeout overrides.
- Native AArch64 packages and `/session reset` (`/clear`).
- `show_image` tool for interactive terminal previews.
- Zed External Agent guide.

### Unreleased
- `/hosts` command for provider host listing, sorting, and per-session routing pins.

## Next

### Harness quality
- Continue matching Pi's long-task quality while preserving Ferrum's predictability:
  - broader parallel execution coverage beyond read-only built-in tool batches
  - richer adaptive loop detection beyond exact repeated calls and consecutive errors
  - progress-aware detection for long read-only investigations versus mutation tasks
  - steering/follow-up queue behavior for interactive turns
  - better automatic continuation after compaction/retry events
  - JSON/RPC benchmark traces for fair cross-agent tool-event scoring

### Background tasks
- Explore model-owned background tasks as a future substrate for independent agentic work.
- Start with passive monitors that run bounded checks, write durable task events, and inject those events into the active session for user/model visibility.
- Use OpenClaw's Gateway/task-ledger design as prior art: separate scheduling from task records, prefer push-driven completion over model polling, and support notification policies.
- Avoid hidden token spend and autonomous mutation until task permissions, budgets, and audit trails are designed.
- See `docs/background-tasks.md`.

### Core tools
- Improve `read` rendering for large files with clearer line ranges and truncation notices.
- Improve `edit` failure diagnostics for duplicate or non-unique replacements.
- Add more timeout-focused `bash` coverage.

### MCP
- Consider remote MCP transports beyond stdio (issue #17).

### Provider improvements
- Add Anthropic-compatible `/messages` adapter for providers/models that are not Chat Completions-compatible.
- Add provider-specific compatibility flags only when verified by real provider behavior.
- Consider provider/model validation when switching providers or setting `/model`.
- Improve `/model` discovery errors and provider-specific quirks.

### Interactive UX
- Improve multiline prompt editing/history behavior.
- Add `/images` and `/clear-images` for pending image state.
- Improve model/provider selection UX without adding a heavy TUI.
- Add clearer status output for auth/config problems.

### Sessions and context
- Improve compaction quality and summarization control.
- Add safer session branching/fork behavior.
- Keep JSONL schemas stable and documented.

### Skills
- Add tests around project/global precedence and direct `.md` discovery.
- Improve skill error messages.
- Consider optional skill asset/reference helpers without auto-executing code.

## Deferred

- Rich TUI layout.
- Themes.
- Pi extension/plugin compatibility.
- Package manager.
- SDK compatibility.
- Cross-platform support beyond Linux.
- Auto-update checks.
