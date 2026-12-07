# sup

A task supervisor as a plain CLI. It moves one task through build, two-family review, a fix round or a design step, and commit, using fresh, short [Paseo](https://paseo.sh) agents. It replaces a long-lived orchestrator agent: that agent's context grows with every round, and every turn reads it again.

There is no daemon and no dependency. Every `sup` call does the same thing:
1. read the state in `<runs>/<TASK>/`;
2. poll the agents through the `paseo` CLI;
3. move the run on, then exit.

`sup wait` watches until all selected runs are done or explicitly stopped. It prints blockers and round caps as they occur and keeps watching so a later `sup resume` takes effect in the same process. Use `timeout=` to limit an individual watch. Any shell can restart the watch because run state lives in the files.

If an engineer reported a blocker, `sup resume` archives that report and sends the engineer any notes from `sup steer`. It then waits for a fresh report in the same round.

Requirements: Node 23.6 or newer (it runs the TypeScript source directly) and `paseo` on PATH. Run the tests with `npm test`.

## Commands

See `sup help`, and the skill `.claude/skills/sup/SKILL.md` for how an agent drives it.

## How a run moves

- **Contract files (default FAIL):** a phase moves on only when the file it expects exists and parses. Chat text never counts.

  | File | Written by |
  |---|---|
  | `r<N>-report.json` | the engineer |
  | `r<N>-review-codex.json`, `r<N>-review-claude.json` | the hunters |
  | `r<N>-verify-<provider>.json` | earlier reviewers whose findings are still open; they re-check them |
  | `design.json` and `design.md` | the architect |
  | `r<N>-commit.json` | the engineer; its sha must exist in git |

  A turn that ends without its file gets a reminder. After `nudges` reminders the run blocks.
- **Review:** an IMPORTANT finding counts only if its repro ran. If a round repeats a failure class from the previous round, an architect design step runs. If the class repeats again after that step, or the round cap is reached, the run is capped.
  If Paseo fails to start a reviewer, the supervisor retries the missing slot within the transition retry budget. Review advances after every required reviewer has reported.
- **Handover:** before a fix round, the engineer hands over to a fresh one when:
  - its Claude Code transcript shows at least `handoffTokens` in context, or
  - it has done `roundsPerEngineer` rounds.

  If it writes no `handoff.md`, sup writes one from git status, the diff stat, the last report and the log.
- **Turn tracking:** a turn has ended when the agent is not running and Paseo updated it after sup sent the prompt. A queued prompt starts about 2 seconds after `paseo send`, so until then the agent shows its older update.
- **Watchdog:**
  - A running turn with no activity for `silentMinutes` is cut with an interrupting "continue" prompt. Activity means a Paseo update or a write to the agent's Claude Code transcript.
  - A prompt that has not started a turn after `startMinutes` is sent again; its text is in `prompts/`.
  - After `resumes` resumes of one agent with no new contract file, the run parks.
- **Failures:** a turn that failed on a rate limit, overload or plan limit waits with backoff. A dropped connection is resumed, and counts as a resume. Anything else blocks at once, including a timeout.
- **Concurrency:** one `sup` process works at a time, under `<runs>/.lock`. A dead holder's lock is taken over.

## Configuration: `sup.json` at the project root

Every field is optional. If there is no `sup.json`, the root is the git toplevel.

| Field | Default | Meaning |
|---|---|---|
| `runs` | `.sup/runs` | state and contract files |
| `guard` | none | `{cmd, as, ledger}`: a task ledger with `claim`, `start`, `round N`, `done` and `issue` commands. sup takes the title, cap and paths from it. |
| `exempt` | `[]` | path prefixes a report may name outside the claimed paths |
| `models` | see `src/config.ts` | `{engineer, codex, claude, architect}` × `{small, ordinary, core}` → `{provider, mode, thinking}` |
| `limits` | see `src/config.ts` | `handoffTokens` 200k, `roundsPerEngineer` 3, `nudges` 2, `retryMinutes`, `silentMinutes` 45, `startMinutes` 5, `resumes` 3, `findingsChars` 16k, `cap` 3 |
| `prompts` | generic | the project's own rules: `project`, `read`, `firstRound`, `buildCheck`, `finalChecks`, `commitChecks`, `rules`, `issue`, `reviewBrief`, `reproFile`, `reviewLook`, `architectRead`, `architectResearch`, `architectRecord`, `commitTrailer` |

shadcn-rs's own `sup.json` is at the repository root.

## Paseo facts sup relies on (0.17.6)

- When `paseo run` is called from inside an agent (`PASEO_AGENT_ID` set), it puts the new agent in the caller's workspace and ignores `--cwd`. sup drops those variables and passes `--workspace` itself: a workspace rooted at the project, preferring one named `sup`.
- A failed turn shows `[System Error] ...` as the last assistant message in `paseo logs --json`.
- Claude Code's context size is not in `paseo inspect`. sup reads the provider session id from `$PASEO_HOME/agents/*/<id>.json` and the last `usage` in `~/.claude/projects/<cwd>/<session>.jsonl`.
