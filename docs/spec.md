# Ferrum Project Spec

## Summary

Ferrum is a Linux-only, Rust-native coding agent. Release binaries support x86_64 and 64-bit ARM (`aarch64-unknown-linux-gnu`). It is inspired by Pi's useful agent-harness ideas, but it is not a compatibility port.

The target is a small, predictable daily-driver CLI agent for local coding work.

## Principles

1. Linux first, Linux only for v1.
2. Barebone beats feature-complete.
3. Fast startup and low runtime overhead matter.
4. Tool correctness matters more than UI richness.
5. Provider logic stays explicit, testable, and thin.
6. Tool execution and file mutation stay provider-neutral in the core loop.
7. Sessions are durable, JSONL, and inspectable.
8. Configuration uses simple files and environment variables.
9. Secrets are never hardcoded, logged, or committed.

## Modes

### Print mode

Single-shot mode:

```bash
ferrum -p "summarize this repo"
echo "summarize this repo" | ferrum -p
cat file.rs | ferrum -p "review"
ferrum --provider openai-codex --model gpt-5.5 -p "review this repo"
ferrum --image screenshot.png -p "describe this image"
```

Behavior:

- Accept prompt args.
- Accept stdin as the prompt when `-p`/`--print` is passed without a value.
- Append piped stdin to an explicit print prompt.
- Accept provider/model/thinking/safety/tool overrides from CLI.
- Accept repeated `--image` attachments.
- Print assistant output to stdout.
- Return non-zero on unrecoverable errors.
- Persist session entries.

### Interactive mode

Default mode:

```bash
ferrum
```

Behavior:

- Line-oriented REPL using `rustyline`.
- History stored under the Ferrum config directory.
- Session autosave.
- Provider errors are reported without exiting the REPL.
- Ctrl+D exits. Ctrl+C once clears the input and returns to the prompt; a double Ctrl+C exits.
- Alt+I attaches one clipboard image. Alt+S, Alt+P, and Alt+M open the `/session`, `/provider`, and `/model` pickers. Alt+C runs `/compact`; Alt+T and Alt+D open the `/thinking` and `/diff` pickers; Alt+G shows the current `/goal`. Each shortcut preserves the current draft and cursor position.

Slash commands, pickers, shell shortcuts, session resume, and `/perf` behavior are documented in [README](../README.md) and [sessions.md](sessions.md).

## Context files

Ferrum loads context from `AGENTS.md` and `agents.md` files:

1. Global: `~/.config/ferrum/AGENTS.md` or `~/.config/ferrum/agents.md`
2. Parent directories walking from filesystem root to cwd
3. Current directory

Files are deduplicated and streamed only up to the remaining 128 KiB aggregate budget before inclusion in the system prompt. More-specific files are selected first for budgeting, then rendered in normal general-to-specific order so later instructions override earlier conflicts.

