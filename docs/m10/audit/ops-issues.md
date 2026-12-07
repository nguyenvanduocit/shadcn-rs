# Operational / process audit — orchestration of M10–M17 (2026-11-24 → 2026-11-27)

Sources: `/tmp/m10/progress.md` (times local, UTC+7), `.claude/guard/{ledger.json,log.tsv}`,
`docs/{issues,decisions}.tsv`, `git log`, orchestrator transcript `39db7698-….jsonl` (timestamps UTC).
Mining scripts: `/tmp/m10/audit/scripts/{mine.py,notes.py}`. Counts from heuristic greps are marked "≈".

## Headline numbers

| Metric | Value | Source |
|---|---|---|
| Orchestrator session cost | **$2,227.99** (Opus 5.5 $2,099.38, Fable $94.95, Sonnet $33.57, Haiku $0.09) | last `cost-state` record in 39db7698 |
| Paseo-reported orchestrator cost | $2,639.15 (`lastUsage.totalCostUsd`, agent de7481cc) | e3e32d3f transcript |
| Codex (paseo) cost | not recorded anywhere found | — |
| Session wall / API time | 72.4 h / 51.9 h; 133,571 lines added, 44,939 removed | `cost-state` |
| Background agents notified | 213 distinct agents, 784 notifications: 703 completed, **57 failed, 21 stopped, 3 killed** | task-notifications |
| Context compactions of the orchestrator | **19** | "continued from a previous conversation" |
| API errors in the orchestrator itself | 55× 429 rate_limit, 9× 401 auth (revoked OAuth) | `isApiErrorMessage` |
| Guard denials | 144 (82 cargo limit, 49 protected path, 13 tagging/role/cap) out of 433 log lines in ~16 h | log.tsv |
| Issues filed | 39, **0 closed** | docs/issues.tsv |
| Reviewer verdicts in progress.md | Codex 70 FAIL / 1 PASS; Opus 30 FAIL / 11 PASS; Sonnet 3 FAIL / 15 PASS; Fable 5 FAIL / 1 PASS | progress.md |

---

## 1. Three debt tasks looped 18–19 rounds each (largest cost)

**Evidence**
- Ledger: `F1 round 19 cap 19 "Over cap since r3"`, `CLIP round 18`, `SCROLL round 18` (cap raised 17→18 by EM then PM, `cap_log`).
- Wall time: CLIP started 11-24 14:27 (progress.md:133) → done 11-26 16:37 (≈50 h). SCROLL 11-24 14:32 (:136) → 11-26 19:49 (≈53 h). F1 11-24 16:39 (:144) → 11-26 16:21 (≈48 h), then F1b (its successor) to 11-27 00:20 (+8 h).
- Review runs: ≈ 2 reviewers × (19+18+18) ≈ 110 review agents + ≈55 fix rounds. 73 finished Codex agents were archived on 11-25 alone (:214). The three long-lived engineer agents woke 48, 61 and 48 times (8, 8, 5 early terminations).
- Per-round important-finding count (Codex+Claude) does **not** converge:
  - F1: r1 9+3, r2 8+1, r3 7+1, r4 6+2, r5 4+1, r6 7+0, r7 6+1, r8 4+2, r9 6+1, r10 4+1, r11 4+1, r12 5+1, r13 4+0, r14 7+1, r15 5+1, r16 2+1, r17 hunt 5+3, r18 hunt 3+0, r19 hunt 4+1 (progress.md:158–326).
  - CLIP: r1 6+2 … r14 5+2, r15 6+2, **r16 8+5** (:277), r17 4+2.
  - SCROLL: r1 7+2, r3 9+4, r5 8+1, r6 9+1, r8 6+2, r11 4+3, r13 5+2.
- The design was rewritten repeatedly instead of converging: F1 went suspension → doom-and-rerun (:208) → no-rerun after research (:225) → teardown T0–T5 (:231) → E1–E3 (:237) → ADR-0034 (:260) → closed at cap, superseded by ADR-0035/F1b (:327). SCROLL: ADR-0032 (:203) → superseded by ADR-0033 one-producer (:224).
- Reviewers flagged "same class again" (:231 "teardown ordering again", :235 "same class again", :264 "Root: opt-in per site", :326 "class reopens each round → change of approach needed").
- User frustration: "lâu quá ha" (11-24 10:01Z), "lâu thế nhỉ" (11-25 13:14Z), "hiện tại đã hơn 13 lượt rồi?" (11-25 14:38Z), "review qua loại mãi thế được" (11-25 16:39Z), "quá lâu, tôi tắt rồi" (11-26 09:37Z).

