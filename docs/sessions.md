# Sessions

Ferrum stores sessions as JSONL under:

```text
~/.local/share/ferrum/sessions/
```

Each line is a JSON object.

Entry types:

- `header`
- `message`
- `metadata`
- `compaction`
- `reset`
- `rewind`

Sessions are append-oriented and human-inspectable. New session headers record `mode` as `interactive`, `print`, or `acp`. New session files are created with user-private permissions (`0600`), and Ferrum tightens existing session file permissions on open when possible. Anonymous filenames include a timestamp plus UUID entropy.

Each JSONL append is serialized before locking, bounded to 16 MiB, written with its newline while holding an exclusive advisory file lock, flushed, and synced before Ferrum reports success. Readers take a shared lock and process bounded records incrementally. When a writer opens or appends to a session, it removes an incomplete trailing record under the exclusive lock before adding new data. Complete prior records remain intact.

## Resume and named sessions

Continue the latest interactive session for the current directory:

```bash
ferrum --continue
```

Resume the latest interactive session for the current directory:

```bash
ferrum --resume
```

Bare `--resume` and `--continue` select only sessions marked `interactive`. During migration, if no resumable tagged interactive session exists, Ferrum resumes the newest legacy session without a mode and marks it interactive. Print and ACP sessions never win this fallback.

Opening a specific print, ACP, or legacy session in interactive mode marks it interactive immediately.

Resume a specific existing session by JSONL path or id prefix:

```bash
ferrum --resume ~/.local/share/ferrum/sessions/<file>.jsonl
ferrum --session <id-prefix>
```

### Print-mode named sessions

Print mode can resume or create a named session with `--session`:

```bash
ferrum --session auth-scan -p "first prompt"
ferrum --session auth-scan -p "second prompt with prior context"
```

If `auth-scan` exists, Ferrum loads it before running the prompt. If it does not exist, Ferrum creates `auth-scan.jsonl` in the session data directory. User-defined session ids may contain only letters, digits, `.`, `_`, and `-`; they must not start with `.`.

On print-mode resume (`--session REF` or `--resume REF`), explicit `--model`, `--provider`, `--thinking`, and `--safety` options take precedence over saved settings, subject to project safety restrictions. `--model` also selects that alias's context budget. A provider-less model override uses the saved provider; a provider-bound alias selects its own provider. `--provider` without `--model` keeps the model selected by that provider override (normally its configured default), not the saved session model. With neither option, the saved provider/model is restored. These runtime provider/model overrides do not rewrite the session's saved preference.

```bash
ferrum --session auth-scan --provider local --model qwen38-27b-q4-mtp -p "continue with this model"
```

This is useful for recurring jobs that need memory across runs:

```bash
ferrum --session port-audit --tools bash -p '
Run ss -tulpen.
Compare current listeners with prior observations in this session.
Report added or removed externally exposed ports.
'
```

`--session` behaves differently in interactive mode: it opens an existing session by path or id prefix. It does not create a new named session there. To create a named session for automation, use print mode once with `--session NAME -p ...`, or provide an explicit JSONL path.

### Cron notes

`--session NAME -p ...` is suitable for cron if the same Unix user runs each job and the session id is stable. Ferrum stores sessions under `$FERRUM_DATA_DIR/sessions` when `FERRUM_DATA_DIR` is set, otherwise `$XDG_DATA_HOME/ferrum/sessions`, otherwise `~/.local/share/ferrum/sessions`.

For system crontabs, set `FERRUM_CONFIG_DIR` and `FERRUM_DATA_DIR` explicitly or run Ferrum as the intended user. Otherwise `~` may resolve to root's home and the job may use different config, auth, and session storage than your interactive shell.

Set a title when starting or resuming a session:

```bash
ferrum --title "Issue triage"
ferrum --title "Quick check" -p "summarize this repo"
```

## Interactive session commands

```text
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
/hosts [price|cache|latency|throughput|uptime|ctx|out]
/perf [on|off]
/compact
```

`/session info` shows the current session status.

When an interactive session is resumed with `--resume`, `--continue`, or `--session REF`, Ferrum prints the last 40 visible conversation lines before prompting. This is UI-only: it does not add anything to model context and does not create a new model turn.

`/session` opens a numbered picker containing only interactive sessions in the current directory. `/session all` also shows print, ACP, and legacy sessions, with their modes in the picker. Selecting a non-interactive or legacy session marks it interactive immediately; no model prompt is required. Up/Down move the highlight and Enter opens it, typing a number on its own opens that session directly, any other text filters session titles and details, and Esc returns to the prompt without switching. `/session delete` opens the interactive-session deletion picker. `/new` and `/session new` both start a fresh interactive session. `/new <title>` and `/session new <title>` set the new session's title before switching to it.

