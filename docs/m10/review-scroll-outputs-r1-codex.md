# SCROLL-OUTPUTS r1 · Codex review

Reviewed the handoff paths against `290cfed4` on macOS, including the tracked `outputs.rs` and untracked handoff. Excluded L2F-BASELINE. Six IMPORTANT failures affect request ordering, command semantics and the final feedback pass.

## IMPORTANT 1 — A prior jump cancels a later keyed reveal

`crates/gui/src/scroll.rs:684–692,744–749,920,1251–1253`. At the old end, an overshooting jump stores a raw offset and sets `edge_request`. A later `reveal_child` records a key but leaves that flag set. Growth lets the old jump move during placement. Its generation update calls `jumped`, clearing the newer key before feedback can resolve it.

Repro `poc_reveal_after_overshoot` in the commands below. From 200 px in a 100 px viewport, request 500, grow the content from 300 to 500 and reveal the first child at Start, all in one act. Both runs present **400 px instead of 0**. The newer reveal must survive the older jump's bookkeeping.

## IMPORTANT 2 — A reveal command subscribes its caller to scrolling

`crates/gui/src/list/virtual_list.rs:1953–1958,2338–2342,2763–2783`. The command `scroll_into_view` uses public getters that now subscribe the running effect to the height tree and view. Every change in scroll position can replay an unchanged command. This turns a one-shot reveal into a persistent hold.

Repro `poc_reveal_command`. An effect calls `scroll_into_view(command.get())` with row 0 already visible. A 60 px wheel makes the effect run twice more and returns the list to **0 instead of 60** in both modes. The control that tracks only the command and runs the method untracked keeps 60. Keep command calculations independent of the effect's read set.

## IMPORTANT 3 — Appending and revealing in feedback loses the request

`crates/gui/src/list/virtual_list.rs:1945–1958,2763–2770,2858` and `crates/gui/src/reactive/runtime.rs:3182–3184`. Even an untracked watch callback sees the applied snapshot during feedback. After a splice, the command's `row >= self.len()` guard still sees the previous count and discards a valid target. Merely untracking the command cannot fix this case. Its checks need current command state.

Repro `poc_append_then_reveal`. In the callback at top 20, splice row 100 into a 100-row list, set the data count to 101 and ask to show that row. Both runs end with 101 rows and **top 20 instead of 1,920**. With `scroll_to_row_bottom(100, 0.)` in the same callback, both reach 1,920 in that frame.

## IMPORTANT 4 — A fourth-pass rewindow drops the placement's outputs

`crates/gui/src/list/virtual_list.rs:3097–3101,3280–3292,3382`. When new measurements would change the window, the last pass restores the old state and returns before publication. Keeping the placed plan is necessary, but its actual row geometry still needs to reach observers.

Repro `poc_list_fourth`. A finite watch advances through tops 20, 40, 60, then doubles the heights. In both modes the presented offset is 60 and the first frame row is at y = −60 with **height 40**. The published row and height tree still say **20**, and the anchor is row 3 although row 1 spans the viewport top. The cold frame agrees with the live boxes. Comparing the publication with those boxes exposes the failure.

## IMPORTANT 5 — Final publication leaves a dependent layout stale

`crates/gui/src/scroll.rs:285–290,1350–1352` and `crates/gui/src/app.rs:1142–1164,1177,1192–1194`. A direct binding can be invalidated by publication itself. A finite watcher stops writing at 80 px on pass four. The pipeline publishes 80 after the sibling has read 60 and exits without reconciling its dependent layout. No effect writes on that last pass, so the writer diagnostic is silent.

Repro `poc_fourth_binding`. Bind a sibling's content height to `300 + a.offset().1` in a 100 px viewport. Plain reports a maximum of **260 instead of 280**. Cold fails at `app.rs:1731` on frame 2 with a 100×360 child versus 100×380. A single jump passes. The pass-limit policy needs a consistent snapshot for both presentation and cold reads, within the existing budget.

## IMPORTANT 6 — Reset erases the position needed by a deferred jump

`crates/gui/src/scroll.rs:607–615,916–920,1089–1095`. On the final pass `jumped` saves the generation, but `reset` removes `s.laid`. The deferred branch in `wanted` needs that layout for its position. The cold placement therefore uses zero for the frame still showing 80.

Repro `poc_fourth_reset`. Call reset at the end of the 20 → 40 → 60 → 80 sequence. Plain names the writer, shows 80 and then 0 on the next frame. Cold names the writer and **panics on frame 2** at `app.rs:1484` with a paint mismatch. Preserve the applied position with the generation independently of resettable geometry.

## File as issue — already tracked