**Root cause**
1. The round policy itself flipped four times mid-flight: cap 3 (:7) → "important issues: no round cap" (11-24 19:54, :160) → "fix thoroughly, no deferral" (11-25, :251) → round caps + guard (11-26, ledger). F1 was "over cap since r3"; the no-cap rule turned every important finding into another round.
2. Fresh hunters each round search an open-ended surface ("any isolation hole") with no closure criterion; a hunt always finds the next variant. Root-cause/research phases were only introduced at r9 (:223) and r14 (:257), after ~10 rounds of point fixes.
3. The same engineer agent ran 13–16 rounds with ever-longer context until the 11-26 "fresh agent after 3 rounds" rule (:282).
4. Three cross-cutting redesigns (fork isolation, dispatch/hit, scroll ordering) ran in parallel on the same files (engine.rs, compositor, window.rs), so each changed the others' ground (see §2).

**Fix**
- Freeze the round policy per wave in the ledger; never change it for running tasks.
- A task whose round-2 findings are in the same class as round 1 goes straight to a design step (architect + research note + falsifiable acceptance list) before round 3; reviewers then check against that acceptance list, not an open hunt.
- Hunts have a closure criterion: a class is closed by a shared mechanism plus a fault/mutation oracle; after that, new variants of the class become issues, not rounds.
- Never run two redesigns that touch the same engine files in parallel.

## 2. Shared working tree: agents break each other's builds; long-uncommitted, mixed commits

**Evidence**
- ≈77 of 773 agent result reports (10%) describe working around a tree broken by another agent ("mid-edit", "doesn't compile because …", "/tmp copy", "waiting for the build"): 17 on 11-23, 20 on 11-24, 20 on 11-25, 14 on 11-26. Examples:
  - "the main tree's `window.rs` currently doesn't compile (another agent's change), so I ran these on a `/tmp` copy of HEAD" (11-24 03:13Z).
  - "Builds twice stalled on other agents' mid-edit layout files; I waited" (11-24 03:23Z).
  - "The gui build was broken by the scroll agent's work in progress … It compiled about 10 minutes later" (11-25 02:12Z).
  - "Waiting for the build to come back (another agent's logged-cell change is mid-edit)" (11-25 23:13Z).
  - progress.md:87 "Workspace manifest broken by D1 mid-creation"; :105 "verdict not run: build broken by D1 fix"; :135 "pretty mid-edit breaks build"; :138 "cold verify still owed"; :331 "Blocked: gui compile broken by F1b mid-conversion"; :352 "Main tree broken by K4b mid-edit".
- Verifications deferred and some never done: V2 cold re-run "owed" (:138, :119 never closed in log); F1 "idle run pending" (:270, never recorded).
- No code commit for **46.5 h** (dd695df 11-24 18:10 → e7c9e49 11-26 16:37); hook warned "215 uncommitted paths, 40h since commit" (:305). Now 37 uncommitted paths since 7067ef0.
- Mixed commits: de6df25 (K2) carries V2's focus edits (:112); 1b5983b (V2) carries K4a's app.rs edits (:140); a1b57aa (V3) carries D1's Cargo.lock (:113); 38e0cf4 (K4b) "includes K4c WIP in list/" (:360); e7c9e49 is a CLIP+F1+SCROLL checkpoint with "known red = scroll r15 repro; primitives/shadcn not run, user stopped long run" (:329).
- Claim conflicts needing EM grants: K4b refused claims held by F1b (D015, :355); K4g asked for edits in K4e's paths via cross-session messages (11-26 19:07Z, 19:13Z, D018).

**Root cause** One working tree, one target dir, path claims at file granularity while engine files (engine.rs, layout/mod.rs, compositor/mod.rs, window.rs) are shared by every task; a WIP edit in any of them breaks every crate build. Worktrees were ruled out (memory "work in main checkout").

**Fix** Give each engineer an isolated copy for compiling (worktree or `git archive HEAD` + own files, as agents already improvise) and land into the main tree only at green; or enforce "tree compiles at every tool-call boundary" by having engineers stage multi-file breaking changes in a scratch module behind a cfg. Commit each task at its green review (not wave checkpoints) so blame and revert stay per task.

## 3. Rate limits, session ends and account switches