`/session reset` keeps the current session file, identity, title, goal, and saved preferences, but archives all current conversation messages behind a durable JSONL reset boundary. `/clear` is its short alias and has identical behavior. The next request contains zero prior-conversation tokens; immutable system/runtime/tool context still applies, so the total request is not zero tokens. Reset does not delete provider-side caches, and an unchanged prefix can still produce cache hits. Pending images and process-local performance samples are cleared. `/session info` reports reset count and time, while `history_search` and `history_read` continue to expose pre-reset records as archived history.

`/rewind` opens a picker of the user prompts stored in the session file. Selecting one appends a `rewind` entry with `before_id` set to that prompt entry, rewinds the active conversation to the state that was active just before that prompt was originally appended, and restores the prompt text in the input line for editing and resending. Nothing is deleted: earlier messages, compactions, and resets remain in the JSONL file, so rewinding can reach prompts from before a compaction or reset and can restore pre-compaction messages. `before_id` null or absent rewinds before the first message; the interactive picker always targets a stored prompt. Pending images and process-local performance samples are cleared. Files, git state, and tool side effects are not reverted. `/session info` counts active and archived messages from the replayed state, and `history_search` and `history_read` report `rewind` entries.

Header-only and metadata-only sessions are retained so a failed start or state transition never unlinks an active file handle. `/session` hides non-interactive and old empty sessions by default, while still showing the current empty session so you can see where you are. Automatic latest-session selection skips abandoned anonymous header-only sessions. Sessions with a saved `/perf` preference remain selectable and resumable even before the first prompt.

`/title` shows the current session title. `/title <text>` sets an explicit title used by `/session`. `--title <text>` sets the title when starting, resuming, or running a print-mode session. If no title is set, Ferrum falls back to a title inferred from the first user message.

`/goal` shows a single session-scoped note. `/goal <text>` replaces the note, and `/goal clear` removes it. Goal notes are limited to 4096 bytes and remain available after compaction and session resume. They are operator metadata only: Ferrum does not inject them into model context, expose goal tools, or start additional turns.

