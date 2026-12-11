# HEAD-SCROLL-FAILS r1, Claude review (copied by the orchestrator; the reviewer may not write reports)

Verdict: PASS. 23/23 plain and GUI_COLD_CHECK=1 (7.7 s / 8.2 s). Repro file crates/gui/tests/repro_hsf_claude.rs, deleted.

Checked: clock fix scope (replay paths set time through the script, Turn::at only on the live loop, live windows
never set a script — note: Codex found the Scenario-inside-live-setup case, E1); every updated test against
ADR-0048 §1–§4/§12, D266, D257, ADR-0046, D170; `showing` resolves the scroll the way the compositor does;
`shifted()` asserts same node id, new slot, old slot holds key 100; wheel ratchet tightened (≤2 nodes).

Findings:
- [NIT] virtual_list.rs:3792-3808 `rows()` cancels `applied`; add `0 <= drawn - logical < 1/scale` (D257).
- [NIT] clock.rs:421 Turn::at uses ELAPSED.scripted while public scripted() also counts a replay; one rule or a comment.
- [NIT] class 38: under a script field::turn(at) records an instant the turn did not read.

Out of scope (filed by the orchestrator for the architect, extends 976): scroll_to_row(400) on a 10M-row list
draws row 400 at y=0.28125; clicks at y=0.25/0.75/5.0 reach [399, 400, 400].