**Evidence**
- 429 waves cutting all running agents: 11-24 09:46 (5 agents, :52), 10:56 (5, :71), 16:35 (3, :141), 22:32 (3, :161); 11-25 "rate-limited until 13:30" (:202), "until 13:00" (:206), "until 00:30" then account switch (:260–261); 11-26 "resume lại mấy agent vừa bị lỗi bởi rate limit" (user, 13:47Z).
- "Out of tokens" pause 11-24 11:50–12:37 (:88, :98).
- Orchestrator session ended/restarted 7× between 11-24 23:15 and 11-25 00:50 (:167, :170, :172, :178, :185, :188) and again :250.
- 57 subagent runs ended "failed" (terminated early by API error) + 21 "stopped"; each resume carried "restore revert-proofs first / leftover-revert check" (:52, :161) because a cut agent can leave a revert-proof edit in the shared tree.
- ≈20 manual "continue/tiếp/retry" nudges from the user in the window.
- 9× 401 "OAuth token revoked" (11-23).
- Wait time attributable (lower bound): ≈2.5 h + 0.7 h + 0.8 h of full stop, plus per-wave resume overhead.

**Root cause** Up to 3 Opus agents + 2–4 Codex reviewers + orchestrator on one account's 5-hour budget, with long-context Opus agents (each fix agent ~300–370k tokens context per notification).

**Fix** Budget rounds against the 5-hour window (cap concurrent Opus to 2 when a wave runs long); make every agent's edits restartable (no revert-proof edits left in the tree — do revert proofs in a scratch copy); use a cron/heartbeat that auto-resumes on reset instead of user nudges.

## 4. Caps are nominal; first-round findings are not dropping

**Evidence**
- Wave 2 caps were raised on 4 of 5 closed tasks: F1b 3→5 up front, K4b 3→4→5 ("regression of round-1 finding A"), K4c 3→5, K4g 3→4 (ledger `cap_log`, log.tsv 01:06, 01:18, 04:41, 07:18). Only K4a closed at 3.
- First-round important findings, wave 1 (11-24): K2 6+1, D1 8, V3 5, M15-list 4, F1 9+3, CLIP 6+2, SCROLL 7+2, ADR-0026/28 13+15, ADR-0027 6+8. Wave 2 (11-26/27): K4a 3+1, F1b 4+0, K4b 4 (Codex), K4c 4 (Codex), K4g ≈7 (Codex), K4e 5+1. Median ≈5 per first round in both waves: no downward trend.
- K4e r2 is again FAIL with 6 new items (:369) while K4d already holds 7 filed issues.

**Root cause** Engineers self-report "done" without the adversarial checks reviewers apply (cold check, fork/panic edges, perf scale); the same classes (ordering, ownership across worlds, cold-check blind spots, O(n²)) recur per task.

**Fix** Turn recurring reviewer classes into an engineer pre-flight checklist and standing tests (docs/failure-classes.md exists untracked — wire it into the engineer brief and make the guard require a checklist line per class in the "done" report). Track first-round count per task in the ledger as the process KPI.

## 5. Machine load and disk invalidate measurements and builds

**Evidence**
- Load averages reported by agents: 44–46 (11-22/23), 30–77 (11-25 22:33Z), 55, 110 (11-26 14:32Z, teardown run "sat for 26 minutes in layout setup"), **243** ("from other projects' release builds", 11-26 15:00Z, K4a timing discarded).
- Perf gates measured under load, "idle run pending" never closed (F1 V6, :270–271); flaky timing tests attributed to load (11-25 13:49Z, 11-26 17:16Z); `compose_alloc` cold pass 140–212 s.
- Disk full ×4: 11-23 (three times, 37 GiB of .o files, down to 359 MiB), 11-26 swap growth (:281); target moved to external volume.
- Guard cargo limit denied 82 cargo calls; before the 11-26 fix it counted cargo processes of **other repos** (:319 "cargo counts only this repo (lsof cwd)").

**Root cause** Agents, reviewers' repro builds and other projects share one M4 with no scheduler; `CARGO_BUILD_JOBS` was only lowered after disk-full.

**Fix** A single build queue (one cargo per worktree, FIFO) and a dedicated "quiet window" slot for perf gates that the guard grants exclusively; record load with every perf number and reject runs above a threshold.

## 6. Reviewer asymmetry and reviewer-side churn

**Evidence**
- Codex FAIL 70 / PASS 1; Sonnet PASS 15 / FAIL 3 — almost every Sonnet PASS was paired with a Codex FAIL that was verified real (e.g. V3 r1/r2 :89–90/:106–107, M15 list r1/r2 :99/:124, D1 r2 :109–110, K4a-lint r1/r2 :121/:129). Opus PASS 11 (also paired with Codex FAIL at F1 r6, r13, CLIP r3, r4, SCROLL r4).
- OpenAI cyber filter blocked ≈8 Codex launches: CLIP r15 (:263), F1 r15 Astra twice + retry 3 (:272–273), F1 r16 twice + verifier 8968f814 (:286), F1 r19 hunt, F1b r2 hunt (compaction summary 11-26 16:03Z). Workaround = rewording briefs ("PoC"→"repro test", drop "after free", "mutant", "inject").
- Fable dropped for cost by the user (11-24 11:47, :86).
- Reviewer leftovers: "Workspace clippy blocked by reviewers' repro_ files" (:322); leftover repro/test files removed by hand (:349); untracked `crates/gui-derive` left by F1 (:324). (Current tree: no `repro_*`/`poc_*` files.)
- K2 and other agents blocked on a Bash permission prompt needing the user (:43, :82).