System prompt override and runtime placeholders are documented in [config.md](config.md#systemmd).

## Agent loop

Core loop:

1. Build context from runtime system prompt, context files, skills summary, session history, current user message, and the active tool definitions.
2. Send request to selected provider.
3. Receive final assistant message.
4. Display assistant text with ` thinking... response` blocks hidden and untrusted terminal control protocols removed while preserving raw session content. With `/markdown auto` in an interactive terminal, GFM pipe tables are reformatted to the terminal width, ATX headings render with dimmed markers and highlighted text, lists and quotes get terminal prefixes, thematic breaks become rule lines, and inline emphasis is styled; the session keeps raw markdown, and print mode, piped output, and ACP stay verbatim.
5. If assistant requested tools:
   - render tool calls in readable multiline terminal format
   - execute tools in the core loop
   - append tool results
   - print a bounded result preview
   - repeat provider request
6. If the per-turn tool-round budget is exhausted, make one final no-tools provider request asking for findings and next steps.
7. If no tool calls, finish.
8. Persist user, assistant, and tool messages to session.

Provider adapters serialize and parse provider-specific payloads only. They do not execute tools.

## Compaction

Ferrum compaction is Pi-inspired but simpler:

1. Regenerate immutable runtime, repository-instruction, and skill-index system messages from current process state.
2. Keep recent non-system conversation, up to a recent-context token budget.
3. Avoid retaining orphan tool results whose corresponding tool calls were summarized away.
4. Summarize older non-system messages with the current provider model using a structured summary prompt.
5. Store the summary as a `compaction` session entry and insert it as untrusted user-role context.
6. Retain only the newest generated summary and discard transient generated system messages.
7. For manual `/compact`, skip if there is nothing old enough to summarize or if the resulting context is not smaller.
8. For automatic over-budget compaction, fall back to a local heuristic summary if model-generated compaction fails.

Automatic compaction runs as a preflight before every provider request, including each tool-loop continuation and forced final synthesis. The projection uses the larger of provider-informed current usage and the local message estimate, includes pending messages and active tool schemas, and reserves 16,384 tokens on larger context windows (95% on smaller windows). If compaction cannot bring the projected request below that safe threshold, Ferrum fails with an explicit context-budget error instead of knowingly sending an over-budget request.

The summary format tracks goal, constraints, progress, blockers, key decisions, next steps, and critical context.

## Normalized message model

```rust
enum Role {
    System,
    User,
    Assistant,
    Tool,
}

enum ContentBlock {
    Text { text: String },
    ToolUse {
        id: String,
        name: String,
        input: serde_json::Value,
    },
    ToolResult {
        tool_use_id: String,
        content: String,
        is_error: bool,
    },
    Image {
        mime_type: String,
        data_base64: String,
        source: Option<String>,
    },
}

struct Message {
    role: Role,
    content: Vec<ContentBlock>,
}
```

## Reference documents

Behavior that used to be restated here lives in the per-topic documents:

- Configuration, providers, and project policy: [config.md](config.md), [providers.md](providers.md)
- Sessions, resume, and session metadata: [sessions.md](sessions.md)
- Tools, exposure policy, and per-tool behavior: [tools.md](tools.md)
- MCP stdio client, framing bounds, and safety notes: [mcp.md](mcp.md)
- Images: [images.md](images.md)
- Skills: [skills.md](skills.md)
- Safety tiers, threat model, and writable roots: [security.md](security.md)
- Colors and palettes: [colors.md](colors.md)
- Usage accounting: [usage.md](usage.md)
- ACP v1 support: [acp.md](acp.md)

## Repository layout

Top-level:

```text
ferrum/
  Cargo.toml          package manifest and pinned dependencies
  README.md           user entry point
  AGENTS.md           repository working rules
  bench/              local benchmark harness and tasks
  docs/               user reference and design notes
  palettes/           built-in color palettes, embedded at build time
  scripts/            release, packaging, and documentation checks
  src/                runtime source
```

`src/` is grouped by responsibility:

```text
src/
  main.rs                 process entry, CLI dispatch, mode selection
  cli.rs                  argument definitions
  config.rs               config, provider, palette, project-policy loading
  context.rs              AGENTS.md and system-prompt assembly
  session/                JSONL session storage, resume, and switching
  agent/                  agent loop, messages, tool dispatch, compaction,
                          loop guard, performance metrics, stream guard
  providers/              provider adapters and shared HTTP transport
  auth/                   OAuth storage and Codex login
  tools/                  native tools, path policy, shell guard, write policy
  mcp.rs, mcp/            MCP client, transport framing, tool namespacing
  acp.rs                  ACP v1 stdio adapter
  picker.rs               numbered searchable pickers
  usage.rs                usage.jsonl accounting
  ui_colors.rs            semantic palette and color rendering
  atomic_file.rs          synced sibling-temp atomic replacement
  persistence.rs          advisory file locks and durable record appends
  process_containment.rs  cgroup-v2 and process-group cleanup
  cancel.rs               cancellation flags and interruptible waits
  skills.rs               skill discovery and expansion
  login_setup.rs          interactive login setup
  text_truncate.rs        bounded byte truncation
  terminal_mode.rs        terminal mode helpers
  terminal_text.rs        untrusted terminal text sanitization
```

This map describes directories and stable modules; browse `src/` for the current file list.

## Quality bar

- Unit tests for message conversion, edit behavior, session JSONL, skills, context loading, and path handling.
- Local smoke tests before release.
- No secret values in logs or tests.
- Clear errors over silent fallback.
- No publishing without local validation and explicit user approval.
