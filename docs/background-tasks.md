# Background tasks

Background work in Ferrum is a detached Ferrum process, not a core subsystem.

Ferrum has a small memory footprint (measured mean RSS about 29 MB in `benchmarks.md`), so starting another full process for a task is cheaper than building a scheduler, task registry, and event queue into the core. A background task is one more `ferrum` process running a named print session:

```bash
nohup ferrum --session <name> -p "<prompt>" \
  --provider <provider> --model <model> --thinking <level> --safety <tier> \
  > <state-dir>/agent.log 2>&1 </dev/null &
```

The named session already persists its own JSONL file, so the task is inspectable, resumable, and independent of the parent Ferrum process exiting. No hidden model calls happen in the parent session.

## Skill convention

The conventions live in a skill, not in the core. The pattern already runs in `refardes_platform` (`.ferrum/skills/refardes-agents/SKILL.md` plus `scripts/ferrum_agents.py`):

- One state directory per task with `prompt.md`, `metadata.json`, `agent.log`, and `runner.log`.
- `metadata.json` is the only status source: session name, provider, model, thinking, worktree, PIDs, timestamps, state, exit code, completion marker, result commit.
- States are `starting`, `running`, `stopping`, `completed`, `failed`, and `stale`. A recorded active task with no live PID is `stale`.
- Completion requires exit code 0 and the prompt's final marker, not just a zero exit.
- A checked script owns launch, status, bounded log excerpts, and stop. The skill tells the coordinating session to use that script instead of improvising `nohup` commands.
- The coordinating session reviews the commit and test results before any push, merge, or deployment. A worker never publishes.

The skill is instructions; the script is the machinery. Ferrum core is unchanged.

## Requirements for a general Ferrum version

- Take task name, session name, worktree, provider, model, thinking, and safety as arguments. Do not hardcode them, and do not default safety to `low`.
- Refuse a second active task for the same session name; two processes must not append to one JSONL session file.
- Create the state directory with private permissions. Prompts and logs are private data.
- Bound the status view and log excerpts the way other Ferrum output is bounded.
- Keep polling bounded: poll on a user request or after a state change, not in a loop.
- Default the state directory to a per-user location, or a project-local ignored path.

A monitor is the same mechanism: a detached session whose prompt runs the foreground `wait` tool with bounded intervals.

## Non-goals

- A scheduler, cron replacement, or replacement for systemd or CI.
- A durable task registry or event queue in the Ferrum core.
- Notifications into an idle session, or model turns that start without the user.
- Hidden token spend or autonomous mutation without explicit approval.

OpenClaw's Gateway, task ledger, and push-driven notifications remain useful prior art if Ferrum ever needs events to reach an idle session. That need has to appear before any of it belongs in the core.
