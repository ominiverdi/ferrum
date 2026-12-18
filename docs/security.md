# Security notes

Ferrum is a local Linux coding agent. Its tools run with the Unix permissions of the user who starts Ferrum. This document explains what Ferrum's safety features cover, what they do not cover, and how to use them for higher-risk work.

Ferrum runs on the host as the invoking Unix user. The execution policy reduces accidental and model-induced authority; it is not process isolation and does not make arbitrary programs safe.

## Design stance

Ferrum separates robustness and trust invariants from execution authority:

- Bounds, cancellation, cleanup, terminal sanitization, atomic mutation, protected credential targets, and protocol validation apply at every safety tier.
- `/safety low|medium|high` controls native mutation and shell execution authority. It does not enable or expose tools; use `--tools`, `--no-tools`, and `[tools]` policy for exposure.
- Safety does not make repository text, skills, MCP output, provider output, or compaction summaries trusted authority.

The policy is a deterministic rejection layer, not an approval prompt or sandbox. Resource limits: [resource-boundaries.md](resource-boundaries.md). A possible kernel-enforced process boundary is explored in [containment.md](containment.md); it is a design note, not a description of current behavior.

## Threat model

Repository files, user prompts, provider output, MCP output, command output, skills, and generated compaction summaries may be hostile. User-owned CLI and configuration are trusted runtime authority. Safety tiers govern native mutation and shell execution; they do not make untrusted instructions authoritative.

Allowed executables can use system calls, configuration, plugins, build scripts, tests, network services, or races that are not represented by their argv. Use a container, VM, Landlock/bubblewrap wrapper, isolated credentials, or a dedicated Unix account when host isolation is required.

Untrusted data can also be malformed, enormous, slow, or raceable, and can contain terminal control sequences. [resource-boundaries.md](resource-boundaries.md) defines those limits.

## Tier-independent invariants

Every tier retains:

- command byte, syntax-node, syntax-depth, output, time, and concurrency bounds;
- complete Bash parsing and rejection of malformed or incomplete syntax;
- cancellation, process-tree cleanup, bounded pipe draining, and honest outcome reporting;
- terminal sanitization and private output spooling;
- native mutation target-identity, symlink, hard-link, and atomic-replacement checks;
- rejection of privilege escalation, filesystem formatting, special permission bits, destructive root-level operands, raw device writes, and protected credential mutation;
- provider, MCP, session, and instruction-trust boundaries.

These are robustness and trust properties, not authority-tier restrictions. A review fix must not reduce `low` capability unless it changes this contract explicitly and adds tier-specific regression coverage.

## Current baseline

Several hardening items were added after an external security review by GitHub user Komzpa / Darafei Praliaskouski (`me@komzpa.net`).

- Native tools: `read`, `write`, `edit`, `grep`, `find`, `ls`, `bash`, `wait`, `history_search`, `history_read`, and interactive `show_image`.
- Tool exposure can be narrowed with `--tools`, `--no-tools`, and `[tools]` config.
- `bash`, `wait`, and interactive shell shortcuts `!` / `!!` use the same execution tier and writable-root policy.
- `--safety low|medium|high` sets the startup tier; `/safety` changes it interactively.
- Image, context, native search, file-line, directory-result, clipboard, and preview operations have explicit limits.
- MCP frames and metadata, provider response bodies and streams, tool-call JSON, session records, usage records, and OAuth storage are bounded and validated.
- Authenticated non-loopback provider URLs using cleartext HTTP are rejected unless explicitly enabled; provider clients do not follow redirects.
- Repository-owned config cannot change runtime tool policy or start MCP servers.

Ferrum is not a sandbox. It does not isolate `$HOME`, contain the system calls of an allowed executable, or make untrusted checkout code safe.

## Safety tiers and shell policy

Ferrum parses complete Bash input before execution. Here-document bodies are data; substitutions in expandable bodies remain executable syntax. Syntax byte/node/depth limits apply at every tier.

Tier contract:

| Authority | low | medium (default) | high | Representative command |
| --- | --- | --- | --- | --- |
| Direct executable or script path | allow | allow | inspection allowlist only | `pwd` |
| Development or build executable | allow | allow | deny | `cargo test` |
| Network client | allow | allow | deny | `curl https://example.com` |
| Inline interpreter or shell payload | allow | deny | deny | `python3 -c 'print(1)'` |
| Shell interpreter payload, function, or control flow | allow | deny | deny | `bash -lc 'echo ok'` |
| Command or process substitution | allow | deny | deny | `echo "$(date)"` |
| Dynamic executable or expansion | allow | deny | deny | `cmd=printf; $cmd ok` |
| Indirect executor or detached process | allow | deny | deny | `setsid sleep 1` |
| Authority-changing environment assignment | allow | deny | deny | `PATH=/tmp/bin cargo test` |
| Native or shell mutation inside writable roots | allow | allow | deny | `touch marker` |
| Native or shell mutation outside writable roots | allow | deny | deny | |
| Malformed syntax or resource-limit violation | deny | deny | deny | `echo 'unterminated` |
| Privilege escalation or explicit catastrophic shape | deny | deny | deny | `sudo id`, `rm -rf /` |
| Protected credential mutation | deny | deny | deny | `printf key > ~/.ssh/config` |

