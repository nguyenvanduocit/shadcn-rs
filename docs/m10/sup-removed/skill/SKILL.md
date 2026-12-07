---
name: sup
description: Run a task end to end under the `sup` supervisor CLI instead of orchestrating agents by hand - a fresh engineer agent builds it, a Codex and a Claude reviewer review it, findings go to fix rounds or an architect design step, and the engineer commits on a pass. Use when asked to run, supervise, drive or "sup" a ledger task, to check on supervised runs, or to steer, stop, resume or halt them. Works in any git project with Paseo.
---

# sup: supervise a task through Paseo agents

`sup` is a CLI (`tools/sup/sup` in shadcn-rs; `sup` when linked onto PATH). It has no daemon. Each call reads the state in `<runs>/<TASK>/`, polls the agents through the `paseo` CLI, moves the run on, and exits. Every job runs in a fresh, short agent, and the files are the contract (default FAIL), so your own context stays small. Do not orchestrate a supervised task's agents by hand.

## Drive a task

1. Have a brief file (acceptance, scope, paths). In shadcn-rs the task must be in the guard ledger.
2. `sup start <TASK> <brief.md> tier=core|ordinary|small [paths=a,b] [scope=...]`
   - Use `tier=core` for the critical path and engine contracts, `tier=ordinary` for a normal feature, `tier=small` for docs or a local fix. The tier sets the models.
   - Without a ledger, also pass `title=` and `cap=` (default cap 3).
3. Run `sup wait <TASK>` **in the background** (Bash `run_in_background`). It ticks every 30s and prints each line of the run log as it is written. Resolve blocked or capped states from the live log and resume the run while the watcher stays up. Exit codes:
   - `0`: done and committed;
   - `2`: a watched run was explicitly stopped;
   - `3`: the optional `timeout=` expired. Start `sup wait` again if needed;
   - `4`: nothing to wait on.
4. When it exits, read only what it printed, plus at most `sup log <TASK>` and the file the note names. Do not read the agents' transcripts, and do not re-review the work yourself: the two reviewers did that.

If nothing is ticking (no `sup wait` running), the run simply pauses; any later `sup tick`/`sup wait` picks it up from the files.

## When a run stops for the owner

- **blocked, engineer asks for a decision:** consult the role that owns it (shadcn-rs: `.claude/agents/`), then `sup steer <TASK> <decision>` and `sup resume <TASK>`.
- **blocked, an agent failed or is gone:** read the log line. Fix the cause (provider limit, Paseo down), then `sup resume <TASK>`.
- **capped:** the round cap was reached, or a failure class repeated after a design step. Close the task (commit what is green, record each open finding as an issue) or have the engineering manager raise the cap, then `sup resume <TASK>`.
- Rate limits are not a stop: sup waits with backoff (2, 5, 10, 20, 30, 30, 60 min) by itself.

## Other commands

- `sup status`: every run's phase, round and cap, the agents it waits on, and the engineer's context size.
- `sup steer <TASK> <note>`: goes into the engineer's next prompt.
- `sup stop <TASK>` / `sup resume <TASK>`: agents keep their state while stopped.
- `sup halt` / `sup unhalt`: while `<runs>/STOP` exists, nothing new starts and no prompt is sent.
- `sup tick`: one pass by hand.

## What sup does by itself

- **Contracts:** `r<N>-report.json` (engineer), `r<N>-review-{codex,claude}.json` (hunters), `r<N>-verify-*.json` (reviewers re-checking their own open findings), `design.json` + `design.md` (architect), `r<N>-commit.json` (a sha that must exist). A turn that ends without its file gets a reminder; after 2 the run blocks.
- **Evidence gate:** an IMPORTANT finding counts only with a repro that ran. A failure class that repeats in the next round goes to an architect design step, and if it repeats again after the design, the run is capped.
- **Handover:** before a fix round, the engineer hands over to a fresh agent once its Claude Code context holds 200k tokens, or after 3 rounds. If it writes no `handoff.md`, sup writes one from git and the run files.
- **Watchdog:** it cuts a turn that shows no activity (Paseo updates or Claude Code transcript writes) for 45 min, sends again a prompt that never started a turn within 5 min, and parks the run after 3 resumes without a new contract file.
- **Prompts:** every prompt sup sends is kept in `<runs>/<TASK>/prompts/`.

## Set up another project

Link the CLI onto PATH (`ln -s <shadcn-rs>/tools/sup/sup ~/.local/bin/sup`). Then, optionally, add `sup.json` at the project root. Every field is optional; see `tools/sup/README.md`:

```json
{ "runs": ".sup/runs", "prompts": { "project": "...", "read": ["AGENTS.md"], "buildCheck": "...", "finalChecks": "...", "commitChecks": ["..."] }, "models": {}, "limits": {} }
```