**Root cause** The Claude side runs cheaper/lower-effort models and reads, Codex runs and builds repros; Sonnet adds cost but rarely changes the verdict. Brief wording triggers the OpenAI filter.

**Fix** Keep a filter-safe brief template (vocabulary list) as the only brief source; drop Sonnet as a reviewer (use it only for verify passes); require reviewers to write repros under a reviewer-owned dir excluded from workspace builds (e.g. `/tmp/m10/repro/<tag>` crate pointing at the workspace by path).

## 7. Guard friction

**Evidence** (log.tsv, 11-26 15:06 → 11-27 07:18)
- 49 protected-path denials, 30 of them in the first two hours of rollout (15:xx–16:xx), hitting main, EM, engineer, architect and general-purpose agents on Bash commands; protected-path check was later rewritten to "shlex segments, deny only writes" (:319) — i.e. earlier denials included reads.
- 82 cargo-limit denials (53 engineer, 16 reviewer, 4 main, 9 untagged), see §5; "build-limit regex also matches the word in heredoc text" (:333).
- Role denials: "you are engineering-manager; you cannot act as architect/engineer" ×3; "KNg/KNe is not started" ×2; "F1 round 20 is above its cap 19" ×1 (correct).
- 33 DECIDE records (D001 is "test-probe", :312) — 38 decisions in 18 h, 20 of them EM execution/process calls, each an extra agent launch.

**Root cause** Guard shipped without a test suite against the real command mix (33/33 test added only after, :319); cargo detection by process name.

**Fix** Keep `/tmp/m10/guard-test.py` as a regression suite in the repo and replay the last day's Bash commands through it before each guard change; let a build-queue tool (not a deny) serialize cargo; batch EM decisions per wave tick rather than one agent per decision.

## 8. Issue backlog grows, never drains

**Evidence** docs/issues.tsv: 39 rows, all `open`, 0 closed; 7 assigned to K4d (systemic queues, P2 arch …), 5 F1 issues moved to F1b, 9 to M13, 6 to M11. "Deferred" findings become the next task's first-round findings (K4g r1 Codex: "This extends the taken-queue issue in docs/issues.tsv").

**Root cause** Closing over cap = filing, with no owner round reserved.

**Fix** Each task's brief imports its inherited issues as acceptance items, and the guard refuses `done` while an inherited systemic issue is still open.

## 9. Orchestrator context and reporting overhead

**Evidence** 19 compactions; recurrent "SESSION RESTART" with re-reading progress.md; user asked for outcomes only ("đừng nói nhiều, hãy nói về outcome", 11-26 13:26Z) and "được bao nhiêu phần rồi" (19:21Z). Cross-session steering from another paseo session (agent 0a5a8438) that also committed docs 6b16213 mid-wave (:166–170).

**Fix** Keep orchestrator state in the ledger (machine-readable) and progress.md as outcomes only; route other sessions through the guard (`[guard:adhoc]`) instead of direct messages to engineers.

## 10. Rule slips by agents (small, recurring)

`sed -i` / heredoc appends despite the edit-only rule: 6 occurrences (:42, :65, :91, :135, :162, :241); `git stash` used once by the orchestrator while agents ran (:62); whole-file `rustfmt` on shared files (:265). No damage recorded, but each forces a check of the shared tree. Fix: the guard already blocks protected paths — add a deny for `sed -i`, `>>` into tracked files, `git stash`, and `rustfmt <file>` outside `cargo fmt --all` at gate time.

---

## Ranking by cost

1. Looping rounds on F1/CLIP/SCROLL (§1): ≈150 h agent wall, ≈165 agent runs, most of the $2.2k Opus spend; policy flips are the root.
2. Shared-tree breakage + no per-task commits (§2): ≈10% of reports blocked or degraded, deferred verifications, 46.5 h with no commit, mixed commits.
3. Rate limits / session ends (§3): ≥4 h full stops, 78 cut agent runs, ~20 user nudges.
4. Nominal caps, flat first-round findings (§4): every wave-2 task but one needed a raise.
5. Machine load / disk (§5): perf gates unmeasurable at load 55–243, 4 disk-full incidents.
6. Reviewer asymmetry and filter churn (§6), 7. guard friction (§7), 8. backlog (§8), 9. orchestration overhead (§9), 10. rule slips (§10).
