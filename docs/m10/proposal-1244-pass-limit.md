# The message scroller at the four-round limit (#1244)

28 December 2026. The findings were made before any change, on macOS, debug, at a7a3157f and 3d57b3bb. "What was tried" says
what came of the remedies.

## In short

* The two sites the field names, `message_scroller.rs:518` and `:520`, are mostly bystanders. A bare list with no scroller
  reaches the limit too. The rounds go to the list, which looks for the rows to build.
* **The report is the wrong way round.** In every frame it reported, the rows were drawn right. In every frame that drew
  the rows wrong, it said nothing.
* The wrong picture is a real bug: for one frame a gap or a jump, mostly when long replies fold or the thread is swapped.
* Done: a list that still wants to move gets up to eight rounds (E, D558). Building more rows a round (B) was tried and failed.
  The report now names what a frame leaves undone (A, D559).

## What the rounds do

A frame lays out, runs the hooks after layout, and lays out again while they changed something, at most four rounds
(`lay_out_once`, crates/gui/src/app.rs). The writes in order, for a user turn that comes in when each row's height is known only
after its content was measured (traced):

1. The new message is anchored: `Engine::data` calls `place_turn`, which calls `set_stick`. The new row is built at a first height.
2. Round 1: the content's measure writes the row's height. The list measures its rows, wants another window or offset, and
   asks for a round. It returns before it publishes (`laid_out`, crates/gui/src/list/virtual_list.rs), so the scroller
   hears nothing.
3. Round 2: the row has its height. The list moves again and asks again. Still nothing published.
4. Round 3: the list has settled and publishes view, rows, stick, anchor and window. The watch at `:520` sees `top` grow while
   it sticks, and sets `autoscrolling`. The effect at `:518` hears it and calls `hide_scrollbar`, which writes `no_scrollbar`. The
   thumb's `display` is a layout property, so that is one more round.
5. Round 4: nothing is left to do. But this is the limit, so both effects are named.

The sites are named because writers are collected over all rounds. An effect that wrote once, for good reason, is named with
the rest.

It happens long after opening because any new message, growth or fold that costs the list three rounds gets there. `autoscrolling`
falls back after 180 ms, so the next move of the end writes it again.

## Is the picture wrong?

Seeded walks: 125 threads, 1,125 edits (open, grow, append, prepend, fold, swap), each drawn frame compared with the next ones. Rounds
were counted with the `focus_settled` phase mark.

| Following the end | Scroller | Bare list |
|---|---:|---:|
| Frames that used four rounds | 157 | 125 |
| Reported | 123 | 96 |
| ... rows drawn wrong | **0** | **0** |
| ... nothing held back for the next frame | 96 | 74 |
| Not reported | 34 | 29 |
| ... rows drawn wrong | **10** | **10** |
| Rows drawn wrong in frames of fewer rounds | 0 | 0 |

With the reader scrolled up before each edit, 145 scroller frames used four rounds. 3 drew rows wrong, none of them reported: two
folds and one prepend, where what was being read jumped for a frame. The bare list had 4.

* **Reported frames** have the right rows. In 27 of the 123 the list's new values reach their readers one frame later, and in 4 of
  those the scrollbar's thumb is a frame late. The button that jumps to the end and the unread position hear it in that next
  frame too (by reading, ADR-0054 "At the pass cap").
* **Unreported frames** can be wrong, because the list ran out of rounds before it published. No effect ran, so there is no
  writer, and the report needs one (`!writers.is_empty()`). Six replies of 1,000 px fold to 24 px in a view 560 px high: the rows
  end at 304 px, with 256 px blank below, and the next frame is right. With twelve folds the next frame was still wrong.

The cause of the wrong picture: the list picks its rows by the heights it last measured. Replies read before are down as 1,000 px, so
it builds one or two more, finds them 24 px high, and asks again. Four rounds are not enough. The same fold with replies never read
came out right.

## To reproduce

`crates/shadcn/tests/pass_limit.rs` holds the folds. These two, as first written, both failed before the change: `(304.0, 560.0)` against `(560.0, 560.0)`, and `4 rounds`. The second also
prints the two sites the field names.