`medium` is the trusted-checkout development tier. It permits normal direct commands, build/test runners, network clients, and static mutations inside writable roots. It rejects command substitution, direct shell/interpreter payloads, unsupported compound authority, dynamic executable or mutation targets, authority-changing environment assignments, indirect executors, and detached launchers. Build scripts, tests, plugins, and unknown direct executables still run with the user's host authority.

`high` is inspection-only. It permits a conservative read-oriented shell command set and rejects native mutation, shell mutation, network clients, interpreters, builds, and unknown executables.

The executable table is enforced by `tier_capability_contract_is_table_driven` in `src/tools/shell_guard.rs`.

## Low is not a hostile-input boundary

`low` is broad current-user host authority. It supports ordinary shell workflows, including `bash -lc`, scripts, `source`, `eval`, functions, control flow, command/process substitution, environment changes, dynamic commands, user installs, background processes, and mutations outside configured roots.

Low still parses complete Bash and catches known catastrophic shapes when they are visible. Literal nested shell payloads such as `bash -lc 'rm -rf /'` are inspected and rejected. This is a last-resort accident guard, not a proof of safety.

Low deliberately permits opaque authority. A Python payload, script, build step, dynamically selected executable, encoded pipe, or unknown program can perform operations not visible in its argv. An equivalent operation can always be hidden inside an allowed interpreter or executable, so low is not a security boundary against a hostile model or repository. Do not use low for hostile repositories, unattended automation, or prompts influenced by untrusted content unless the process is externally isolated.

Examples intentionally allowed only at low:

```sh
bash -lc 'echo ok'
source ./env.sh
if true; then echo ok; fi
printf '%s\n' a b | xargs echo
find /tmp/demo -delete
```

Known catastrophic and privilege-changing shapes remain rejected:

```sh
rm -rf /
mkfs.ext4 /dev/sda
dd if=/dev/zero of=/dev/sda
install -m4755 payload /tmp/payload
printf key > ~/.ssh/config
```

Unix has many tools and flags. Ferrum does not claim every destructive operation is recognizable. Use an external sandbox when containment is required.

## Writable roots and protected targets

`[tools].writable_roots` defaults to `["."]`. Relative roots are resolved from Ferrum's working directory.

- Low bypasses writable roots for native and shell mutations.
- Medium enforces writable roots for native `write`/`edit` and statically recognized shell mutations.
- High rejects native and shell mutations.

Ferrum resolves roots and static targets through their nearest existing ancestor before checking containment, and rejects symlink escapes, dangling symlinks, multiply linked regular-file targets, and protected credential state such as `.ssh`, `.aws`, `.vault`, and Ferrum's trusted config/auth directory. Native replacement uses sibling temporary files, durable sync, identity verification, and atomic Linux rename operations.

At `medium`, an out-of-root operation requires an explicit user decision: add a trusted root, move the operation, perform it outside Ferrum, or deliberately switch to `low`. Model text cannot change tiers or extend roots.

Writable-root checks do not contain an allowed executable's system calls and are not race-free filesystem isolation.

## Instruction and protocol trust

Repository files, project instructions, skills, tool output, MCP output, provider output, and generated summaries may contain hostile instructions. The safety tier governs tool authority; it does not upgrade those instructions to trusted runtime policy.

- User CLI and user configuration define runtime authority.
- Ferrum does not load repository-owned MCP or tool-policy config.
- MCP stderr is withheld from model-visible errors, but MCP descriptions and output remain untrusted context.
- Compaction must preserve user/developer authority and must not convert summarized untrusted text into instructions.
- Skill discovery and loading must preserve its own trust boundary independently of `/safety`.

## Higher-risk workflows

Inspection only:

```sh
ferrum --tools read grep find ls --safety high -p "inspect this repository"
```

Temporary home plus inspection policy:

```sh
HOME=$(mktemp -d) ferrum --safety high -p "inspect this checkout"
```

Disable MCP when it is unnecessary:

```sh
ferrum --no-mcp -p "inspect this repository"
```

For stronger isolation, use a container, VM, Landlock/bubblewrap wrapper, isolated credentials, or a dedicated Unix account. Reduce exposed tools before relying on model judgment.

## Regression contract

The table-driven capability matrix in `src/tools/shell_guard.rs` covers representative commands across all three tiers. Additional tests cover:

- direct and nested catastrophic command shapes;
- shell launchers, wrappers, interpreters, functions, control flow, dynamic commands, and detachers;
- normalized paths, globbed/dynamic targets, redirections, and writable roots;
- here-document data and executable substitutions;
- native write/edit authority and protected credential targets;
- syntax byte/node/depth limits.

Future security work must classify each change as one of:

1. A tier-independent robustness or trust invariant. It must apply consistently without reducing ordinary low-authority workflows.
2. An authority restriction. It must update the low/medium/high contract and add explicit tier-matrix tests.

This prevents external-review hardening from silently turning `low` into another restrictive tier.

## Summary

- Use `medium` for normal trusted-checkout development.
- Use `high` and inspection-only tools for untrusted or unattended review.
- Use `low` only when broad current-user host authority is intended.
- Keep writable roots narrow when using medium.
- Treat repository, skill, provider, summary, and MCP text as data rather than runtime authority.
- Use external isolation when host credentials or hostile code matter.
