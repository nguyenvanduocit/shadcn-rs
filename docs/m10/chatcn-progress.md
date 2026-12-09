# chatcn progress

Order: F, then batches in chatcn-batches.tsv order, at most 3 CHATCN tasks active (D184). Brief for all batches:
[chatcn-batch-brief.md](chatcn-batch-brief.md). Elements committed: 3 + 14 + 9 + 19 + 16 + 29 + 19 + 10 + 15 + 17 + 8 + 7 + 8 + 17 + 19 + 20 + 19 + 14 + 20 + 9 + 27 + 9 + 8 + 10 + 18 + 26 + 19 + 19 + 10 + 21 + 12 + 18 + 18 + 18 = 525 of 847 (plus the 3 primitives;
thinking-indicator counted once).

| Task | Elements | Status | Commit |
|---|---|---|---|
| CHATCN-F | foundation, gallery, Menu/Popover/Dialog, send-button, thinking-indicator, tool-call | done (3 rounds) | 5357debb |
| CHATCN-B04 | Content (14) | done (2 rounds) | 782e6fc4 |
| CHATCN-B07 | Planning (9) | done (3 rounds, EM +1) | d495fc32 |
| CHATCN-B01 | Conversation 1 (20) | done (2 rounds) | f7e07737 |
| CHATCN-B05 | Agents 1 (16) | done (2 rounds) | 3ddceae1 |
| CHATCN-B03 | Composer (29) | done (2 rounds) | 23aca60f |
| CHATCN-B02 | Conversation 2 (19) | done (2 rounds) | 1a53db93 |
| CHATCN-B06 | Agents 2 (15) | done (2 rounds; one ScheduleZone with DST rules, shared with schedule-send) | cde10805 |
| CHATCN-B08 | Runs (10) | done (2 rounds) | de312467 |
| CHATCN-B09 | Code 1 (17) | done (2 rounds) | 171038c4 |
| CHATCN-B11 | Research (8) | done (3 rounds, EM +1 D206; ambiguity-aware shared rebase) | 059e1f99 |
| CHATCN-B13 | Generative UI (19) | done (2 rounds; in-flight guard under controlled status, id keys, one resolver entry with limits, ISO 4217 minor units) | see git log |
| CHATCN-B12 | Workspace (7) | done (2 rounds) | dd61b63d |
| CHATCN-B14 | Playground (8) | done (3 rounds, EM +1 D208; save answers guarded by an edit revision; equal-text rewrite after adoption filed) | see git log |
| CHATCN-B10 | Code 2 (17) | done (2 rounds; once_per actions, allow-list merge gate, rebased next edit, line endings kept) | see git log |
| CHATCN-B15 | Chat layouts (14) | done (3 rounds, EM +1 D222; a passed field is the draft and is never rewritten in setup, drafts per thread, child state cleared on unmount, timers cancelled on open and close, spotlight follow ups by key, windowed transcript, a held value is the caller's to clear) | see git log |
| CHATCN-B19 | Knowledge (20) | done (3 rounds, EM +1 D231; 16 r1 findings fixed in r2, a pan claims the press only past the click slop, sentence hover filed as gui issues 562/587) | see git log |
| CHATCN-B20 | Computer use (9) | done (3 rounds, EM +1 D232; host by full authority parse, hold needs held key, deadline by wall time, review and edits keyed by value, secrets masked everywhere, per-id press guards, windowed filmstrip; editor seeded in its handler) | see git log |
| CHATCN-B16 | Data (20) | done (2 rounds; typed group keys with a total order and row id = group key, distinct counts for dimensions, the bin cap widens bins and the table uses the plot's bins, keyboard grab per the doc) | see git log |
| CHATCN-B17 | Observability (19) | done (3 rounds, EM +1 D221; a pick kept by its range, one date one count, cap 0 is reached, unknown uptime is not 100%; 6 minor findings filed) | see git log |
| CHATCN-B18 | Evals (27) | done (3 rounds, EM +1 D233; votes and spans keyed by what they judge, zero limit is unknown, structured JSON paths, unique imported ids, Myers diff with a stated line fallback, unscored tokens left out; decisions take one answer per state, actions hold only while the app's callback runs) | see git log |
| CHATCN-B21 | App builder (9) | done (2 rounds; scroll-space drag, windowed layer rows and thumbnails, fields follow after Tab or click away, ages from an owned tick, hidden row buttons out of the tab order, keyed timeline for the cold referee) | 9ca81d21 |
| CHATCN-B22 | Writing (8) | done (2 rounds; OnePress take/run guards, windowed deck, focus kept while translating, decisions keyed to the change, unknown counts unknown) | cbed3c56 |
| CHATCN-B23 | Safety (10) | done (holds never approve on tap or early release, undo deadline pauses, decisions keyed to the exact value, secrets out of the a11y tree; blur/dotted underline/named spans filed) | 35b86c3d |
| CHATCN-B24 | Commerce (18) | done (8 by a builder, 10 code-only; verified with B26/B27/B32 in one build) | 709e4458 |
| CHATCN-B26 | Settings (26) | done (D252 coder, verifier wired and tested) | 2561ef84, 6d845da7 |
| CHATCN-B27 | Shell (19) | done (D252 coder; verifier fixed menu item labels) | 25938263, 6d845da7 |
| CHATCN-B32 | Voice (19) | done (D252 coder; audio via an app host) | d4d69a71, 6d845da7 |
| CHATCN-B25 | Collaboration (10) | done (D252 coder; group-2 build, Codex review fixes, 215 clippy fixes) | e2cc464c |
| CHATCN-B28 | Billing (21) | done (D252 coder; group-2 build) | ea29565c |
| CHATCN-B29 | Marketing (12) | done (D252 coder; group-2 build) | c03bfe5b |
| CHATCN-B30 | Apps SDK 1 (18) | done (D252 coder; group-2 build, committed with B31) | 9e333201 |
| CHATCN-B31 | Apps SDK 2 (18) | done (D252 coder; group-2 build) | 9e333201 |
| CHATCN-B33 | Voice 2 (18) | done (D252 coder; group-2 build; 155 scenarios pass plain and cold) | d2ecd94d |

**Paused 2026-12-09 by the user** ("làm tới đây thôi, sau này cần gì thì làm tiếp"): 525 of 847 committed.
Tasks CHATCN-B34..B52 are parked in the guard. Their sources, gallery pages and scenario files are committed
**unwired**: no `mod` line names them, so they are not compiled. Resume state:
- **Group 3** (B34 audio, B35 video, B36 media, B37+B38 image_studio, B39+B40 frames; 130 elements, 173
  scenarios):
  - The source files carry the builder's compile and clippy fixes.
  - The wiring was taken out of the shared files. The full diff is in `chatcn-group3-wiring.patch`; apply it by
    hand with Edit.
  - The patch also holds a `tests/it/support/mod.rs` `text_in` change: it climbs by frame address, not walk
    position. It was never tested on the other categories.
  - Wired, group 3 compiled. The plain failures were fixed. The cold run failed 4 image_studio scenarios because
    preview keys compared `ImageSource` by pointer. The fix is written and has not been run: `StudioRaster`
    builds its image once, and `picture_raster_height` keys by pixels in mask_overlay and sketch_pad.
  - Next steps:
    1. Re-wire.
    2. Run the filter `audio:: video:: media:: image_studio frames gallery::` plain and cold, under
       `perl -e 'alarm 2400; exec @ARGV'`.
    3. Run clippy and `check.sh`.
    4. Commit per batch.
- **B41–B52** (effects, adapters, microinteractions, templates, blocks) are CODED and were never wired. The wiring
  lines are in `handoff-CHATCN-B4x.md` and `B5x.md`.

CHATCN-UNWORKAROUND done (1 round, D223): the GUI-SHOW-DEDUP workarounds are gone from agents, code, research and
workspace; four were kept with reasons, and the `Latest` sweep (about 55 files) and the runs/repo_map leftovers are filed.

Follow-ups: the gallery's page frame stays light under `--dark` (foundation gallery code).
GUI-SHOW-DEDUP landed (0f909062, D220): remove the chatcn workarounds listed in
docs/research-2026-12-05-show-dedup.md "As built" as one port-lane task (CHATCN-UNWORKAROUND), run in a free
batch slot after the batch in flight; batches from B20 on build without them.