- **HANDLE-WORKLIST #1101**. `crates/gui/src/reactive/runtime.rs:2200–2212` records the writer even when `wakes` is false. `crates/gui/src/app.rs:1164` requests another pass. Repro `poc_unread` counts two passes for a geometry-triggered correction and three when the second callback also writes an unread signal, plain and cold. The separate four-wheel list probe counted eight passes in both cases. D428 currently requires any effect write to count.
- **PERF-DX #1117**. `crates/primitives/src/select.rs:1174–1191`, `crates/shadcn/tests/slice_measure.rs:175–181,365–377`. A 10,000-option primitive probe compared tracked positioning with a control tracking open and sampling positioning untracked. With matching geometry, both used two passes and five bindings. Plain debug frame allocations were 1,943 vs 1,941 at row 0 and 2,510 vs 2,510 at row 9,000. This did not reproduce a 450-allocation cost from the positioning subscription. It cannot isolate the full release workload or attribute the shared-tree increase to either task. The primitives commands below include `poc_first`.

## Other checks

- Production publication sites are in feedback. The named D428 getters have tracked reads. The problem in findings 2 and 3 is how commands use them. A check-frame jump rolled back and the subsequent live geometry watcher reached 120 px in the first presented frame.
- The UI and compositor both rejected horizontal input with hidden x overflow. An accepted edge wheel and three precise trackpad steps counted four. The held end followed growth. Four successive list edge wheels counted once each. Two synchronized panes presented 200 px together on an edge wheel, with zero additional owner runs across four idle frames. Key requests before first layout, during removal, on return and on repeat passed.
- Reviewed Model Compare's per-pane counter, Document Viewer's offset/count watch and message-scroller's view/count/stick watch. The caller scenario results are from the handoff. My primitive Select repro put mixed-height row 9,000 on the trigger in the first frame at scales 0.75, 1 and 2, plain and cold.
- `crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs:914–1034` checks the first two mutations against frame offsets and independently accumulated step counts. The third checks the frame anchor and owner runs, so bypassing the subscription loses the expected second run. The mutation failures are documented in the handoff. I did not mutate production code in this read-only review. The height counter discards the observed value. Include the actual published row geometry and command sequences above in regression coverage.

## Reproduction

I ran these filtered commands and removed both temporary files. Each finding names its test. The GUI failures are reproduced by the source below, extracted from the probe with passing controls omitted.

```sh
export SHADCN_RS_AGENT=SCROLL-OUTPUTS-REVIEW-CODEX
cargo test -p gui --features testing --test poc_scroll_outputs_codex poc_ -- --test-threads=1 --nocapture
GUI_COLD_CHECK=1 cargo test -p gui --features testing --test poc_scroll_outputs_codex poc_ -- --test-threads=1 --nocapture
cargo test -p primitives --features testing --test poc_scroll_select_codex poc_ -- --test-threads=1 --nocapture
GUI_COLD_CHECK=1 cargo test -p primitives --features testing --test poc_scroll_select_codex poc_ -- --test-threads=1 --nocapture
```

<details>
<summary>crates/gui/tests/poc_scroll_outputs_codex.rs</summary>