`/hosts` lists upstream hosts for the current model on providers that expose a host listing, sorted by the requested key, and opens a picker. Selecting a host pins it for the session through the provider routing `only` field; selecting the pinned host unpins it. The pin is stored in session metadata and restored on resume. Switching providers clears it. See [`providers.md`](providers.md#host-listing-and-session-routing-pins).

`/perf` shows model-request performance for the last completed turn in the current process. `/perf on|off` saves the compact-summary preference both in the current session's JSONL metadata and as `perf_enabled` in the user config, so fresh sessions after a restart remember your choice. Saving preserves config comments, unrelated settings, and file permissions. Resuming or switching sessions restores the destination session's saved preference; older sessions without this metadata use the user-config default (off if unset). `/new` and `/session new` inherit and save the current setting. `--perf` explicitly enables summaries and saves that setting only in the opened session; it does not change the user-config default. Omitting the flag does not override a saved preference. Timing samples are not persisted, and switching or resuming sessions clears the last-turn measurement. Print-mode summaries stay on stderr; ACP does not emit terminal performance summaries.

Compact summaries cover the whole turn:

```text
perf: 2 requests | TTFT 1.00/1.09/1.18s | 50.0/60.4/67.3 t/s | tot 302 tok | ctx ~24k/256k 9% | turn 21.4s
```

`ctx` shows the current context size over the configured window after the completed turn, using the same boundary-aware accounting as `/session info`: provider usage plus a trailing estimate when available, otherwise a local estimate marked with `~`. The percentage is context usage against `max_context_tokens`. Compact counts round to whole thousands (`k`) at 10,000 tokens and above; detailed `/perf` output keeps exact numbers and names the accounting source (`usage+estimate`, `estimate`, or `estimate_after_compaction`). When a provider reports cached input tokens, `cache` shows the weighted `cached/input` percentage and exact token counts; Ferrum does not estimate missing cache data.

Triplets are **low / average / high**; a single measured request shows one value. TTFT measures the first non-empty streamed model output, including provider-supplied thinking or tool-call activity. Its average is the arithmetic mean across measured completed requests. Each request's t/s uses its output tokens divided by the interval from first output to request completion; the aggregate average is generation-time weighted (sum of measured tokens divided by sum of generation times), not an arithmetic mean of rates. Buffered requests and zero-duration generation have no rate; unavailable values are `n/a`. Detailed `/perf` reports measured-request counts and per-request values. Interrupted requests appear in details and contribute to `tot`, but not to completed-request timing statistics.

`tot` sums model output tokens across all recorded requests, including thinking and generated tool calls, not input tokens or tool results. Provider totals are used unchanged, so reasoning already included is not counted twice. Without provider usage, visible text, reasoning, and tool calls are estimated; hidden reasoning cannot be estimated from visible output. Estimates use `~`, including an aggregate rate or total containing estimated values. Missing token counts produce `tot n/a` rather than a misleading partial sum. Response/thinking breakdowns are not fabricated when the provider supplies only a combined count.

Thinking level is stored in session metadata. New sessions record the current thinking level, and `/thinking <level>` appends an updated level. Resuming or switching sessions restores the session thinking level unless the process was started with an explicit `--thinking` override. Provider-supplied thinking content and replay signatures are stored in message history when the provider sends them.

Safety level is stored in session metadata. New sessions record the current safety level, and `/safety <level>` appends an updated level. Resuming restores the session safety level unless the process was started with an explicit `--safety` override.

Diff mode is also stored in session metadata. New sessions record the current `diff_mode`, and `/diff <mode>` appends an updated mode. Resuming or switching sessions restores that session's edit diff rendering mode.

Color mode is stored in session metadata too. `/colors <auto|on|off>` appends an updated color mode, and resuming or switching sessions restores it.

Interactive input supports completion and hints for slash commands, selected command arguments, `/skill:`, and `/image` paths.

Ferrum reserves `/` in column zero for its interactive command layer. An unknown slash command produces a local diagnostic and never becomes a model prompt. To send literal slash-leading text to the model, prefix it with whitespace; Ferrum removes the escape whitespace and does not offer slash-command hints or completion for that input.

The resolved tool list is stored in session metadata for visibility and audit. Resuming or switching sessions uses the current process/config tool policy, so newly added default tools appear automatically unless `--tools`, `--no-tools`, `[tools] allow`, or `[tools] deny` limits them.

Model-facing history tools, `history_search` and `history_read`, stream bounded current-session JSONL records by line number, including tool calls/results and entries archived before compaction or reset boundaries. They stop when their result limit is met rather than loading the complete session into memory. They are tools only; there is no slash command for them. See [`tools.md`](tools.md).

## Durability checkpoints

A successfully returned session append is a durability checkpoint: the complete JSON record and newline have been flushed and synced. Session creation also syncs the containing session directory after its header is durable. Normal exit and session switching issue an additional sync checkpoint before dropping the old session. Filesystem or hardware behavior can still affect guarantees below the operating system's `fsync` contract.

`/session info` shows:

- path
- active and archived message counts
- compaction count and last compaction time
- reset count and last reset time
- character count
- estimated tokens
- max context tokens
- context usage percent
- file size
- model
- provider model, when different from model
- provider
- thinking
- safety

## Size tracking

Ferrum estimates tokens as:

```text
text characters / 4
```

This is approximate but useful enough for compaction thresholds.

Default fallback max context:

```toml
max_context_tokens = 256000
```

Model aliases can override the fallback budget:

```toml
[models."gpt-5.5-small-context"]
actual_model = "gpt-5.5"
max_context_tokens = 6000
```

Ferrum warns as context usage rises: 75-84% every 5%, 85-91% every 3%, and 92-94% every 1%. Before every provider request, including each tool-loop continuation and forced final synthesis, it projects the request from provider-informed usage, local message estimates, pending messages, and active tool definitions. Automatic compaction keeps a 16,384-token reserve on larger context windows and uses the 95% threshold on smaller windows. Ferrum refuses a request with a clear context-budget error if compaction cannot reduce it below the safe threshold.

## Compaction

`/compact` summarizes older conversation with the current provider model, keeps recent context, and stores a `compaction` entry. Retained recent messages are re-appended after that entry so resuming reconstructs the same active context. If mid-turn compaction summarizes earlier tool rounds, Ferrum retains the current user request explicitly.

Generated summaries are untrusted conversation data and are loaded with the user role, never as runtime authority. After every compaction and resume, Ferrum regenerates immutable runtime, repository-instruction, and skill-index system messages from current trusted process state. Only the newest generated summary remains active; older generated summaries and transient generated system messages are discarded.

Manual compaction is skipped when there is nothing old enough to summarize or when the resulting context would not be smaller. Automatic compaction can force a fallback local summary if model-generated compaction fails while the session is over budget. Ferrum avoids retaining orphan tool results whose matching tool calls were summarized away.

Provider usage from before the latest compaction boundary is not used for current context pressure. After compaction, `/session info` falls back to local estimates (`estimate_after_compaction`) until a fresh assistant response supplies usage.