```rust
use std::time::Duration;

use gui::prelude::*;
use gui::{Scenario, ScenarioError, Signal, div};
use shadcn::{MessageScrollerProps, message_scroller, message_scroller_provider};

type Rows = Signal<Vec<(String, f32)>>;

/// A thread 560 px high that follows its end; the message `new` is an anchored turn. `two_steps`: a row's height is
/// known once its content was measured.
fn thread(rows: Rows, two_steps: bool) -> Result<Scenario, ScenarioError> {
    let mut scene = Scenario::measuring(
        move || {
            let props = MessageScrollerProps::default().auto_scroll(true);
            let body = message_scroller_provider(props, move |state| {
                message_scroller().child(state.viewport(
                    rows,
                    |(id, _): &(String, f32)| (id.as_str(), id == "new"),
                    move |_, row| {
                        let height = move || row.with(|(_, h)| *h);
                        if !two_steps {
                            return div().height(height);
                        }
                        let measured = Signal::new(0.0_f32);
                        div()
                            .height(move || measured.get().max(20.0))
                            .child(div().height(height).on_measured(move |p| measured.set(p.bounds.height)))
                    },
                ))
            });
            div().width(900.0).height(560.0).child(body).into_element()
        },
        900,
        560,
        1.0,
    )?;
    for _ in 0..3 {
        scene.settle()?;
    }
    // Past the time the scrollbar stays hidden after a scroll of the engine's.
    scene.wait(Duration::from_millis(400));
    scene.settle()?;
    Ok(scene)
}

fn rows(n: usize, height: f32) -> Rows {
    Signal::new((0..n).map(|i| (format!("m{i}"), height)).collect())
}

/// The bottom of the last row drawn, from the viewport's top.
fn last_bottom(scene: &Scenario) -> f32 {
    let frame = scene.last();
    frame
        .walk()
        .filter(|n| n.name == Some("message-scroller-item"))
        .map(|n| gui::testing::window_bounds(frame, n))
        .fold(f32::MIN, |bottom, b| bottom.max(b.y + b.height))
}

/// Long replies that were read before fold at the end of the thread: the first frame drawn shows the end, with no
/// gap below it.
#[test]
fn replies_that_fold_leave_no_gap_for_a_frame() -> Result<(), ScenarioError> {
    let rows = rows(60, 1000.0);
    let mut scene = thread(rows, false)?;
    scene.hover(200.0, 200.0);
    // Read them, so the list knows their heights, and come back to the end.
    for dy in [-400.0, 400.0] {
        for _ in 0..40 {
            scene.wheel(dy);
            scene.settle()?;
        }
    }
    scene.act("fold", || rows.update(|r| r.iter_mut().rev().take(6).for_each(|r| r.1 = 24.0)));
    scene.frame("folded")?;
    let first = last_bottom(&scene);
    scene.frame("next")?;
    assert_eq!((first, last_bottom(&scene)), (560.0, 560.0), "the first frame, the next one");
    Ok(())
}

/// A message comes in: its frame settles below the limit of four rounds.
#[test]
fn a_message_that_comes_in_settles_below_the_limit() -> Result<(), ScenarioError> {
    let rows = rows(40, 300.0);
    let mut scene = thread(rows, true)?;
    scene.act("append", || rows.update(|r| r.push(("new".to_owned(), 44.0))));
    gui::testing::phase::arm().expect("the instruction counter");
    scene.frame("appended")?;
    let rounds = gui::testing::phase::take().marks_of("focus_settled");
    assert!(rounds < 4, "{rounds} rounds");
    Ok(())
}
```

## Peers

`references/` is not on this machine; these were read on GitHub on 28 December, at the commits named.

* **Compose** (androidx 343371e8, `LazyListMeasure.kt:249-256, 290-, 354-367`) and **GPUI** (dae5f999, `list.rs:1080-1235`) never
  guess here. One measure builds and measures row after row until the view is full, then walks back from the end if it is not.
* **Flutter** (df2f99c3, `viewport.dart:1744-1770`) corrects the offset in a loop inside layout, at most 10 rounds for each child.
  In debug it throws when there is **still no agreement**, not when the last round was needed. It tells listeners of new metrics
  after the frame (`scroll_position.dart:710-717`).
* **Chrome** (2b91c73c, `local_frame_view.cc:2648-2675`) reports a ResizeObserver loop only when notifications were
  **left undelivered**, and schedules the next frame.
* **use-stick-to-bottom** (`useStickToBottom.ts`) follows from a ResizeObserver, and reads the browser's finished layout.

So two of them report what is left over, where we report who took part. And the two closest lists fill the view in one measure.

## Remedies

