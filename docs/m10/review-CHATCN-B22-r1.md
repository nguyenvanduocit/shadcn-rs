# CHATCN-B22 r1 QA (Claude): FAIL, 5 IMPORTANT families (8 repros)

The 8 repros live in one file (`repro_b22.rs`, since deleted). All 8 failed both plain and with `GUI_COLD_CHECK=1`.
Line numbers are as of the review.

## IMPORTANT (fix all in r2, each with a test that fails without the fix)

1. **Every action button waits for the app's state to change, and stays dead if it doesn't (class 10, systemic).**
   - Code path: `writing/parts.rs:27-65` `InFlight` releases only on a change of the watched state.
   - Sites:
     - doc-chat-split: Send (`:677-702, 719-732`) and Retry (`:675, 843-853`).
     - deck-generator: Try again and Regenerate (`:1278-1302, 1609, 1665`), Generate (`:1294, 1391-1401`), and the
       layout picker (`:1286-1292, 1645-1656`).
     - Retry in suggest-changes (`:664`), meeting-summary (`:542`), enhanced-notes (`:415`), tone-controls (`:293`) and
       summary-length (`:190`).
     - translate: Retry and Translate again (`:271-281`).
   - Repros: Send answered with the same status and a new error sent 1 of 3. A doc Retry that failed again the same
     way reported 1. A slide Try again that failed with a new message reported 1. A Generate the app refused reported
     1.
   - Fix: import `crate::evals::scores_parts::OnePress` (now `pub(crate)`) and use `run` for every action the app
     answers. Delete `InFlight`, or keep a take-style guard only for decisions (Keep or Undo of an inserted block, and
     Insert). For Send, gate Enter only while `on_send` runs; a separate "awaiting accept" flag may clear the draft
     and chips. Test two cases: the same state again, and a new error under the same status.
2. **suggest-changes: Undo can undo a different change than the one just decided (class 24).**
   - Code path: `:810-826` calls `decide_now` without pinning, `active` (`:593-606`) moves on, and Undo (`:851-854`)
     acts on the new active change.
   - Repro: accept c1, reject c2, then Undo. Result: c1's Accept is undone, not c2's Reject.
   - Fix: a bar decision pins `asked` to that id, so the bar stays on it with Undo. Undo acts on the change named in
     the bar.
3. **suggest-changes: a decision carries over to a change whose text changed (review state not keyed by value).**
   - Code path: decisions are `BTreeMap<id, Decision>` (`:175, 609-625`), applied by `:363-380` and `:194-208`.
   - Repro: accept c1 "use", then the assistant revises it to "will never use". The bar shows it as Accepted, though
     no one reviewed the new text.
   - Fix: store a fingerprint of (kind, from, text) with each decision. A mismatch reads as Pending and is cleared in
     the model. Change `SuggestDecisions` as needed.
4. **side-by-side-translate: a streamed translation drops keyboard focus (class 8).**
   - Code path: each side is a `dynamic_view` keyed on the whole pair vector (`:362-369`), which rebuilds every focus
     stop (`:179-213`).
   - Repro: Tab to s2, then s2's target arrives. Focus becomes `None`.
   - Fix: build the stops in an `each` keyed by pair id outside the text, with a reactive `text_spans` binding, as
     suggest-changes does.
5. **tone-controls shows the previous passage's rewrite (class 9).**
   - Code path: `last` (`:274-286`) is only updated when a rewrite is ready.
   - Repro: a new passage still shows "Old passage rewrite.".
   - Fix: a watch on `original` resets `last` and clears `show_original`.

## Windowing (fix in r2)

- No list in this batch is the windowed list. The guide requires every list in a layout to be windowed, transcripts
  included.
- deck-generator filmstrip (`:1035-1121`): mounts a full `slide_view` per slide, the B20 filmstrip failure.
- deck-generator outline (`:924`).
- doc-chat-split: a `TextField` per document block (`:783-787`) and every message (`:803-807`).
- Fix: window these, or build thumbnails only near the viewport. If you need a horizontal list window, file that as
  an engine gap (issue 597 exists).

## PLAUSIBLE (fix where cheap, else file)

- An app that drops the `DeckExportJob` leaves Export stuck in Running for good. Add Cancel, or retire the job.
- enhanced-notes: a line being edited ignores newer data, and blur saves over the newer line without checking the base
  it started from.
- meeting-summary: decisions, actions and questions share one id space (`:457-459, 343-353`).
- summary-length paragraphs are keyed by their text (`:354`), so equal paragraphs collide; an empty paragraph's key
  is `""`.

## NIT

- tone-controls: Replace and Keep have no guard.
- summary-length: a chosen id that left the levels comes back if it returns.
- deck-generator: Insert can be pressed twice.
- meeting-summary: strip marks show a pointer cursor without `on_seek`.
- `InFlight` duplicates `OnePress`; import it instead.