```rust
use gui::scroll::Align;
use gui::{ListState, Scenario, ScrollHandle, Signal, div, prelude::*, virtual_each, watch};
use std::{cell::Cell, rc::Rc};

fn plain(h: ScrollHandle, height: Signal<f32>) -> Scenario {
    let mut s = Scenario::measuring(
        move || {
            div()
                .width(100.)
                .height(100.)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&h)
                .child(div().height(move || height.get()))
        },
        100,
        100,
        1.,
    )
    .unwrap();
    s.settle().unwrap();
    s
}

#[test]
fn poc_unread() {
    let mut baseline = 0;
    for writes in [false, true] {
        let h = ScrollHandle::new();
        let height = Signal::new(300.);
        let mut s = plain(h, height);
        let n = Rc::new(Cell::new(0));
        let nc = n.clone();
        h.on_layout(move |_| {
            nc.set(nc.get() + 1);
            false
        });
        let t = Signal::new(0.);
        let w = watch(
            move || h.layout().unwrap(),
            move |l, _| {
                if l.offset.1 == 0. {
                    h.scroll_to((0., 40.))
                } else if writes {
                    t.set(l.offset.1)
                }
            },
        );
        s.act("grow", || height.set(360.));
        s.frame("first").unwrap();
        eprintln!("writes {writes} passes {}", n.get());
        w.dispose();
        if !writes {
            baseline = n.get()
        } else {
            assert_eq!(n.get(), baseline)
        }
    }
}

#[test]
fn poc_list_fourth() {
    let l = ListState::new(20.);
    let tall = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            virtual_each(
                &l,
                || 100,
                |i| i,
                move |_| {
                    div()
                        .named("data-row")
                        .height(move || if tall.get() { 40. } else { 20. })
                },
            )
            .height(100.)
        },
        300,
        100,
        1.,
    )
    .unwrap();
    s.settle().unwrap();
    let w = watch(
        move || l.view().top,
        move |y, _| match *y {
            20. => l.scroll_to_row(2),
            40. => l.scroll_to_row(3),
            60. => tall.set(true),
            _ => {}
        },
    );
    s.act("start", || l.scroll_to_row(1));
    s.frame("fourth").unwrap();
    eprintln!(
        "view {:?} rows {:?} height {} anchor {:?} window {:?}",
        l.view(),
        l.rows().first(),
        l.row_height(0),
        l.anchor(),
        l.window()
    );
    let row = s
        .last()
        .walk()
        .find(|n| n.name == Some("data-row"))
        .unwrap()
        .bounds(gui::inspect::OUTSIDE);
    eprintln!("frame row {:?} presented {:?}", row, s.presented().scroll[0].offset);
    assert_eq!(row.height, 40.);
    assert_eq!(l.rows()[0].height, row.height);
    w.dispose();
}

#[test]
fn poc_fourth_reset() {
    let h = ScrollHandle::new();
    let mut s = plain(h, Signal::new(300.));
    let w = watch(
        move || h.offset().1,
        move |y, _| match *y {
            20. | 40. | 60. => h.scroll_to((0., y + 20.)),
            80. => h.reset(),
            _ => {}
        },
    );
    s.act("start", || h.scroll_to((0., 20.)));
    s.frame("fourth").unwrap();
    assert_eq!(s.presented().scroll[0].offset.1, 80.);
    s.frame("apply").unwrap();
    assert_eq!(s.presented().scroll[0].offset.1, 0.);
    w.dispose();
}

#[test]
fn poc_fourth_binding() {
    let a = ScrollHandle::new();
    let b = ScrollHandle::new();
    let mut s = Scenario::measuring(
        move || {
            div()
                .display(Display::Flex)
                .child(
                    div()
                        .width(100.)
                        .height(100.)
                        .overflow_y(Overflow::Scroll)
                        .track_scroll(&a)
                        .child(div().height(300.)),
                )
                .child(
                    div()
                        .width(100.)
                        .height(100.)
                        .overflow_y(Overflow::Scroll)
                        .track_scroll(&b)
                        .child(div().height(move || 300. + a.offset().1)),
                )
        },
        200,
        100,
        1.,
    )
    .unwrap();
    s.settle().unwrap();
    let w = watch(
        move || a.offset().1,
        move |y, _| match *y {
            20. | 40. | 60. => a.scroll_to((0., y + 20.)),
            _ => {}
        },
    );
    s.act("start", || a.scroll_to((0., 20.)));
    s.frame("fourth").unwrap();
    assert_eq!(a.layout().unwrap().offset.1, 80.);
    assert_eq!(b.layout().unwrap().max.1, 280.);
    w.dispose();
}

#[test]
fn poc_append_then_reveal() {
    let l = ListState::new(20.);
    let count = Signal::new(100);
    let mut s = Scenario::measuring(
        move || virtual_each(&l, move || count.get(), |i| i, |_| div().height(20.)).height(100.),
        300,
        100,
        1.,
    )
    .unwrap();
    s.settle().unwrap();
    let w = watch(
        move || l.view().top,
        move |y, _| {
            if *y == 20. {
                l.splice(100, 0, 1);
                count.set(101);
                l.scroll_into_view(100);
            }
        },
    );
    s.act("start", || l.scroll_to_row(1));
    s.frame("first").unwrap();
    assert_eq!(l.len(), 101);
    assert_eq!(l.view().top, 1920.);
    w.dispose();
}

#[test]
fn poc_reveal_command() {
    let l = ListState::new(20.);
    let mut s = Scenario::measuring(
        move || virtual_each(&l, || 100, |i| i, |_| div().height(20.)).height(100.),
        300,
        100,
        1.,
    )
    .unwrap();
    s.settle().unwrap();
    let command = Signal::new(0);
    let runs = Rc::new(Cell::new(0));
    let k = runs.clone();
    let w = gui::Effect::new(move || {
        k.set(k.get() + 1);
        l.scroll_into_view(command.get())
    });
    s.hover(20., 20.);
    assert!(s.wheel(60.));
    s.frame("reader").unwrap();
    eprintln!("command runs {}, view {:?}", runs.get(), l.view());
    assert_eq!(l.view().top, 60.);
    w.dispose();
}

#[test]
fn poc_reveal_after_overshoot() {
    let h = ScrollHandle::new();
    let height = Signal::new(280.);
    let mut s = Scenario::measuring(
        move || {
            div()
                .width(100.)
                .height(100.)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&h)
                .child(div().height(20.).key(4))
                .child(div().height(move || height.get()))
        },
        100,
        100,
        1.,
    )
    .unwrap();
    s.settle().unwrap();
    s.act("bottom", || h.scroll_to((0., 200.)));
    s.settle().unwrap();
    assert_eq!(s.presented().scroll[0].offset.1, 200.);
    s.act("jump, grow and reveal", || {
        h.scroll_to((0., 500.));
        height.set(480.);
        h.reveal_child(4, Align::Start);
    });
    s.frame("latest request").unwrap();
    assert_eq!(s.presented().scroll[0].offset.1, 0.);
}
```

