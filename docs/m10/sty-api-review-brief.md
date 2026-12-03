# STY-API review brief (port lane: one Codex review, IMPORTANT findings only, cap 2)

**Task.** Read `docs/m10/sty-api-brief.md` (work list, acceptance, and the engineer's "Round 1 verification" and
"Follow-up verification"). Background: D185 (React is the reference), D186 (Design fields), D191 (message scroller
opening), `docs/m10/styles-brief.md`.

**Orchestrator rulings (do not re-open).** 330 → engine issue 290; 331 → issue 311; 329 → engine issue 363; rounded
bar corners → issue 362. The twelve 357/359/360 fields were approved as D186 residuals; STY-MIRA wrote them in
`crates/shadcn/src/design*` (out of scope here except that their readers are correct). STY-API owns only its own rows
in `floor.tsv` and `baseline/{vega,nova,maia,lyra}.tsv`.

**Scope.** STY-API's uncommitted changes in its claimed files (`python3 .claude/guard/guard.py status`): components
under `crates/shadcn/src`, `crates/shadcn/tests`, `crates/shadcn/examples/docs`, `crates/shadcn/verdict` scripts and
react fixtures, `docs/api/shadcn.txt`. Out of scope: `crates/chatcn`, `crates/gui`, mira values.

**Rules.** Read-only. Repros go in a new `crates/shadcn/tests/repro_api_<tag>.rs`, deleted before you report. No stash,
restore, reset, clean, `checkout --`, branches, worktrees, /tmp or another target dir. Narrow tests, plain and with
`GUI_COLD_CHECK=1`. Verdict reruns only on one or two pages, `VERDICT_PORT=5750`. No `score.py --measure`.

**Report IMPORTANT findings only** (breaks app behaviour or data, a D185/D186/D191 rule, or a floor), each with code
path and a repro you ran. Probe:
1. **Verdict change (359).** Clipping at the specimen border box: can it hide a real native or React difference (ink
   that React paints outside the box, a focus ring, a shadow)? Interiors were shown identical; check one shadowed or
   ringed demo in both backends.
2. **Combobox** editable chips and inline input: selection, removal, keyboard, focus return, form value, disabled
   state; does an edit round-trip lose state or remount?
3. **Message scroller (D191).** Explicit peek on overflow, short transcript, no peek; a later append, a resize and a
   style switch keep the scroll anchor.
4. **Readers of the new fields.** Each reads its field (no hardcoded vega value left), follows a live style switch,
   and vega pixels are unchanged on its pages.
5. **Chart** independent axis/tick/grid API and the switch tracked-restyle fix (361): no extra bindings per row or
   point; no backward-compat shims; the API snapshot matches.
6. **Floors.** No floor was lowered; every raised row is backed by a verdict report. Explain the falls the brief
   reports: MessageScrollerPreviousContext fell under its floor after the D191 change (vega 64.6 vs 69.5, nova 65.2
   vs 70.4; mira 89.2 → 64.6). STY-MIRA also saw mira CalendarSystems 99.7 → 0 (native 436 vs React 424 px) and
   FieldSliderDemo 63.6 → 42.0 (60 vs 57 px) on the shared tree. For each, find whether a STY-API change caused it
   (code path + the before/after demo), and whether the new behaviour is closer to React. A fall caused by this
   task that is not closer to React is IMPORTANT.

**Verdict:** PASS, or findings. Write `docs/m10/sty-api-review-codex.md`.