| | What | Cost | What it gives |
|---|---|---|---|
| **A** | At round four, report only when work is left: the list still wants another window or offset, a request is open, or a held value differs. With or without a writer. Name the list, and the effects of the last round only. | Small. `app.rs`, `laid_out`, `ScrollHandle::after_layout`. Engine lane. | In the walk about 96 of 123 reports would go, and the 10 wrong frames that say nothing today would be reported. Fixes no picture. |
| **B** | A list whose built rows do not fill the view builds twice as many more each round (1, 2, 4, 8), within the row budget it has. | Small to medium. `choose_at` and what it remembers between rounds. Engine lane: the list generator and the cold check. | The gap when replies fold or the thread changes. The price: some rows built for nothing, in such a frame only. |
| **C** | Fill the view inside one measure, as Compose and GPUI do. | Large. Rows would be built during layout, against run-once and the one-pass layout (ADR-0026, ADR-0027). A new ADR. | No rounds for finding rows at all. |

Taking the scrollbar's thumb out of layout would save the round that `:518` costs in every frame that follows the end. It is a
performance change, so it belongs to PERF-1.

This proposal first advised A and B, and said that raising the limit of four is no remedy because it only hides the report.
Both were wrong, as the next section shows.

## What was tried (the same day)

Three forms of B, each fixed before its run, on the same seeds. **S** builds 8 more rows in the plan of the fourth round only,
the one place that is sure to leave the frames of fewer rounds alone. **D** builds 1, 2, 4 more with each short round. **F** fills
the gap at the mean height of the rows built, after two short rounds. Then one run with the limit at 8 for everything, and **E**:
up to 8 rounds, the ones after the fourth only for a list that still wants another window or offset.

| Wrong frames | Before | S | D | F | Limit 8 | **E** |
|---|---:|---:|---:|---:|---:|---:|
| Scroller, following the end | 10 | 7 | 6 | 6 | 0 | **3** |
| Bare list, following the end | 10 | 9 | 8 | 9 | 0 | **3** |
| Scroller, reader scrolled up | 3 | 3 | 4 | 3 | 0 | **0** |
| Bare list, reader scrolled up | 4 | 3 | 2 | 2 | 0 | **1** |
| Frames of fewer than four rounds that built more rows | | 1 | 90 | 23 | 4 | 4 |

* **B fails** because most of the wrong frames have rows that learn their height only after their content is measured. A row first
  built in round four is drawn at a provisional height, however many are built, and S and F left some views empty that had
  rows before.
* **The frames were not stuck.** They needed a few more rounds; most were done after five or six.
* **Limit 8 for everything was refused.** An effect that feeds on its own output would cost twice the layouts in every frame.
* **E is what was built (D558).** No frame became wrong. 95 of the 3,954 frames of fewer than four rounds drew something else or
  took another number of rounds, and each came after a frame of the same seed that went past round four.
* **What E leaves (#1249):** 7 frames whose list was content with a provisional height, and 32 px for one frame when twelve
  replies fold.

C is reconsidered if the field still shows frames left short.

## The report after A (D559)

The same walks with E and A, the frames that reached round four, by what they report. "Off" is a frame whose rows or whose
scrollbar thumb differ from the ones after it.

| | At the limit | Reported before A | Reported with A | Of those off: rows, thumb only | Of those that look right | Off and not reported |
|---|---:|---:|---:|---:|---:|---:|
| Scroller, following the end | 157 | 123 | 25 | 3, 18 | 4 | 0 |
| Bare list, following the end | 125 | 96 | 29 | 3, 20 | 6 | 0 |
| Scroller, reader scrolled up | 146 | 126 | 25 | 0, 12 | 13 | 0 |
| Bare list, reader scrolled up | 118 | 92 | 25 | 1, 15 | 9 | 0 |

* **All 7 frames with wrong rows are reported,** as `late-size`. The five that show one row or none are among them: the list is
  content and asks for nothing, but the row's height is a signal written after the last layout that read it.
* **Of the 34 silent frames of the first walk,** the 3 still wrong are reported, 14 have a late thumb and are reported, 4 look
  right and are reported, 13 are right and stay silent. (E had put the other 7 of the 10 wrong ones right.)
* **The frames that look right and are reported** are mostly `late-size` for a row just outside the view. Telling these apart
  would need to know which row a signal belongs to.
* The 32 px left when twelve replies fold are reported as `list-window`.

## Confidence

* HIGH, by running: the two sites, the rounds, which frames were wrong, the tables, the tests.
* MEDIUM: the cause of the short window, by reading; E fixing the folds fits it.
* Not known: how often Cove's users see the gap. The field cannot count it before A. That Cove's rows lay out in two steps is an
  assumption; plain rows reached the limit seldom while growing or appending, and mostly on folds and swaps.
* The walks compared each frame with the ones after it. They do not show that where the thread came to rest was right.
