# LIST-HEAP-GROWTH research (issue 34, 2026-12-12)

Contract: repeating the same scroll over a long list leaves the live heap flat after warm-up (failure class 13,
"anything appended on every commit must be drained or bounded"). Owner of the store found: the compositor's scroll
motion (`crates/gui/src/compositor/scroll.rs`), not the list window.

## What grows (HEAD 7c36def9, measured)

Shape of the issue: `virtual_each` over 10M rows at 300×400, rounds of 50 wheel steps of 100 px and one jump back,
`Scenario::measuring`. Live heap is `gui::heap::now().live`; attribution by dhat (`--features dhat-heap`, live bytes
at the end per allocation site, 10 vs 40 vs 160 rounds, scenario kept alive).

| Store | Growth | Bounded? | Owner |
|---|---|---|---|
| `Scenario::reports` (every `FrameReport` until `take_reports`) | 182,610 B a round, about 3.5 KB a frame (debug and release alike) | No, by design and documented on `Scenario` ("keeps the report of every frame it draws"); test-only | `app.rs` Scenario. Drained by the caller. This is the bulk of the 2.3 MB a round of 2026-11-27 (reports were larger then). |
| `Scrolls::moves` (a container's speed steps), `Gesture::recent`, `GestureMotion::recent` (a trackpad gesture's lift steps) | 24 B a wheel step: the vector doubles at rounds 10, 20 and 40 (+12,288, +24,576, +49,152 B) | Only while time passes: each push drops steps older than `SPEED_WINDOW` (100 ms) or `FLING_WINDOW` (150 ms). A scripted clock (Scenario, replay) stands still between script steps, so none is dropped. Also an O(n) `retain` per wheel and per frame (`reach`): quadratic over a session. | compositor scroll. Fixed here. |
| Layout tree `by_path` / `by_id` hash tables | One step each (8,448 B; 20,736-69,888 B), as late as round 53 of 200 | Yes: hashbrown grows a table when a rehash triggered by deleted slots finds it more than half full; after that rehashes run in place. Flat from round 100 to 200 in all eight cases. | layout (not touched). |
| `Painter::blank` | 112-1,200 B once | Yes, flat from round 40 to 160 (wheels) and 80 to 320 (with a shrink) | paint. |

With the reports drained and the step history bounded, every case is flat from round 64 to 128 (debug and release),
and from round 100 to 200 (release).

## Peers: how a velocity history is bounded

- Flutter `VelocityTracker`: a fixed ring of `_historySize = 20` samples, read within `_horizonMilliseconds = 100`
  (`references/flutter/packages/flutter/lib/src/gestures/velocity_tracker.dart:142-144`, ring index at `:159-167`,
  horizon filter `:217-230`).
- FerroUI (Flutter's tracker in Rust): `HISTORY_SIZE = 20`, `HORIZON_MILLISECONDS = 100.0`, a fixed array
  (`references/ferroui/src/FerroUI.Base/input/gesture_recognizers/velocity_tracker.rs:66-67`, `:87-110`).
- Slint: `VelocityRingBuffer<const N: usize>`, a fixed array with a wrap index
  (`references/slint/internal/core/items/flickable/velocity_tracker/ring_buffer.rs:10-17`, push `:51`).
- Our own `ScrollPredictor::push` already does both halves: same-instant events merge, and at most 8 samples
  (`crates/gui/src/compositor/scroll.rs`, `ScrollPredictor::push`).

The rule all three use: a count bound and a time horizon together. The count bound holds on any clock; the time
horizon is what the estimate means. Our step histories had the horizon only.

## Rule adopted

A container's speed steps and a gesture's lift steps keep the newest `RECENT_STEPS = 64` after each push, beside
their time windows (`keep_newest`). 64 rather than Flutter's 20: our lift window is GTK's 150 ms
(`FLING_WINDOW`), and 64 keeps every step of either window below 420 events a second, so a live device's speed is
exactly what the window alone gave before. Same-instant merging (the predictor's rule) was not adopted for the
speed steps: `speed` sums every step after the first, so merging would change the speed of a burst at one instant
followed by later steps, and with it a list's reach.

Failure avoided: an unbounded history on a clock that does not advance (scripted scenarios, replayed logs, the
field's scripted minute), memory and the per-frame `retain` growing without end.

Gap in prior art: none for the bound itself; the peers never meet a standing clock because their trackers read
wall time. The project goal that makes it matter is deterministic replay on a scripted clock.

## Referee

The process's live heap is read after each round (`crates/gui/tests/list_heap.rs`), never the compositor's
records. The compositor unit test reads the allocator's count instead.

The judged span is rounds 64 to 160 (r2). A store that grows by a fixed amount each round has, after it last grew,
a capacity under 2.3 times its length: a vector doubles, and a hash table grows past 7/8 full. By round 160 its
length is 2.5 times what it was at round 64, so it must grow again, by at least what it held at 64. The span may
add at most 1 KB.

Caught:
- the broken variant `gui::compositor::set_unbounded_steps(true)`, which keeps every step;
- a test-only leak of 32 B a round (+6,144 B);
- a test-only leak of 32 B for each row built (+274,144 B against 16,384 allowed).

Rows never visited before grow the extent tree by design (#1076). From r3 the allowance for them is exact. The
test reads the bytes the list's tree added over the span (`ListState::extent_heap_bytes`, testing-only). A
separate case pins that figure to the allocator's count to the byte, after every `set`, for one height and for
two. The span may add those bytes plus 1 KB.

The text system's table of pinned pieces grows once more in that shape, at round 128 (2,176 B), and holds from
round 160 to 640. That case therefore judges rounds 160 to 400.

A test-only leak of 2 bits for each new row is caught: +29,400 B against 26,136 allowed.

All cases run inside one `#[test]`: the harness allocates in the process heap as each test in a binary finishes,
so a second test would show up in the first one's measurement.