</details>

<details>
<summary>crates/primitives/tests/poc_scroll_select_codex.rs</summary>

```rust
use gui::{ListState, Scenario, Signal, div, list::virtual_each_in, prelude::*, text};
use primitives::{
    Availability,
    listbox::{Bound, Options, options_fn},
    select::{POPPER, Select},
};
use std::rc::Rc;
#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;
fn first(row: u64, mixed: bool, live: bool, scale: f32) {
    let open = Signal::new(false);
    let chosen = Signal::new(Some(row));
    let list = ListState::new(24.);
    list.fit_rows(Some(240.));
    list.hide_scrollbar(true);
    let mut scene = Scenario::measuring(
        move || {
            gui::component::once::component(move || {
                let sel = Select::new(Bound::new(chosen), Bound::new(open), Direction::Ltr);
                let options: Rc<dyn Options<u64>> = Rc::new(options_fn(
                    10000,
                    |_| Availability::Enabled,
                    |i| format!("Option {i}").into(),
                    |i| Some(i as u64),
                ));
                sel.set_options(list, Rc::new(move || options.clone()), true, 24.);
                let window = virtual_each_in(
                    &list,
                    sel,
                    |i| i,
                    move |r| {
                        let i = r.index_untracked();
                        let h = if mixed {
                            match i {
                                8850..9000 => 2.,
                                9000 => 24.,
                                _ => 48.,
                            }
                        } else {
                            24.
                        };
                        sel.option(
                            div()
                                .named(if i == row { "anchor" } else { "option" })
                                .width(180.)
                                .height(h)
                                .child(text(format!("Option {i}")).node_ref(sel.alignment_part(&i))),
                            r,
                            i,
                        )
                    },
                    move |vp| sel.viewport(vp.named("viewport")),
                )
                .flex_shrink(1.)
                .min_height(0.)
                .role(gui::Role::GenericContainer);
                let panel = div()
                    .named("panel")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .width(180.)
                    .child(window);
                let pos = sel.positioning(true, POPPER.positioning());
                let content = sel.content_bound(panel, move || {
                    if live {
                        pos()
                    } else {
                        let _ = sel.is_open();
                        gui::untracked(&pos)
                    }
                });
                div().padding_top(120.).padding_left(60.).child(
                    sel.trigger_bound(
                        div()
                            .width(180.)
                            .height(24.)
                            .child(text(format!("Option {row}")).named("value").node_ref(sel.value_part()))
                            .child(content),
                    ),
                )
            })
        },
        480,
        360,
        scale,
    )
    .unwrap();
    scene.settle().unwrap();
    scene.act("open", || open.set(true));
    gui::testing::phase::arm().unwrap();
    let r = scene.frame("first").unwrap();
    let p = gui::testing::phase::take();
    let alloc = r.footprint.thread.zip(r.footprint.committed).unwrap();
    let node = |name| {
        scene
            .last()
            .walk()
            .find(|n| n.name == Some(name) && !n.look.invisible)
            .map(|n| n.bounds(gui::inspect::OUTSIDE))
    };
    let a = gui::testing::window_bounds(
        scene.last(),
        scene.last().walk().find(|n| n.name == Some("anchor")).unwrap(),
    );
    eprintln!(
        "row {row} mixed {mixed} live {live} scale {scale} alloc {} bindings {} passes {} measures {} anchor {a:?} vp {:?} view {:?} rows {} height {}",
        alloc.0.since(alloc.1).allocations,
        r.bindings,
        p.marks_of("focus_settled"),
        p.marks_of("list_measure"),
        node("viewport"),
        list.view(),
        list.rows().len(),
        list.row_height(row)
    );
    assert_eq!(
        list.rows().iter().find(|r| r.row == row).map(|r| r.height),
        Some(a.height)
    );
    assert!((a.y - 120.).abs() < 1. / scale);
}
#[test]
fn poc_mixed() {
    for scale in [1., 0.75, 2.] {
        first(9000, true, true, scale)
    }
}
#[test]
fn poc_first() {
    for row in [0, 9000] {
        for live in [true, false] {
            first(row, false, live, 1.)
        }
    }
}
```

</details>

FAIL
