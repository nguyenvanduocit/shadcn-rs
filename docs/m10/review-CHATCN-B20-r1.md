# CHATCN-B20 r1 QA (Claude): FAIL, 9 IMPORTANT

Each IMPORTANT finding had a repro run plain and with `GUI_COLD_CHECK=1` (PoC deleted). Fix #1, #2 and #6 first: they
are the safety ones. Line numbers are as of the review.

## IMPORTANT (fix all in r2, each with a test that fails without the fix)

1. Lookalike check bypass through URL userinfo. `parts.rs:117-121` (`host_of`), used by `sensitive_action_gate.rs:216-230`.
   `https://shop.example:1@evil.test/pay` gives host `shop.example` (real host `evil.test`), so `check_site == Match`
   and a Send gate confirms on one click. Fix: parse the authority: drop through the last `@` before the first `/?#`,
   handle IPv6 `[..]`, strip the port, trailing dot; or treat any `@` in the authority as Mismatch. Test userinfo, port,
   trailing-dot and backslash forms.
2. Keyboard hold-to-confirm is inverted. `sensitive_action_gate.rs:733-751`. A single Enter tap confirms a Pay after
   1.2 s with nothing held; holding Enter (auto-repeat key-downs) toggles the hold off and on and never confirms. Fix:
   while holding, ignore further Enter/Space key-downs; release only on Escape, blur or pointer. File the missing key-up
   or repeat flag as the gui contract gap (see issue 571) but do not let the workaround break the safety property.
3. The gate confirms after its deadline. `sensitive_action_gate.rs:325-332, 357`: `open` reads `now`, refreshed only by
   the 1 s tick. `expires_at` = mount + 1.5 s; at 1.9 s confirm still works. Fix: compare `clock::wall_time()` with
   `expires_at` in `confirm`, `start_hold` and the hold timer's callback; schedule a tick at the deadline.
4. form_fill_review: "Looks right" carries over to a new value (`:297-306` prunes by id only; check button `:714-733`).
   Check `42.00`, agent changes it to `4200.00`: nothing left to check and submit sends it unreviewed. Fix: key `checked`
   by (id, value), or clear the check when the value changes.
5. form_fill_review: an edit overrides a later agent value (same prune). Edit `Ada` to `Adax`, agent sets `Grace`: "was"
   shows `Grace` struck and submit sends `Adax`. Fix: store the base value with the edit; drop or flag the edit when
   the field's value changes.
6. form_fill_review: a secret shown in clear. (a) `:676-683` a field that becomes secret while edited shows `f.value` in
   the struck "was" line. (b) `:734-757` the source panel shows a secret field's quote and highlight verbatim. Fix: gate
   or mask both on `secret`; drop edits and close the editor when a field becomes secret.
7. form_fill_review: after the site rejects, the form cannot be submitted again (`:316`, `:328` allow submit only in
   Review). The doc's States preview: "Fix the date, then submit again", "Fix 1 field the site rejected". Fix: in Error,
   submit is allowed once every rejected field is edited; add that hint.
8. Double presses report twice: gate Retry (`sensitive_action_gate.rs:485`), parallel_tabs Retry and Take over (`:477`,
   `:489`). Fix: a per-id guard lifted when that tab's (or the gate's) status changes, as the gate's `answered` does.
   PLAUSIBLE same class, fix too: agent_browser_frame Take over / Hand back (`:414`, `:426`, `:668`).
9. action_filmstrip follows new steps without `live` (`:166-169`, the default `NEWEST` sentinel). Not live, 3 steps at
   `3/3`, add one: `4/4`. Fix: resolve the default to a concrete index at mount (or at the first step when mounted
   empty); only `live` follows.

## Windowing (issue 576)

- DOM action log: acceptable as filed (light text rows, tens to a few hundred).
- Filmstrip: NOT acceptable. Each frame calls `screen.render()`, so a 200-step run mounts 200 screens. Window the strip,
  or render thumbnails only for frames in the viewport plus a margin. If the windowed list has no horizontal axis, file
  that as an engine issue and do the viewport-only rendering in chatcn.

## PLAUSIBLE (fix where cheap, else file)

- set_of_marks: spotlight moves and Enter/Space choose while marks are hidden or status is Loading/Error
  (`:228-246`); hidden means not activatable (guide).
- action_filmstrip: arrow/Page/End move the selection off-screen in the overflowing strip (scroll it into view); the
  listbox has no active descendant.
- form_fill_review: the editor stays open when the status goes to Submitting/Submitted; Save then writes an edit that is
  never sent (`editor`, `:818`).

## NIT

- dom_action_log: a failed Navigate gets no row and its error is never shown (`:205-207`).
- dom_action_log empty state lacks the doc's second sentence.
- The gate's site row shows the lock glyph for `http://`.
- Issue 575 (copied helpers): make them `pub(crate)` in their home module and import them, per the guide, instead of
  copying (research's follow, observability parts); the home modules are committed and unclaimed.

## r2 verify (Claude): FAIL, 1 new IMPORTANT in a fix's own code path

Fixed: #1, #2 (a tap or a slow double tap never confirms; real auto-repeat confirms once), #3, #4, #7, #8, #9, and
the filmstrip windowing (300 steps, never 40 or more screens mounted). Issue 575 is confirmed resolved. The gallery
test passes plain and cold.

Not fixed (changed): #5 and #6. Saved edits and the masking work, but an open editor panics when its field's value
changes, or when the field turns secret.
- Code path: `form_fill_review.rs:903` (the editor body reads the row item untracked to seed its draft). The agent's
  write updates the row's item signal (`gui/src/component/control.rs:506`) before the close watches (`:328-354`)
  unmount the editor, so the debug stale-snapshot check panics ("stale snapshot in `show`").
- Class 27.
- Repro: open the editor, type, then the agent sets a new value (or makes the field secret). The test panics, plain
  and cold.
- Fix: take the draft's start text in `start()` (store `(id, start)` with `editing`) so the editor body reads no row
  snapshot. Add both scenarios as regression tests.
