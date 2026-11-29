# Prior agents — read-only references for fresh fix agents
Do NOT resume or message the old agents (resuming would make them edit the tree again). Read their records read-only.

How to read:
- Claude subagent transcripts are JSONL in /Users/firegroup/.claude/projects/-Users-firegroup-projects-shadcn-rs/39db7698-b1de-49e7-ab38-ae5d702e2229/subagents/agent-<id>.jsonl. They are large: never read one whole. Use grep -n for a keyword, or jq to pull assistant text, e.g.:
  jq -r 'select(.type=="assistant") | .message.content[]? | select(.type=="text") | .text' agent-<id>.jsonl | tail -200
- Codex (paseo) agents: mcp__paseo__get_agent_activity {agentId, limit:1} gives the final report (full repro code); a larger limit gives earlier steps.
- Coordinator session transcript (all briefs and decisions): /Users/firegroup/.claude/projects/-Users-firegroup-projects-shadcn-rs/39db7698-b1de-49e7-ab38-ae5d702e2229.jsonl (huge; grep only).
- Briefs, findings, reports: /tmp/m10/*.md (progress.md is the log).

## Scroll (ADR-0033)
- old fix agent (rounds ≤13): acad782636334343b
- reviews r13: Codex fe1d0fd8-a88f-4d92-a128-137e87d6b8b0; findings /tmp/m10/wavec-a-codex-r13.md, wavec-a-opus-r12.md
- files: wavec-a-fix-r4..r13.md, handoff-scroll.md

## Clip / dispatch (ADR-0015)
- old fix agent (rounds ≤16): acd16658d386255c4
- reviews: r15 Codex 192be745-e31e-461c-a144-d5e32c7fa2de; r16 Codex c495ccf8-5bca-4bb2-bd12-968ad236bb56, r16 Opus a5d897936f6970aeb
- files: wavec-d-fix-r12..r16.md, wavec-d-r15-report.md, research-dispatch.md, handoff-clip.md

## F1 check/fork (ADR-0034)
- old fix agent (all rounds): ada43bf875b18e76b
- its helpers: a0d6701d18ad78413 (Drop audit + obligations lint), ab8fa47ba28bc6bec (font ids + V2), adbb91d35b4818f44 (LogKey)
- root-cause committee red-team Codex: 2739ffef-3ffc-4e8a-be7c-eea37fa15755
- reviews: r15 Codex d1e84e3c-25ec-49fc-b0c0-919177253f41; r16 Codex 8968f814-7865-4aa4-8292-7059d23ebaa7, r16 Opus ad85eaa41f1cc3057
- files: f1-rootcause.md, f1-design-final.md, f1-fix-r13..r16.md, f1-codex-r15/16.md, f1-opus-r15/16.md, f1-v6-profile.md, handoff-f1.md
- SCROLL r15: agent aa21c065 (r13 fresh) rotated → handoff appended to handoff-scroll.md
- SCROLL: aa21c065995515c55 (r13–r15 start) rotated 2026-11-26; handoff appended to handoff-scroll.md
- SCROLL: aa21c065995515c55 (r13–r15 start) rotated 2026-11-26; handoff appended to handoff-scroll.md
- SCROLL r15+: af90aa14a1bb95587 (fresh). F1b: a51755abfb88885d7. K4a: a36e48c1627f6c9cf.

## K4g signatures + lints (ADR-0028 As built K4g)
- Fix engineer r0–r4 (dead, session closed 2026-11-27 07:33): Claude subagent a010d24b70e9bf43f of session 39db7698-b1de-49e7-ab38-ae5d702e2229 (transcript /private/tmp/claude-502/-Users-firegroup-projects-shadcn-rs/39db7698-b1de-49e7-ab38-ae5d702e2229/tasks/a010d24b70e9bf43f.output — grep/jq only). Progress /tmp/m10/k4g-progress.txt, outputs /tmp/m10/k4g/.
- Reviewers: Codex e605b97b (r1 kept), 78d42f78 (r2 fresh), 777c6472 (r3 fresh hunt); Opus a9e254f7, a224d99f (dead). Findings: k4g-codex-r1..r3.md, k4g-codexh-r2/r3.md, k4g-codexh3-r3.md. Briefs: k4g-review-r1..r3-brief.md, k4g-fix-r1/r2.md.
- r4 finisher (2026-11-27, this session): a8865c9d92fc3cf3b.

## K4e node identity (ADR-0026 As built K4e)
- Fix engineer r0–r2 (dead): a200d3fc7ef5374a6 of session 39db7698 (same tasks dir). Progress /tmp/m10/k4e-progress.txt; logs k4e-r1-*.log, k4e-r2-*.log.
- Reviewers: Codex cbc2816d (kept), df5d0a02 (r2 fresh); Opus a4f58022 (dead). Findings k4e-codex-r1/r2.md, k4e-codexh-r2.md. Briefs k4e-review-r1/r2-brief.md, k4e-fix-r1/r2.md.
- r2 verification finisher (2026-11-27): a4a9243c8aa1f40a4. Architect design step requested (r2 repeated class 8).

## K4d presence
- Engineer (dead): a783b2878a339fd05 of session 39db7698. Progress /tmp/m10/k4d-progress.txt, design /tmp/m10/k4d-design.md. Reactive part (D037) done; wiring staged until K4g closes.

## K4g
- Fix engineer r0–r4 (dead): a010d24b70e9bf43f, session 39db7698-b1de-49e7-ab38-ae5d702e2229.
- Reviewers: Codex e605b97b (r1 kept), 78d42f78 (r2 fresh), 777c6472 (r3 fresh hunt → k4g-codexh3-r3.md); Opus a9e254f7, a224d99f (dead).
- r4 finisher: a8865c9d92fc3cf3b, session 3e2e026e-53ec-422b-ae9a-10ac372aa579.
## K4e
- Fix engineer r0–r2 (dead): a200d3fc7ef5374a6, session 39db7698. Reviewers: Codex cbc2816d (kept), df5d0a02 (r2 fresh); Opus a4f58022 (dead).
- Architect D039: ab699aec4e4e4726a (session 3e2e026e). Finisher: a4a9243c8aa1f40a4 (session 3e2e026e).
## K4d
- Engineer (dead): a783b2878a339fd05, session 39db7698.
- K4e r3 (peer shape) engineer: a03824fea4ecdf44b, session 3e2e026e. Architect peer-shape: ad19a98a4dab8df5a. D039 finisher: a4a9243c8aa1f40a4.
- K4d resume engineer: ab34a87912b960440, session 3e2e026e.
- K4d r3 (one gate, D044) engineer: ae010b2e2e4a3d448, session 3e2e026e. Architect D044: a4c8b9c9fa4e8bad3.
- K4d reviewers: r1 Codex 097da751, Opus a4896146; r2 hunt Codex 9637f222, Opus a2764e16.
- K4e r3 reviewers: verify Codex df5d0a02-b067-49a3-9bef-338e1a0ff1d2, hunt Codex 82f8e3f5, Opus a5899b57.
- L2 r1-r3 engineer: abd9bf5105ea72845, session e5068867 (handoff docs/m10/handoff-L2.md). Architects: D084 aff9c7269c191a676, D091 a40f8e6c21f515f7e. Perf-DX D092 a208abb0e4f954e43. Reviewers: r1 Codex dd8eba38-0359-4bbd-baff-5b23f1d59144, r1 Opus ab939ad975bfc19ac; r3 Codex 23979b75-f571-4b58-8e9f-e2a6860dbc72, r3 Opus a3f8b7cfbf20d5c92. Briefs docs/m10/l2-review-brief.md, l2-r3-review-brief.md, l2-r4-brief.md.
- K4GREEN r1-r2 engineer: ac095c25018db0505, session e5068867. Reviewers: Codex 3e8ec4d2-8e38-412e-aee3-b6365436cc92, Opus af5255e95e2e516cd. Brief docs/m10/k4green-review-brief.md.
- S9A engineer: a08f9bc722e1aab0e; reviewers Codex c5ba6b31-55b8-4638-bc19-6fab98453dff, Sonnet a47732a3c97913484. Committed 25f5c21.
