//! FIELD-WIRE tests: the engine's counting sites charge the thread's
//! profile (ADR-0051 §3), for the failure classes of docs/failure-classes.md
//! the wiring touches (named `class<N>_…`), the new class of §11.3 (work
//! charged where it was paid), conservation against the frame report's own
//! counters, the pool's consumer contract, and a seeded generator judged
//! against a referee that recomputes from the declared graph alone.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use super::super::record::Count;
use super::super::site::{Name, Site};
use super::super::tally::Entry;
use super::super::{Cause, CauseKind, Frame, Op, Phase};
use super::*;
use crate::inspect::FrameReport;
use crate::prelude::*;
use crate::reactive::{Effect, Scope, Signal};
use crate::{Element, div, once, text};

#[test]
fn field_detect_engine_text_edit_has_an_input_op() {
    let field = crate::TextField::new("");
    let mut s = scenario(move || crate::text_input(&field));
    s.act("focus", || field.focus.focus());
    s.settle().unwrap();
    for stage in ["key", "preedit", "commit"] {
        match stage {
            "key" => s.type_text("a"),
            "preedit" => {
                s.compose("é");
            }
            _ => {
                s.commit("é");
            }
        }
        let r = s.frame(stage).unwrap();
        assert_ne!(r.record.cause_bits() & CauseKind::Input.bit(), 0, "{stage}");
        assert_eq!(sum(&of(&r.record, Op::Handler)), 1, "{stage}");
        assert_eq!(r.record.record.detectors, 0);
    }
}

#[test]
fn field_detect_seeded_draw_feedback_conserves_counts_by_commit() {
    use crate::profile::record::{FRAME_RECORD_BYTES, PRESENT_RECORD_BYTES, PresentRecord};
    use crate::profile::{DrawnCounts, Joiner, Shows};

    for seed in 1..=16 {
        let mut rng = Rng(seed);
        let mut joiner = Joiner::default();
        let mut first = 1;
        let mut expected = vec![0];
        let mut observed = vec![0];
        let mut previous_draw = vec![0];
        let mut last = 0;
        for _ in 0..64 {
            let commit = first + u64::try_from(rng.below(4)).unwrap();
            let mode = rng.below(4);
            let encoded = 1 + u64::try_from(rng.below(4096)).unwrap();
            // The draw log is the oracle. Only this commit's UI draw contributes.
            expected.resize(usize::try_from(commit).unwrap(), 0);
            expected.push(if mode < 2 { encoded } else { 0 });
            let mut shows = Shows::new(&[], 16_000_000, None);
            shows.drawn = (mode < 2).then_some(DrawnCounts {
                encoded,
                ..Default::default()
            });
            let flags = match mode {
                1 => PresentRecord::WITHOUT_UI,
                2 => PresentRecord::RENEWED,
                _ => 0,
            };
            let mut header = [0; PRESENT_RECORD_BYTES];
            PresentRecord {
                commit,
                flags,
                shown_ns: commit,
                ..Default::default()
            }
            .encode(&mut header);
            for ui in first..=commit {
                let mut bytes = [0; FRAME_RECORD_BYTES];
                FrameRecord {
                    commit: ui,
                    ..Default::default()
                }
                .encode(&mut bytes);
                joiner.join(&mut bytes, &header, &shows, &Default::default()).unwrap();
                observed.push(u64::from(FrameRecord::decode(&bytes).unwrap().count(Count::Encoded)));
                previous_draw.push(last);
            }
            last = shows.drawn.map_or(0, |d| d.encoded);
            first = commit + 1;
            assert_eq!(observed, expected, "seed {seed}, commit {commit}");
        }
        assert_ne!(
            previous_draw, expected,
            "referee missed frame-end charging for seed {seed}"
        );
    }
}

#[test]
fn field_detect_seeded_shown_rules_finish_real_input_frames() {
    use crate::observe::PresentInput;
    use crate::profile::record::{PRESENT_RECORD_BYTES, PresentRecord};
    use crate::profile::{Joiner, Shows};

    let field = crate::TextField::new("");
    let mut s = scenario(move || crate::text_input(&field));
    s.act("focus", || field.focus.focus());
    s.settle().unwrap();
    let mut rng = Rng(319);
    let mut joiner = Joiner::default();
    let mut hits = [false; 4];
    for _ in 0..24 {
        s.type_text("x");
        let report = s.frame("edit").unwrap();
        let mut record = report.record.record;
        let long = rng.below(2) == 0;
        let late = rng.below(2) == 0;
        record.set_time(crate::profile::record::UiTime::Build, if long { 50_000_000 } else { 0 });
        let shown = record.t0_ns + if long { 65_000_000 } else { 49_999_999 };
        let members = [PresentInput {
            input_seq: record.first_input_seq,
            arrival_ns: shown.saturating_sub(if late { 50_000_001 } else { 50_000_000 }),
            kind: crate::observe::InputKind::Text,
        }];
        let present = PresentRecord {
            commit: record.commit,
            shown_ns: shown,
            target_ns: shown,
            ..PresentRecord::default()
        };
        let mut header = [0; PRESENT_RECORD_BYTES];
        present.encode(&mut header);
        let mut bytes = report.record.encode();
        record.encode(&mut bytes);
        let bits = joiner
            .join(
                &mut bytes,
                &header,
                &Shows::new(&members, 16_000_000, None),
                &crate::profile::Handled::new(&[record.first_input_seq], false),
            )
            .unwrap();
        assert_eq!((bits & 8 != 0, bits & 16 != 0), (long, late));
        hits[usize::from(long) * 2 + usize::from(late)] = true;
    }
    assert_eq!(hits, [true; 4]);
}

#[test]
fn field_detect_seeded_steady_redraw_checks_real_layout() {
    let width = Signal::new(20_u32);
    let mut s = scenario(move || div().width(move || crate::convert::u32_to_f32(width.get())));
    let mut rng = Rng(291);
    for i in 1..=16 {
        let broken = rng.below(3) == 0;
        s.act("width", || {
            width.set(21 + i * 13 % 71);
            if broken {
                FIELD.with(|f| f.acc.borrow_mut().cause_bits = 0);
            }
        });
        let r = s.frame("layout").unwrap();
        assert!(r.layout.misses > 0);
        assert_eq!(
            r.record.record.count(Count::LayoutRan),
            u32::try_from(r.layout.misses).unwrap()
        );
        assert_eq!(r.record.record.detectors, u32::from(broken));
    }
}

#[test]
fn field_detect_seeded_remount_counts_same_frame_only() {
    let show = Signal::labeled("details.key", true);
    let mut s = scenario(|| text("window"));
    let root = s.read(|| {
        crate::component::Root::new(move || {
            crate::component::show(move || show.get(), || once::component(|| text("row")).named("Row"))
        })
    });
    s.act("mount", || {
        root.resolve();
    });
    s.frame("baseline").unwrap();
    let mut rng = Rng(841);
    for i in 1..=16 {
        s.act("remove", || {
            show.set(false);
            root.resolve();
        });
        let same = rng.below(3) != 0;
        if !same {
            assert_eq!(s.frame("removed").unwrap().record.record.detectors & 4, 0);
        }
        s.act("insert", || {
            show.set(true);
            root.resolve();
        });
        let r = s.frame("inserted").unwrap();
        assert_eq!(
            r.record.record.count(Count::Remounts) > 0,
            same,
            "round {i}, entries {:?}",
            r.record.entries
        );
        assert_eq!(r.record.record.detectors & 4 != 0, same);
        assert_eq!(sum(&of(&r.record, Op::Remount)) > 0, same);
        for entry in of(&r.record, Op::Remount) {
            assert_eq!(label(entry.key.why), Some("details.key"), "{entry:?}");
        }
    }
}

#[test]
fn field_detect_keyed_rows_with_the_same_name_match_only_the_returning_key() {
    let rows = Signal::new(vec![17_u32]);
    let mut s = scenario(|| text("window"));
    let root = s.read(|| {
        crate::component::Root::new(move || {
            crate::component::each(
                move || rows.get(),
                |key| *key,
                |_| once::component(|| text("card")).named("Card"),
            )
        })
    });
    s.act("mount", || {
        root.resolve();
    });
    s.frame("mounted").unwrap();
    for (key, returns) in [(23, false), (23, true), (17, false), (17, true)] {
        s.act("remove and replace", || {
            rows.set(Vec::new());
            root.resolve();
            rows.set(vec![key]);
            root.resolve();
        });
        let r = s.frame("keyed card").unwrap();
        assert_eq!(r.record.record.count(Count::Remounts) > 0, returns);
        assert_eq!(r.record.record.detectors & 4 != 0, returns);
    }
}

#[test]
fn field_detect_remount_overflow_preserves_main_record() {
    let mut s = scenario(|| text("window"));
    s.act("retire more places than the bound", || {
        for place in 0..40 {
            unmounted(Site::ROOT, place);
        }
        for place in 0..40 {
            mounted(Site::ROOT, place, Cause::UNKNOWN);
        }
    });
    let r = s.frame("bounded remounts").unwrap();
    assert_eq!(r.record.record.count(Count::Remounts), 32);
    assert_eq!(r.record.record.count(Count::Unmounts), 40);
    assert_eq!(r.record.folded, 0);
}

#[test]
fn field_accept_ui_default_wheel_writes_scroll() {
    let h = crate::ScrollHandle::new();
    let mut s = scenario(move || {
        div()
            .height(80.)
            .width(140.)
            .overflow_y(crate::style::Overflow::Scroll)
            .track_scroll(&h)
            .on_wheel(|_| false)
            .child(
                div()
                    .height(800.)
                    .child(crate::text_bound(move || h.offset().1.to_string())),
            )
    });
    s.hover(20., 20.);
    s.settle().unwrap();
    assert!(s.wheel(18.));
    let r = s.frame("default wheel").unwrap();
    assert!(h.offset().1 > 0.);
    assert_ne!(r.record.cause_bits() & CauseKind::Scroll.bit(), 0);
    assert_eq!(r.record.cause_bits() & CauseKind::Signal.bit(), 0);
}

#[test]
fn field_accept_programmatic_scroll_preserves_app_writes_and_noop() {
    let h = crate::ScrollHandle::new();
    let app = Signal::labeled("app writes", 0);
    let mut s = scenario(move || {
        div()
            .height(80.)
            .width(140.)
            .overflow_y(crate::style::Overflow::Scroll)
            .track_scroll(&h)
            .child(
                div()
                    .height(800.)
                    .child(crate::text_bound(move || app.get().to_string())),
            )
    });
    s.settle().unwrap();
    s.act("app and handle", || {
        app.set(1);
        h.scroll_to((0., 64.));
        app.set(2);
    });
    let r = s.frame("mixed").unwrap();
    assert_eq!(r.record.cause_bits(), CauseKind::Scroll.bit() | CauseKind::Signal.bit());
    assert!(
        of(&r.record, Op::Binding)
            .iter()
            .any(|e| label(e.key.why) == Some("app writes"))
    );
    s.act("same offset", || h.scroll_to((0., 64.)));
    let r = s.frame("unchanged").unwrap();
    assert_eq!((r.record.writes(), r.record.cause_bits()), (0, 0));
}

fn at_scroll_end() -> (crate::Scenario, crate::ScrollHandle, Signal<u16>) {
    let h = crate::ScrollHandle::new();
    let rows = Signal::labeled("row count", 50_u16);
    let mut s = scenario(move || {
        div()
            .height(80.)
            .width(140.)
            .overflow_y(crate::Overflow::Scroll)
            .track_scroll(&h)
            .child(div().height(move || 20. * f32::from(rows.get())))
    });
    s.act("to end", || h.scroll_to((0., f32::MAX)));
    s.settle().unwrap();
    assert!(h.offset().1 > 0.);
    assert_eq!(h.offset().1, h.layout().unwrap().max.1);
    (s, h, rows)
}

#[test]
fn field_accept_append_and_scroll_to_max_uses_the_new_range() {
    let (mut s, h, rows) = at_scroll_end();
    let before = h.offset().1;
    let generation = h.generation();
    s.act("append and scroll", || {
        rows.set(60);
        h.scroll_to((0., f32::MAX));
        assert_eq!(FIELD.with(|f| f.acc.borrow().cause_bits) & CauseKind::Scroll.bit(), 0);
    });
    let r = s.frame("new bottom").unwrap();
    assert_eq!(h.offset().1, before + 200.);
    assert_eq!(h.generation(), generation.wrapping_add(1));
    assert_eq!(h.offset().1, h.layout().unwrap().max.1);
    assert_eq!(r.record.cause_bits(), CauseKind::Signal.bit() | CauseKind::Scroll.bit());
}

#[test]
fn field_accept_scroll_to_max_at_the_bottom_leaves_the_frame_silent() {
    let (mut s, h, rows) = at_scroll_end();
    let before = h.offset().1;
    let generation = h.generation();
    s.act("already at the end", || h.scroll_to((0., f32::MAX)));
    let r = s.frame("unchanged range").unwrap().record;
    assert_eq!((r.cause_bits(), r.record.detectors), (0, 0));
    assert_eq!(h.generation(), generation);
    for count in [
        Count::LayoutRan,
        Count::Placements,
        Count::ChunksRecorded,
        Count::ChunksMoved,
    ] {
        assert_eq!(r.record.count(count), 0, "{count:?}");
    }
    s.act("later append", || rows.set(60));
    s.frame("no pending jump").unwrap();
    assert_eq!(h.offset().1, before);
}

#[test]
fn field_accept_scroll_dismissal_inherits_the_scroller() {
    let seen = Rc::new(Cell::new(Cause::UNKNOWN));
    let observed = Rc::clone(&seen);
    let h = crate::ScrollHandle::new();
    let mut s = scenario(move || {
        let layer = crate::Layer::new()
            .dismiss(crate::DismissPolicy::NONE.scroll(true))
            .on_dismiss(move |_| {
                observed.set(now().1);
                crate::Dismiss::Close
            });
        div()
            .width(200.)
            .height(100.)
            .overflow_y(crate::Overflow::Scroll)
            .track_scroll(&h)
            .child(div().size(10.).child(crate::deferred(
                crate::Positioning::At { x: 5., y: 5. },
                div().size(5.).layer(layer),
            )))
            .child(div().height(1000.))
    });
    s.hover(150., 80.);
    s.settle().unwrap();
    assert!(s.wheel(40.));
    s.frame("scrolled owner").unwrap();
    assert_eq!(seen.get().kind(), CauseKind::Scroll);
}

#[test]
fn field_accept_plain_virtual_list_wheels_only_charge_scroll() {
    let list = crate::ListState::new(24.);
    let mut s =
        scenario(move || crate::virtual_each(&list, || 10_000, |i| i, |_| div().height(24.).child("row")).height(128.));
    s.hover(20., 50.);
    s.settle().unwrap();
    let mut edits = Rng(894);
    for _ in 0..32 {
        let dy = [12., 24., 48., 72.][edits.below(4)];
        assert!(s.wheel(dy));
        let r = s.frame("wheel").unwrap().record;
        assert_eq!(r.cause_bits(), CauseKind::Scroll.bit());
        assert_eq!(r.record.detectors, 0);
    }
}

#[test]
fn field_accept_virtual_list_jumps_charge_the_new_window_to_scroll() {
    let list = crate::ListState::new(24.);
    let mut s = scenario(move || crate::virtual_each(&list, || 10_000, |i| i, |_| div().height(24.)).height(128.));
    s.settle().unwrap();
    for row in [1, 6000, 9000, 2] {
        s.act("jump", || list.scroll_to_row(row));
        let r = s.frame("new window").unwrap().record;
        assert_eq!(list.anchor().row, row);
        assert_eq!(r.cause_bits(), CauseKind::Scroll.bit(), "row {row}");
    }
}

#[test]
fn field_accept_default_wheel_without_a_handle_records_scroll() {
    let mut s = scenario(|| {
        div()
            .height(80.)
            .width(140.)
            .overflow_y(crate::Overflow::Scroll)
            .on_wheel(|_| false)
            .child(div().height(800.))
    });
    s.hover(20., 20.);
    s.settle().unwrap();
    assert!(s.wheel(18.));
    assert_ne!(
        s.frame("untracked wheel").unwrap().record.cause_bits() & CauseKind::Scroll.bit(),
        0
    );
}

#[test]
fn field_accept_class26_unwinding_child_counts_on_entry() {
    let mut s = scenario(|| text("parent"));
    let root = s.read(|| {
        crate::component::Root::new(|| {
            once::component(|| -> Element { panic!("unwinding setup") }).named("UnwindingChild")
        })
    });
    let before = crate::component::stats().setups;
    assert!(catch_unwind(AssertUnwindSafe(|| root.resolve())).is_err());
    let names = crate::component::take_setups();
    assert_eq!(names.last(), Some(&"UnwindingChild"));
    assert_eq!(sum(&of(&end(), Op::Setup)), u64::try_from(names.len()).unwrap());
    assert_eq!(
        crate::component::stats().setups - before,
        u64::try_from(names.len()).unwrap()
    );
}

#[test]
fn field_detect_app_wheel_handler_preserves_its_signal_cause() {
    let wide = Signal::labeled("wheel zoom", false);
    let mut s = scenario(move || {
        div()
            .height(40.0)
            .width(move || if wide.get() { 100.0 } else { 80.0 })
            .on_wheel(move |_| {
                wide.set(true);
                true
            })
    });
    s.hover(20.0, 20.0);
    s.frame("hover").unwrap();
    s.wheel(18.0);
    let report = s.frame("app zoom").unwrap();
    let entries = of(&report.record, Op::Binding);
    assert!(entries.iter().any(|e| label(e.key.why) == Some("wheel zoom")));
    assert_eq!(report.record.record.detectors & 2, 0);
}

#[test]
fn field_detect_class40_scroll_uses_the_cause_and_frame_number() {
    let mut a = scenario(|| text("first"));
    let mut b = scenario(|| text("second"));
    let mut rng = Rng(40);
    let mut streak = 0;
    for _ in 0..24_u32 {
        let scroll = rng.below(5) != 0;
        streak = if scroll { streak + 1 } else { 0 };
        for (window, broken) in [(&mut a, true), (&mut b, false)] {
            let condition = broken && scroll;
            window.act("scroll", || {
                caused(CauseKind::Scroll);
                FIELD.with(|f| {
                    let site = Site::from_raw(7);
                    let why = if condition { Cause::scroll(site) } else { Cause::theme() };
                    f.profiler.count(
                        Key::new(site, why, Phase::Layout, Op::Measure),
                        crate::profile::RESIDENT,
                        1,
                        0,
                    );
                });
            });
            let r = window.frame("row paid").unwrap();
            assert_eq!(r.record.record.detectors & 2 != 0, broken && streak >= 3);
        }
    }
}

#[test]
fn field_detect_seeded_waste_uses_unchanged_outcomes() {
    let mut rng = Rng(64);
    for count in [63_u32, 64] {
        let source = Signal::new(0_usize);
        let mut s = scenario(move || {
            div().children((0..count).map(move |_| {
                div().width(move || {
                    let _ = source.get();
                    1.0
                })
            }))
        });
        for step in 1..=5 {
            let next = step * 20 + rng.below(13);
            s.act("resolve unchanged bindings", || source.set(next));
            let r = s.frame("binding outcomes").unwrap();
            assert_eq!(r.record.record.count(Count::BindingsUnchanged), count);
            assert_eq!(r.record.record.detectors & 32 != 0, step >= 3 && count == 64);
        }
    }
}

#[test]
fn field_detect_real_row_age_survives_layout_and_paint() {
    let width = Signal::new(40.0);
    let list = crate::ListState::new(24.0);
    let mut s = crate::Scenario::measuring(
        move || {
            crate::virtual_each(
                &list,
                || 50,
                |i| i,
                move |_| {
                    once::component(move || {
                        div()
                            .height(24.0)
                            .width(move || width.get())
                            .background(crate::Color::WHITE)
                    })
                    .named("RowBody")
                },
            )
            .height(96.0)
        },
        160,
        120,
        1.0,
    )
    .unwrap();
    let mount = s.frame("enter").unwrap();
    assert!(
        mount
            .record
            .entries
            .iter()
            .any(|e| e.flags & crate::profile::ENTERING != 0 && e.key.op == Op::LayoutRun)
    );
    s.act("resize rows", || width.set(60.0));
    let edit = s.frame("resident").unwrap();
    for op in [Op::Binding, Op::LayoutRun, Op::Record] {
        assert!(
            edit.record
                .entries
                .iter()
                .any(|e| e.key.op == op && e.flags & crate::profile::RESIDENT != 0),
            "{op:?}"
        );
    }
    assert_eq!(edit.record.record.detectors & 2, 0, "signal-caused work");
    for i in 1..=4_u32 {
        s.act("scroll invalidates resident row widths", || {
            let _scroll = enter(Site::ROOT, Cause::scroll(Site::ROOT));
            caused(CauseKind::Scroll);
            width.set(60.0 + crate::convert::u32_to_f32(i));
        });
        let r = s.frame("scroll layout").unwrap();
        assert_eq!(r.record.record.detectors & 2 != 0, i >= 3, "frame {i}");
    }
}

#[test]
fn field_detect_r2_sparse_inputs_use_exact_ids() {
    use crate::observe::{InputKind as Kind, PresentInput};
    use crate::profile::record::{PRESENT_RECORD_BYTES, PresentRecord};
    let mut s = scenario(|| text("window"));
    let (sink, mut feed) = crate::profile::pool();
    s.act("two UI inputs", || {
        sink.attach();
        for seq in [1, 3] {
            let _r = crate::observe::routing(seq, 0);
            let _event = input(InputKind::Key);
        }
        super::frame_requested();
    });
    let r = s.frame("UI 1 and 3").unwrap().record;
    assert_eq!((r.record.first_input_seq, r.record.inputs), (1, 2));
    let mut header = [0; PRESENT_RECORD_BYTES];
    PresentRecord {
        commit: r.record.commit,
        shown_ns: 70_000_000,
        target_ns: 70_000_000,
        ..Default::default()
    }
    .encode(&mut header);
    let mut first = PresentInput {
        input_seq: 1,
        arrival_ns: 69_000_000,
        kind: Kind::Other,
    };
    let mut click = first;
    click.input_seq = 3;
    click.kind = Kind::Click;
    click.arrival_ns = 3_000_000;
    let mut ids = Vec::new();
    assert_eq!(
        feed.drain(|_, handled| {
            assert!(!handled.truncated);
            ids.extend_from_slice(handled.seqs);
        }),
        1
    );
    assert_eq!(ids, [1, 3]);
    let join = |members: &[PresentInput]| {
        let mut bytes = r.encode();
        crate::profile::Joiner::default()
            .join(
                &mut bytes,
                &header,
                &crate::profile::Shows::new(members, 16_000_000, None),
                &crate::profile::Handled::new(&ids, false),
            )
            .unwrap()
            & 16
    };
    assert_eq!(join(&[first, click]), 16);
    first.input_seq = 2;
    first.kind = Kind::Click;
    first.arrival_ns = 1;
    assert_eq!(join(&[first]), 0);
}

#[test]
fn field_detect_r2_unretained_inputs_are_counted_without_guessing() {
    use crate::observe::{InputKind as Kind, PresentInput};
    use crate::profile::record::{
        BLOCK_ENTRY_BYTES, BLOCK_HEADER_BYTES, FRAME_RECORD_BYTES, PRESENT_RECORD_BYTES, PresentRecord,
    };
    let mut s = scenario(|| text("window"));
    let (sink, mut feed) = crate::profile::pool();
    s.act("129 routed keys", || {
        sink.attach();
        for seq in 1..=129 {
            let _r = crate::observe::routing(seq, 0);
            let _event = input(InputKind::Key);
        }
        super::frame_requested();
    });
    let frame = s.frame("overflow").unwrap().record.record;
    let mut header = [0; PRESENT_RECORD_BYTES];
    PresentRecord {
        commit: frame.commit,
        shown_ns: 90_000_000,
        target_ns: 90_000_000,
        ..Default::default()
    }
    .encode(&mut header);
    let member = PresentInput {
        input_seq: 129,
        kind: Kind::Key,
        arrival_ns: 1,
    };
    let shows = crate::profile::Shows::new(std::slice::from_ref(&member), 16_000_000, None);
    let mut joiner = crate::profile::Joiner::default();
    assert_eq!(
        feed.drain(|block, handled| {
            assert!(handled.truncated);
            assert!(handled.seqs.iter().copied().eq(1..=128));
            let (entries, _) = crate::profile::record::decode_block(&block[FRAME_RECORD_BYTES..]).unwrap();
            assert_eq!(
                block.len(),
                FRAME_RECORD_BYTES + BLOCK_HEADER_BYTES + entries.len() * BLOCK_ENTRY_BYTES
            );
            assert_eq!(
                joiner.join(&mut block.to_vec(), &header, &shows, handled).unwrap() & 16,
                0
            );
        }),
        1
    );
    assert_eq!(joiner.unjudged_inputs(), 1);
    let mut unshown = crate::profile::Joiner::default();
    let mut bytes = [0; FRAME_RECORD_BYTES];
    frame.encode(&mut bytes);
    assert_eq!(unshown.unshown(&mut bytes) & 16, 0);
    assert_eq!(unshown.unjudged_inputs(), 1);
}

#[test]
fn field_detect_r2_class26_nested_binding_time() {
    let edit = Signal::new(false);
    let mut s = scenario(move || {
        div().width(move || {
            if edit.get() {
                std::thread::sleep(std::time::Duration::from_millis(28));
                41.0
            } else {
                40.0
            }
        })
    });
    s.act("edit", || edit.set(true));
    let report = s.frame("layout binding").unwrap();
    let r = report.record.record;
    let layout = u64::try_from(report.timings.layout.as_nanos()).unwrap();
    assert_eq!(u64::from(r.time(crate::profile::record::UiTime::Layout)), layout);
    assert!(layout >= 28_000_000);
    assert_eq!(
        r.ui_work_ns(),
        u64::try_from(report.timings.total().as_nanos()).unwrap()
    );
    let mut bytes = report.record.encode();
    assert_eq!(
        crate::profile::Joiner::default().unshown(&mut bytes) & 8,
        u32::from(report.timings.total().as_millis() >= 50) * 8
    );
}

#[test]
fn field_detect_r2_class20_transition_ticks() {
    for property in [crate::Properties::BACKGROUND, crate::Properties::WIDTH] {
        let active = Signal::new(false);
        let mut s = scenario(move || {
            div()
                .height(30.0)
                .width(move || if active.get() { 80. } else { 20. })
                .background(move || {
                    if active.get() {
                        crate::Color::WHITE
                    } else {
                        crate::Color::BLACK
                    }
                })
                .duration_ms(300.)
                .transition(property)
        });
        s.play_motion();
        s.act("toggle", || active.set(true));
        s.frame("start").unwrap();
        let mut bits = 0;
        for _ in 0..10 {
            s.wait(std::time::Duration::from_millis(30));
            bits |= s.frame("tick").unwrap().record.record.detectors;
        }
        assert_eq!(bits, 0);
    }
}

#[test]
fn field_detect_r2_class20_focused_caret_blink() {
    let field = crate::TextField::new("cursor");
    let mut s = scenario(move || crate::text_input(&field));
    s.play_motion();
    s.act("focus", || field.focus.focus());
    s.settle().unwrap();
    let mut causes = 0;
    let mut bits = 0;
    for _ in 0..12 {
        s.wait(std::time::Duration::from_millis(100));
        let r = s.frame("blink").unwrap().record.record;
        causes |= r.cause_bits;
        bits |= r.detectors;
    }
    assert_eq!(bits, 0);
    assert_ne!(causes & CauseKind::Timer.bit(), 0);
}

#[test]
fn field_detect_r2_dynamic_view_pages_are_distinct() {
    let page = Signal::new(0);
    let mut s = scenario(move || {
        crate::component::dynamic_view(move || page.get(), |_| once::component(|| text("page")).named("Page"))
    });
    for next in 1..=4 {
        s.act("page", || page.set(next));
        assert_eq!(s.frame("switch").unwrap().record.record.detectors & 4, 0);
    }
}

#[test]
fn field_detect_r2_distinct_keys_with_shared_hash_are_distinct_places() {
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Asset(u32, u32);
    impl std::hash::Hash for Asset {
        fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
            self.0.hash(h);
        }
    }
    let rows = Signal::new(vec![Asset(73, 1)]);
    let mut s = scenario(|| text("window"));
    let root = s.read(|| {
        crate::component::Root::new(move || crate::component::each(move || rows.get(), Clone::clone, |_| text("asset")))
    });
    s.act("mount", || {
        root.resolve();
    });
    s.frame("baseline").unwrap();
    s.act("replace", || {
        rows.set(vec![]);
        root.resolve();
        rows.set(vec![Asset(73, 2)]);
        root.resolve();
    });
    assert_eq!(s.frame("different key").unwrap().record.record.detectors & 4, 0);
    let mut rng = Rng(841);
    let mut current = 2;
    for _ in 0..16 {
        let next = u32::try_from(rng.below(4)).unwrap();
        s.act("colliding keys", || {
            rows.set(Vec::new());
            root.resolve();
            rows.set(vec![Asset(73, next)]);
            root.resolve();
        });
        assert_eq!(
            s.frame("replacement").unwrap().record.record.detectors & 4 != 0,
            next == current
        );
        current = next;
    }
}

#[test]
fn field_detect_r2_class41_unmount_overflow_preserves_attribution() {
    let rows = Signal::new((0..40).collect::<Vec<u32>>());
    let mut s = scenario(move || {
        crate::component::each(
            move || rows.get(),
            |x| *x,
            |_| once::component(|| text("card")).named("Card"),
        )
    });
    let (sink, mut feed) = crate::profile::pool();
    s.act("remove all", || {
        sink.attach();
        rows.set(vec![])
    });

    let r = s.frame("empty").unwrap().record;
    assert!(r.record.count(Count::Unmounts) >= 40);
    assert_eq!(
        feed.drain(|block, _| {
            use crate::profile::record::{BLOCK_FOLDED, FRAME_RECORD_BYTES, decode_block};
            let attribution = &block[FRAME_RECORD_BYTES..];
            let (_, folded) = decode_block(attribution).unwrap();
            assert_eq!(folded, 0);
            assert_eq!(attribution[1] & BLOCK_FOLDED, 0);
        }),
        1
    );
    assert_eq!(r.folded, 0);
    assert!(
        r.entries
            .iter()
            .filter(|e| e.key.op == Op::Unmount)
            .all(|e| e.key.site != Site::OTHER)
    );
}

#[test]
fn field_detect_r2_frame_clear_does_not_reenter_rows() {
    let mut s = scenario(|| text("window"));
    s.act("clear", || {
        FIELD.with(|f| f.clear());
        let stamp = crate::layout::engine::attr::RowStamp::new();
        FIELD.with(|f| f.clear());
        assert_eq!(stamp.flags(row_epoch()), crate::profile::RESIDENT);
    });
}

#[test]
fn field_detect_r2_on_time_24hz_frame_only_counts_work() {
    use crate::profile::record::{FRAME_RECORD_BYTES, PRESENT_RECORD_BYTES, PresentRecord, UiTime};
    let mut frame = FrameRecord {
        commit: 1,
        t0_ns: 5_000_000,
        ..Default::default()
    };
    frame.set_time(UiTime::Layout, 2_000_000);
    let mut bytes = [0; FRAME_RECORD_BYTES];
    frame.encode(&mut bytes);
    let mut header = [0; PRESENT_RECORD_BYTES];
    PresentRecord {
        commit: 1,
        target_ns: 83_333_334,
        shown_ns: 83_333_334,
        ..Default::default()
    }
    .encode(&mut header);
    assert_eq!(
        crate::profile::Joiner::default().join(
            &mut bytes,
            &header,
            &crate::profile::Shows::new(&[], 41_666_667, None),
            &crate::profile::Handled::default()
        ),
        Some(0)
    );
}

#[test]
fn field_detect_r2_class20_wheel_with_sticky_header() {
    let list = crate::ListState::new(24.0);
    let mut s = scenario(move || {
        crate::virtual_each(
            &list,
            || 10_000,
            |i| i,
            |row| {
                let body = div().height(24.0);
                if row.key() == 0 {
                    body.sticky(crate::Sticky::top(0.)).child("header")
                } else {
                    body.child("row")
                }
            },
        )
        .height(128.0)
    });
    s.hover(32., 60.);
    s.settle().unwrap();
    for _ in 0..6 {
        assert!(s.wheel(24.));
        let r = s.frame("wheel").unwrap().record.record;
        assert_ne!(r.cause_bits & CauseKind::Scroll.bit(), 0);
        assert_eq!(r.detectors, 0);
    }
}

fn counter() -> Rc<Cell<u32>> {
    Rc::new(Cell::new(0))
}

fn bump(c: &Cell<u32>) {
    c.set(c.get().saturating_add(1));
}

/// End a frame outside a pipeline: what the thread's profile gathered so
/// far, as a record, and a fresh tally.
fn end() -> Frame {
    let mut frame = Frame::default();
    end_frame(&FrameEnd::default(), &mut frame);
    frame
}

fn of(frame: &Frame, op: Op) -> Vec<Entry> {
    frame.entries.iter().filter(|e| e.key.op == op).copied().collect()
}

fn sum(entries: &[Entry]) -> u64 {
    entries.iter().map(|e| u64::from(e.count)).sum()
}

fn label(cause: Cause) -> Option<&'static str> {
    match name_of(cause) {
        Some(Name::Label(l)) => Some(l),
        _ => None,
    }
}

fn scenario<E: IntoElement>(view: impl FnOnce() -> E + Clone + 'static) -> crate::Scenario {
    let mut s = crate::Scenario::measuring(view, 320, 240, 1.0).expect("a scenario");
    if crate::app::cold_check_asked() {
        s.check_cold(true);
    }
    s.frame("mount").expect("mounted");
    s
}

#[test]
fn field_attr_warmed_recording_folds_without_allocating() {
    use crate::layout::engine::attr;
    let mut frame = Frame::default();
    let mut record = || {
        let cause = Cause::theme();
        let pass = attr::begin(cause);
        for id in 10..3_010 {
            let _op = attr::open(Op::LayoutRun, Site::from_raw(id), cause, pass);
        }
        attr::take();
        end_frame(&FrameEnd::default(), &mut frame);
    };
    record();
    assert_eq!(crate::heap::allocations(record).1, 0);
    assert_eq!(sum(&of(&frame, Op::LayoutRun)), 3_000);
}

#[test]
fn field_attr_unwind_and_full_tally_conserve_layout_work() {
    use crate::layout::engine::attr;
    let cause = Cause::resize(2);
    let pass = attr::begin(cause);
    let count = 2_048;
    let outcome = catch_unwind(|| {
        let _parent = attr::open(Op::LayoutRun, Site::ROOT, cause, pass);
        for i in 0..count {
            let mut child = attr::open(Op::LayoutRun, Site::from_raw(i + 10), cause, pass);
            child.unchanged(true);
        }
        panic!("the outer run unwound");
    });
    assert!(outcome.is_err());
    attr::take();
    let entries = of(&end(), Op::LayoutRun);
    assert_eq!(sum(&entries), u64::from(count + 1));
    assert_eq!(entries.iter().map(|e| e.unchanged).sum::<u32>(), count);
}

#[test]
fn field_attr_clean_pass_cannot_spend_an_earlier_mark() {
    use crate::layout::engine::attr;
    let site = intern_site(Site::ROOT, "leaf");
    let stale = Cause::mount(site);
    let old = attr::begin(stale);
    let current = Cause::resize(3);
    attr::begin(current);
    drop(attr::open(Op::LayoutRun, site, stale, old));
    attr::take();
    let entries = of(&end(), Op::LayoutRun);
    assert_eq!(sum(&entries), 1);
    assert_eq!(entries[0].key.why, current);
}

#[test]
fn field_attr_ownerless_callback_is_charged_at_the_gate() {
    end();
    let route = input(crate::profile::InputKind::Key);
    crate::engine::call_out(crate::engine::Site::Callback, || ()).unwrap();
    drop(route);
    assert_eq!(sum(&of(&end(), Op::Handler)), 1);
}

#[test]
fn field_attr_binding_outcomes_belong_to_the_component() {
    let tick = Signal::labeled("tick", 1_u32);
    let mut s = scenario(move || {
        once::component(move || {
            div()
                .width(move || crate::convert::u32_to_f32(tick.get()))
                .child(crate::text_bound(move || {
                    tick.get();
                    String::from("fixed")
                }))
        })
        .named("TwoBindings")
    });
    s.act("tick", || tick.set(2));
    let report = s.frame("two runs").unwrap();
    let ops = of(&report.record, Op::Binding);
    assert_eq!(sum(&ops), 2);
    assert_eq!(ops.iter().map(|e| e.unchanged).sum::<u32>(), 1);
    for e in ops {
        assert!(site_labelled(e.key.site, "TwoBindings"), "{}", site_path(e.key.site));
        assert_eq!(label(e.key.why), Some("tick"));
    }
}

#[test]
fn shared_binding_boundaries_stop_at_clean_siblings() {
    let ends = Signal::labeled("ends", 0_u32);
    let middle = Signal::labeled("middle", 0_u32);
    let mut s = scenario(move || {
        div()
            .width(move || crate::convert::u32_to_f32(ends.get()))
            .height(move || crate::convert::u32_to_f32(middle.get()))
            .opacity(move || if ends.get() == 0 { 0.5 } else { 1.0 })
    });
    for step in 1..=16 {
        let adjacent = step % 2 == 0;
        s.act("edit bindings", || {
            ends.set(step);
            if adjacent {
                middle.set(step);
            }
        });
        let frame = s.frame("resolve").unwrap();
        assert_eq!(sum(&of(&frame.record, Op::Binding)), if adjacent { 3 } else { 2 });
        assert_eq!(frame.record.shared_boundaries(), if adjacent { 2 } else { 0 });
    }
}

#[test]
fn field_attr_seeded_layout_and_paint_conserve_the_edit() {
    for broken in [false, true] {
        FIELD.with(|f| f.drop_record_cause.set(broken));
        seeded_edits(broken);
    }
    FIELD.with(|f| f.drop_record_cause.set(false));
}

#[test]
fn nested_window_frame_preserves_outer_layout_counts() {
    let inner = Rc::new(std::cell::RefCell::new(scenario(|| text("B"))));
    inner.borrow_mut().settle().unwrap();
    let draw = Signal::new(false);
    let mut outer = scenario(move || {
        let inner = Rc::clone(&inner);
        div().width(move || {
            if draw.get() {
                // The independent cold tree computes the same width. Only the
                // live binding can drive another live window's pipeline.
                if !crate::engine::is_cold() {
                    inner.borrow_mut().frame("B").unwrap();
                }
                80.0
            } else {
                40.0
            }
        })
    });
    outer.settle().unwrap();
    outer.act("resize child", || draw.set(true));
    let report = outer.frame("A").unwrap();
    assert!(report.layout.misses > 0);
    assert_eq!(sum(&of(&report.record, Op::LayoutRun)), report.layout.misses);
}

#[test]
fn newly_visible_text_inherits_the_show_signals_cause() {
    let visible = Signal::labeled("visible", false);
    let mut s = scenario(move || crate::component::show(move || visible.get(), || text("now visible")));
    s.settle().unwrap();
    s.act("show", || visible.set(true));
    let report = s.frame("show").unwrap();
    let shapes = of(&report.record, Op::Shape);
    assert!(report.shaped > 0);
    assert_eq!(sum(&shapes), report.shaped);
    for e in shapes {
        assert_eq!(
            (e.key.why.kind(), label(e.key.why)),
            (CauseKind::Signal, Some("visible")),
            "{e:?}"
        );
    }
}

#[test]
fn nonreading_parent_inherits_the_changed_child_ranges_cause() {
    let reveal = Signal::labeled("reveal", false);
    let remove = Signal::labeled("remove", false);
    let mut s = scenario(move || {
        div()
            .width(80.)
            .background(crate::Color::WHITE)
            .child(crate::component::show(
                move || reveal.get() && !remove.get(),
                || text("row"),
            ))
    });
    s.settle().unwrap();
    for (write, expected) in [(reveal, "reveal"), (remove, "remove")] {
        s.act("change range", || write.set(true));
        let report = s.frame("publish").unwrap();
        assert!(report.layout.misses > 0);
        for op in [Op::LayoutRun, Op::Record, Op::Shape] {
            for entry in of(&report.record, op) {
                assert_eq!(label(entry.key.why), Some(expected), "{op:?} {entry:?}");
            }
        }
    }
}

#[test]
fn unchanged_sibling_range_does_not_take_the_changed_ranges_cause() {
    let idle = Signal::labeled("idle", 0);
    let reveal = Signal::labeled("reveal", false);
    let mut s = scenario(move || {
        div()
            .background(crate::Color::WHITE)
            .child(crate::component::show(move || idle.get() > 10, || text("hidden")))
            .child(crate::component::show(move || reveal.get(), || text("row")))
    });
    s.settle().unwrap();
    s.act("publish", || {
        idle.set(1);
        reveal.set(true);
    });
    let report = s.frame("publish").unwrap();
    let entries = of(&report.record, Op::LayoutRun);
    assert!(sum(&entries) > 0);
    for entry in entries {
        assert_eq!(label(entry.key.why), Some("reveal"), "{entry:?}");
    }
}

#[test]
fn repro_cl_record_cause_lost_when_an_input_lays_out_first() {
    let width = Signal::labeled("edited width", 40.0_f32);
    let mut s = scenario(move || {
        div().child(
            once::component(move || {
                div()
                    .width(move || width.get())
                    .height(25.0)
                    .background(crate::Color::WHITE)
                    .child(crate::text_bound(move || width.get().to_string()))
            })
            .named("Resizable"),
        )
    });
    s.settle().unwrap();
    for (value, input) in [(70., false), (110., true)] {
        s.act("width", || width.set(value));
        if input {
            s.send(crate::window::Input::PointerMoved { x: 190., y: 190. });
        }
        let report = s.frame("edit").unwrap();
        let records = of(&report.record, Op::Record);
        assert!(report.paint.recorded > 0);
        assert_eq!(sum(&records), u64::try_from(report.paint.recorded).unwrap());
        for e in records {
            assert_eq!(label(e.key.why), Some("edited width"), "{e:?}");
        }
    }
}

#[test]
fn outer_owner_wins_when_both_claims_share_a_component_site() {
    let mut s = scenario(|| text("page"));
    let mut held = None;
    s.act("claim inner first", || {
        held = Some(Scope::new().run(|| {
            let nested = Scope::new().run(crate::profile::auto_page);
            nested.name("inner");
            (nested, crate::profile::auto_page())
        }));
    });
    assert_eq!(s.frame("winner").unwrap().record.record.page, Page::NONE);
    drop(held);
}

#[test]
fn closing_current_windows_leaves_no_parked_slots() {
    for id in 1..=32 {
        window(id);
        window_gone(id);
        window(0);
    }
    FIELD.with(|f| assert_eq!(f.parked.borrow().len(), 0));
}

#[test]
fn enabling_an_enabled_profile_keeps_the_page_claim() {
    let mut s = scenario(|| text("page"));
    let mut held = None;
    s.act("claim", || {
        let claim = crate::profile::auto_page();
        claim.name("active");
        held = Some(claim);
        crate::profile::enable(true);
    });
    assert_ne!(s.frame("winner").unwrap().record.record.page, Page::NONE);
    drop(held);
}

#[test]
fn structural_edits_preserve_causes_across_inputs_windows_and_scopes() {
    use crate::component::show;
    for seed in 1..=16_u32 {
        let mut random = seed;
        let visible = Signal::labeled("visibility", false);
        let idle = Signal::labeled("unchanged sibling", 0_u32);
        let width = Signal::labeled("size", 45_u32);
        let nested = Rc::new(Cell::new(false));
        let inner = Rc::new(std::cell::RefCell::new(scenario(|| text("other window"))));
        inner.borrow_mut().settle().unwrap();
        let draw = Rc::clone(&nested);
        let mut s = scenario(move || {
            let draw = Rc::clone(&draw);
            let inner = Rc::clone(&inner);
            div()
                .width(move || {
                    let shown = seed % 2 == 0 && visible.get();
                    if draw.get() && !crate::engine::is_cold() {
                        inner.borrow_mut().frame("nested").unwrap();
                    }
                    crate::convert::u32_to_f32(width.get()) + if shown { 1. } else { 0. }
                })
                .background(crate::Color::WHITE)
                .child(show(move || idle.get() > 100, || text("unused range")))
                .child(show(
                    move || visible.get(),
                    move || crate::text_bound(move || width.get().to_string()),
                ))
        });
        s.settle().unwrap();
        let mut claims = None;
        s.act("nested owners", || {
            claims = Some(Scope::new().run(|| {
                let inner = Scope::new().run(crate::profile::auto_page);
                inner.name("nested");
                let outer = crate::profile::auto_page();
                outer.name("outer");
                (outer, inner)
            }));
        });
        let mut shown = false;
        for step in 0..12 {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            nested.set(random & 2 != 0);
            let expected = if random & 0x10000 == 0 {
                shown = !shown;
                s.act("toggle", || {
                    if random & 8 != 0 {
                        idle.set(step + 1);
                    }
                    visible.set(shown);
                });
                "visibility"
            } else {
                s.act("resize", || width.set(50 + step));
                "size"
            };
            if random & 4 != 0 {
                s.send(crate::window::Input::PointerMoved { x: 190., y: 190. });
            }
            let report = s.frame("edit").unwrap();
            assert_eq!(report.record.record.detectors, 0, "seed {seed} step {step}");
            for (op, count) in [
                (Op::LayoutRun, report.layout.misses),
                (Op::Shape, report.shaped),
                (Op::Record, u64::try_from(report.paint.recorded).unwrap()),
            ] {
                let entries = of(&report.record, op);
                assert_eq!(sum(&entries), count, "seed {seed} step {step} {op:?}");
                for e in entries {
                    assert_eq!(
                        (e.key.why.kind(), label(e.key.why)),
                        (CauseKind::Signal, Some(expected)),
                        "seed {seed} step {step} {op:?}"
                    );
                }
            }
            assert_eq!(
                page_name(report.record.record.page),
                Some(PageName::Named("outer")),
                "seed {seed}"
            );
        }
        drop(claims);
    }
}

fn seeded_edits(broken: bool) {
    let width = Signal::labeled("edited width", 40_u32);
    let mut s = scenario(move || {
        div().child(
            once::component(move || {
                div()
                    .width(move || crate::convert::u32_to_f32(width.get()))
                    .height(25.0)
                    .background(crate::Color::WHITE)
                    .child(crate::text_bound(move || width.get().to_string()))
            })
            .named("Resizable"),
        )
    });
    for seed in 1_u32..=16 {
        s.act("width", || {
            width.set(60_u32.saturating_add(seed.wrapping_mul(2_654_435_761) % 150))
        });
        let report = s.frame("edit").unwrap();
        assert_eq!(report.record.record.detectors, 0, "seed {seed}");
        assert!(report.layout.misses > 0 && report.paint.recorded > 0, "seed {seed}");
        let mut explained = true;
        for (op, count) in [
            (Op::LayoutRun, report.layout.misses),
            (Op::Shape, report.shaped),
            (Op::Record, u64::try_from(report.paint.recorded).unwrap()),
        ] {
            let entries = of(&report.record, op);
            assert_eq!(sum(&entries), count, "seed {seed}, {op:?}");
            for e in entries {
                explained &= label(e.key.why) == Some("edited width");
            }
        }
        assert_eq!(explained, !broken, "seed {seed}");
    }
}

// ── causes (§3.2) ────────────────────────────────────────────────────────

#[test]
fn an_effects_write_carries_the_root_write_down_its_chain() {
    let a = Signal::labeled("a", 0_i32);
    let b = Signal::labeled("b", 0_i32);
    let seen = counter();
    let s = Rc::clone(&seen);
    let _relay = Effect::new(move || b.set(a.get()));
    let _sink = Effect::new(move || {
        b.get();
        bump(&s);
    });
    end();
    a.set(1);
    let frame = end();
    let effects = of(&frame, Op::Effect);
    assert_eq!(sum(&effects), 2, "the relay and the sink ran: {effects:?}");
    for e in &effects {
        assert_eq!(
            label(e.key.why),
            Some("a"),
            "the sink's cause is the root write, not b's: {e:?}"
        );
        assert_eq!(e.key.phase, Phase::Effects);
    }
    assert_eq!(seen.get(), 2);
    assert_eq!(frame.writes(), 2, "a and b were written");
    let top: Vec<_> = frame.record.top_writes.iter().filter(|t| t.writes > 0).collect();
    assert_eq!(top.len(), 2, "{top:?}");
    assert_eq!(
        frame.cause_bits(),
        CauseKind::Signal.bit(),
        "only a root write caused the frame; b's write inherited"
    );
}

#[test]
fn a_write_with_no_reader_is_counted_but_causes_nothing() {
    let a = Signal::labeled("alone", 0_i32);
    end();
    a.set(1);
    let frame = end();
    assert_eq!(frame.writes(), 1);
    assert_eq!(frame.cause_bits(), 0, "nothing was woken");
    assert!(frame.entries.is_empty());
}

// ── class 1: a panic in user code ────────────────────────────────────────

#[test]
fn class1_a_panicking_effect_is_charged_and_leaves_no_span_open() {
    let a = Signal::labeled("boom", 0_i32);
    let _e = Effect::new(move || {
        assert!(a.get() != 1, "boom");
    });
    end();
    let caught = catch_unwind(AssertUnwindSafe(|| a.set(1)));
    assert!(caught.is_err(), "the panic reached the writer");
    assert_eq!(depth(), 0, "the span closed as it unwound");
    assert_eq!(now(), (Site::ROOT, Cause::UNKNOWN), "site and cause restored");
    assert_eq!(faults(), super::super::span::Faults::default());
    let frame = end();
    assert_eq!(sum(&of(&frame, Op::Effect)), 1, "the run that panicked is an op");
}

#[test]
fn class1_a_panicking_setup_and_handler_leave_the_profile_whole() {
    let show = Signal::labeled("show", false);
    let mut s = scenario(move || {
        div().size(pct(100.0)).child(crate::component::show(
            move || show.get(),
            move || {
                once::component(|| -> Element {
                    panic!("setup panics");
                })
                .named("Panics")
            },
        ))
    });
    s.act("show", || show.set(true));
    let frame = catch_unwind(AssertUnwindSafe(|| s.frame("the setup panics")));
    assert_eq!(depth(), 0, "no span left open by the setup: {}", frame.is_ok());
    assert_eq!(now(), (Site::ROOT, Cause::UNKNOWN));

    let clicked = Signal::labeled("clicked", 0_i32);
    let mut s = scenario(move || {
        div().size(pct(100.0)).child(once::component(move || {
            div().width(100.0).height(40.0).child(text("press")).on_click(move |_| {
                clicked.set(1);
                panic!("handler panics");
            })
        }))
    });
    let (x, y) = s.locate("press").expect("the button");
    let caught = catch_unwind(AssertUnwindSafe(|| s.click(x, y)));
    assert_eq!(depth(), 0, "no span left open by the handler: {}", caught.is_ok());
    assert!(!routing(), "the input's routing ended as it unwound");
    let report = catch_unwind(AssertUnwindSafe(|| s.frame("after the panic")));
    if let Ok(Ok(report)) = report {
        let handlers = of(&report.record, Op::Handler);
        assert_eq!(sum(&handlers), 1, "the handler that panicked is an op: {handlers:?}");
    }
}

// ── class 2: re-entry ────────────────────────────────────────────────────

#[test]
fn class2_a_handler_that_calls_a_callback_is_one_op() {
    let hits = Signal::labeled("hits", 0_i32);
    let nested = counter();
    let n = Rc::clone(&nested);
    let mut s = scenario(move || {
        let n = Rc::clone(&n);
        div().size(pct(100.0)).child(once::component(move || {
            let inner = crate::Callback::new({
                let n = Rc::clone(&n);
                move |(): ()| bump(&n)
            });
            div().width(100.0).height(40.0).child(text("press")).on_click(move |_| {
                inner.call(());
                hits.update(|h| *h = h.saturating_add(1));
            })
        }))
    });
    let (x, y) = s.locate("press").expect("the button");
    s.click(x, y);
    let report = s.frame("clicked").expect("a frame");
    assert_eq!(nested.get(), 1);
    let handlers = of(&report.record, Op::Handler);
    assert_eq!(
        sum(&handlers),
        1,
        "what one handler reaches is part of it: {handlers:?}"
    );
    let h = handlers.first().copied().expect("a handler op");
    assert_eq!(h.key.why.kind(), CauseKind::Input);
    assert_eq!(h.key.phase, Phase::Input);
    assert_ne!(h.key.site, Site::ROOT, "charged at the instance that owns it");
    assert!(report.record.cause_bits() & CauseKind::Input.bit() != 0);
    assert!(report.record.record.inputs >= 1);
    assert_eq!(depth(), 0);
}

#[test]
fn class2_an_effect_that_writes_what_it_reads_settles_with_one_cause() {
    let a = Signal::labeled("loop", 0_i32);
    let ran = counter();
    let r = Rc::clone(&ran);
    let _e = Effect::new(move || {
        bump(&r);
        let v = a.get();
        if v == 1 {
            a.set(2);
        }
    });
    end();
    let before = ran.get();
    a.set(1);
    // Its own write does not wake the run that made it (alien-signals): it
    // runs again at the next flush, not in this one.
    let runs = ran.get().saturating_sub(before);
    let frame = end();
    assert_eq!(a.get_untracked(), 2, "it wrote what it reads");
    let effects = of(&frame, Op::Effect);
    assert_eq!(sum(&effects), u64::from(runs), "one op per run: {:?}", frame.entries);
    assert_eq!(frame.writes(), 2, "the root write and its own");
    assert!(effects.iter().all(|e| label(e.key.why) == Some("loop")), "{effects:?}");
    // The run its own write left pending is for the root write too.
    let later_runs = ran.get().saturating_sub(before).saturating_sub(runs);
    assert_eq!(later_runs, 1, "it ran once more, after its flush");
    let later = end();
    let effects = of(&later, Op::Effect);
    assert_eq!(sum(&effects), u64::from(later_runs));
    assert!(effects.iter().all(|e| label(e.key.why) == Some("loop")), "{effects:?}");
    assert_eq!(depth(), 0);
}

// ── class 3: disposal mid-flight ─────────────────────────────────────────

#[test]
fn class3_an_effect_that_disposes_its_own_scope_closes_its_op() {
    let a = Signal::labeled("dispose", 0_i32);
    let scope = Scope::new();
    let ran = counter();
    let r = Rc::clone(&ran);
    scope.run(|| {
        Effect::new(move || {
            if a.get() == 1 {
                scope.dispose();
            }
            bump(&r);
        })
    });
    end();
    a.set(1);
    a.set(2);
    let frame = end();
    assert_eq!(ran.get(), 2, "it ran at its making and once more");
    assert_eq!(
        sum(&of(&frame, Op::Effect)),
        1,
        "the run that disposed it is one op; none after"
    );
    assert_eq!(depth(), 0);
    assert_eq!(faults(), super::super::span::Faults::default());
}

#[test]
fn class3_a_remounted_path_keeps_its_site_and_new_paths_never_reuse_one() {
    let show = Signal::labeled("show", true);
    let mut s = scenario(move || {
        div().size(pct(100.0)).child(crate::component::show(
            move || show.get(),
            || once::component(|| text("child")).named("Child"),
        ))
    });
    let sites = |r: &FrameReport| -> Vec<Site> { of(&r.record, Op::Setup).iter().map(|e| e.key.site).collect() };
    s.act("hide", || show.set(false));
    let hidden = s.frame("hidden").expect("a frame");
    let gone: Vec<Site> = of(&hidden.record, Op::Unmount).iter().map(|e| e.key.site).collect();
    assert!(!gone.is_empty(), "the row and its child unmounted");
    s.act("show", || show.set(true));
    let shown = s.frame("shown").expect("a frame");
    let again = sites(&shown);
    assert!(!again.is_empty());
    for site in &again {
        assert!(
            gone.contains(site),
            "{} mounted again at the site it left",
            site_path(*site)
        );
    }
}

// ── class 12: a cold check is not charged to the live frame ──────────────

#[test]
fn class12_a_cold_check_charges_nothing_to_the_live_frame() {
    let show = Signal::labeled("show", false);
    let mut s = crate::Scenario::measuring(
        move || {
            div().size(pct(100.0)).child(crate::component::show(
                move || show.get(),
                || once::component(|| text("child")).named("Child"),
            ))
        },
        320,
        240,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.frame("mount").expect("mounted");
    let before = crate::component::stats();
    let rows = crate::component::structure_stats();
    s.act("show", || show.set(true));
    let report = s.frame("shown").expect("a frame");
    let setups = crate::component::stats().setups.saturating_sub(before.setups);
    let mounts = crate::component::structure_stats().mounts.saturating_sub(rows.mounts);
    let charged = u64::from(report.record.record.count(Count::Setups));
    assert_eq!(
        charged,
        setups.saturating_add(mounts),
        "the live setups only, never the check's"
    );
    assert!(charged >= 1);
}

/// FIELD-SEND-A (issue 846): a cold check's profile is its own and thrown
/// away, but the live frames it checks still write their blocks into the
/// pool attached on the thread.
#[test]
fn class12_live_frames_reach_the_pool_under_a_cold_check() {
    let (sink, mut feed) = super::super::pool();
    sink.attach();
    let mut s =
        crate::Scenario::measuring(|| div().size(pct(100.0)).child(text("hi")), 100, 100, 1.0).expect("a scenario");
    s.check_cold(true);
    feed.drain(|_, _| {});
    for _ in 0..5 {
        s.frame("frame").expect("a frame");
    }
    assert!(!feed.is_closed(), "the UI side is still attached");
    assert_eq!(feed.drain(|_, _| {}), 5, "one block per live frame");
}

// ── class 13: bounded tables fold, they never drop ───────────────────────

#[test]
fn class13_the_write_table_folds_past_its_slots_and_conserves_writes() {
    let mut acc = Acc::default();
    for raw in 1..=70_u32 {
        acc.wrote(NameId::from_raw(raw));
    }
    acc.wrote(NameId::from_raw(1));
    let top = acc.top();
    assert_eq!(top.len(), WRITE_SLOTS);
    assert_eq!(top.iter().map(|t| u64::from(t.1)).sum::<u64>(), 71);
    assert_eq!(
        top.last().copied(),
        Some((NameId::OTHER, 7)),
        "the names past 63 slots fold"
    );
    assert_eq!(top.first().copied(), Some((NameId::from_raw(1), 2)));
    assert_eq!(acc.writes, 71);
}

#[test]
fn class13_many_signals_written_in_one_frame_fill_the_record_in_one_order() {
    let names: [&'static str; 12] = ["s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11"];
    let signals: Vec<Signal<i32>> = names.iter().map(|n| Signal::labeled(n, 0)).collect();
    end();
    for (i, s) in signals.iter().enumerate() {
        for _ in 0..=i {
            s.update(|v| *v = v.saturating_add(1));
        }
    }
    let frame = end();
    assert_eq!(frame.writes(), (1..=12).sum::<u64>());
    let top: Vec<(Option<&'static str>, u16)> = frame
        .record
        .top_writes
        .iter()
        .map(|t| (label(Cause::signal(t.name)), t.writes))
        .collect();
    assert_eq!(
        top.first().copied(),
        Some((Some("s11"), 12)),
        "most written first: {top:?}"
    );
    assert_eq!(top.last().copied(), Some((Some("s4"), 5)));
}

// ── class 22: the consumer never blocks the UI ───────────────────────────

#[test]
fn class22_a_full_pool_counts_drops_and_never_blocks() {
    let (sink, mut feed) = super::super::pool();
    sink.attach();
    let a = Signal::labeled("frames", 0_i32);
    let _e = Effect::new(move || {
        a.get();
    });
    for i in 0..70 {
        a.set(i);
        end();
    }
    assert_eq!(feed.dropped(), 6, "64 blocks held, the rest counted");
    let mut blocks = 0_u32;
    feed.drain(|block, _| {
        let mut p = crate::profile::WindowProfile::new();
        assert!(p.add(block), "a block decodes");
        blocks = blocks.saturating_add(1_u32);
    });
    assert_eq!(blocks, 64);
    let mut names = Vec::new();
    feed.names(|d| names.push(d));
    assert!(
        names.iter().any(|d| matches!(
            d,
            crate::profile::NameDelta::Signal {
                name: crate::profile::SignalName::Label("frames"),
                ..
            }
        )),
        "the signal's name was sent: {names:?}"
    );
    a.set(100);
    end();
    assert_eq!(feed.dropped(), 6, "a drained pool takes blocks again");
    assert_eq!(feed.drain(|_, _| {}), 1);
}

#[test]
fn class22_a_waiting_consumer_wakes_when_the_ui_thread_ends() {
    let (sink, feed) = super::super::pool();
    let ui = std::thread::spawn(move || {
        sink.attach();
        let a = Signal::labeled("ui", 0_i32);
        let _e = Effect::new(move || {
            a.get();
        });
        a.set(1);
        end();
    });
    // It returns on a wake, `false` once the UI side is gone.
    while feed.wait() {}
    ui.join().expect("the UI thread");
    assert!(feed.is_closed());
}

/// Codex r1 #4: a reader that panics gives the block it held back.
#[test]
fn class1_a_reader_that_panics_gives_its_block_back() {
    let (sink, mut feed) = super::super::pool();
    sink.attach();
    end();
    assert!(catch_unwind(AssertUnwindSafe(|| feed.drain(|_, _| panic!("reader")))).is_err());
    assert_eq!(feed.pending(), 0, "the block it held is no longer pending");
    for _ in 0..64 {
        end();
    }
    assert_eq!((feed.pending(), feed.dropped()), (64, 0));
}

/// Claude r1: a reader that panics on every block never drains the pool dry.
#[test]
fn class1_a_reader_that_always_panics_never_empties_the_pool() {
    let (sink, mut feed) = super::super::pool();
    sink.attach();
    for _ in 0..64 {
        end();
        assert!(catch_unwind(AssertUnwindSafe(|| feed.drain(|_, _| panic!("reader")))).is_err());
    }
    end();
    assert_eq!(feed.drain(|_, _| {}), 1);
    assert_eq!(feed.dropped(), 0);
}

/// End a frame that wakes the consumer when due: caused, at `grant_ns`.
fn waking_frame(grant_ns: u64) {
    caused(CauseKind::Resize);
    let mut frame = Frame::default();
    end_frame(
        &FrameEnd {
            grant_ns,
            ..Default::default()
        },
        &mut frame,
    );
}

/// Codex r1 #5: a second due wake is counted whether or not the consumer
/// took the first yet (FIELD-OBS-MEASURE's idle count rests on it).
#[test]
fn a_second_due_wake_is_counted_whatever_the_consumer_did() {
    let count = |ack: bool| {
        let (sink, mut feed) = super::super::pool();
        sink.attach();
        for grant_ns in [1, u64::MAX] {
            waking_frame(grant_ns);
            if ack && grant_ns == 1 {
                assert!(feed.wait());
            }
            feed.drain(|_, _| {});
        }
        feed.wakes()
    };
    assert_eq!((count(false), count(true)), (2, 2));
}

/// D311: a consumer-side wake is not a UI wake: `Feed::wakes` stays D300's
/// UI-side count.
#[test]
fn a_consumer_wake_does_not_count_as_a_ui_wake() {
    let (sink, feed) = super::super::pool();
    sink.attach();
    let waker = feed.waker();
    let other = waker.clone();
    other.wake();
    waker.wake();
    assert_eq!(feed.wakes(), 0);
    waking_frame(1);
    assert_eq!(feed.wakes(), 1, "the UI's own wake is still counted");
}

/// D311: `wait` returns for a consumer wake (a stop, an app event), the
/// UI side alive and idle.
#[test]
fn wait_returns_after_a_consumer_wake() {
    let (sink, feed) = super::super::pool();
    sink.attach();
    let waker = feed.waker();
    let (tx, rx) = std::sync::mpsc::channel();
    let consumer = std::thread::spawn(move || {
        tx.send(feed.wait()).ok();
    });
    waker.wake();
    let woken = rx.recv_timeout(std::time::Duration::from_secs(10));
    assert_eq!(woken, Ok(true), "the consumer left wait() on its own wake");
    consumer.join().expect("the consumer");
}

/// D311: a consumer wake racing a UI wake loses neither: each iteration the
/// UI side writes a block and wakes while another thread wakes the
/// consumer, released together by a barrier; the consumer, which only
/// drains when `wait` returns, must reach the UI's block every time (a
/// consumer wake that ate the UI's would leave it parked), and the UI's
/// wakes are counted exactly.
#[test]
fn a_consumer_wake_never_loses_a_racing_ui_wake() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier};
    const ROUNDS: usize = 2_000;
    let (sink, mut feed) = super::super::pool();
    sink.attach();
    let waker = feed.waker();
    let drained = Arc::new(AtomicUsize::new(0));
    let barrier = Arc::new(Barrier::new(2));
    let consumer = {
        let drained = Arc::clone(&drained);
        std::thread::spawn(move || {
            while drained.load(Ordering::Acquire) < ROUNDS && feed.wait() {
                let n = feed.drain(|_, _| {});
                drained.fetch_add(n, Ordering::AcqRel);
            }
            feed.wakes()
        })
    };
    let racer = {
        let barrier = Arc::clone(&barrier);
        std::thread::spawn(move || {
            for _ in 0..ROUNDS {
                barrier.wait();
                waker.wake();
            }
        })
    };
    for round in 0..ROUNDS {
        barrier.wait();
        // Each frame is due: its time is far past the last wake's.
        let at = u64::try_from(round)
            .unwrap_or(0)
            .saturating_add(1)
            .saturating_mul(1_000_000_000_000);
        waking_frame(at);
        let since = std::time::Instant::now();
        while drained.load(Ordering::Acquire) <= round {
            assert!(
                since.elapsed() < std::time::Duration::from_secs(10),
                "round {round}: the UI's wake was lost, its block never drained"
            );
            std::thread::yield_now();
        }
    }
    racer.join().expect("the racer");
    let ui_wakes = consumer.join().expect("the consumer");
    assert_eq!(
        ui_wakes,
        u64::try_from(ROUNDS).unwrap_or(0),
        "only the UI's wakes are counted"
    );
}

/// A feed handed to a new consumer thread (a worker restarted) waits and
/// is woken there.
#[test]
fn a_feed_handed_to_a_new_thread_waits_there() {
    let (sink, feed) = super::super::pool();
    sink.attach();
    waking_frame(1);
    let first = std::thread::spawn(move || {
        let woken = feed.wait();
        (feed, woken)
    });
    let (mut feed, woken) = first.join().expect("the first consumer");
    assert!(woken);
    feed.drain(|_, _| {});
    waking_frame(u64::MAX);
    let second = std::thread::spawn(move || feed.wait());
    assert!(second.join().expect("the second consumer"), "woken, not refused");
}

// ── class 26 / conservation: the record agrees with the report ───────────

#[test]
fn class26_the_record_counts_what_the_report_counts() {
    let value = Signal::labeled("value", 0_i32);
    let show = Signal::labeled("show", false);
    let mut s = scenario(move || {
        div()
            .size(pct(100.0))
            .child(once::component(move || {
                crate::text_bound(move || format!("v{}", value.get()))
            }))
            .child(crate::component::show(
                move || show.get(),
                || once::component(|| div().child(once::component(|| text("inner")).named("Inner"))).named("Outer"),
            ))
    });
    for (i, step) in ["bind", "mount", "both", "unmount"].into_iter().enumerate() {
        let before = crate::component::stats();
        let rows = crate::component::structure_stats();
        s.act(step, || match step {
            "bind" => value.set(1),
            "mount" => show.set(true),
            "both" => {
                value.set(2);
                show.set(false);
                show.set(true);
            }
            _ => show.set(false),
        });
        let report = s.frame(step).expect("a frame");
        let r = &report.record.record;
        let setups = crate::component::stats().setups.saturating_sub(before.setups);
        assert_eq!(
            u64::from(r.count(Count::Setups)),
            u64::try_from(report.setups.len()).unwrap()
        );
        let mounts = crate::component::structure_stats().mounts.saturating_sub(rows.mounts);
        let unmounts = crate::component::stats().unmounts.saturating_sub(before.unmounts);
        assert_eq!(
            u64::from(r.count(Count::BindingsRan)),
            report.bindings,
            "step {i} {step}"
        );
        assert_eq!(
            sum(&of(&report.record, Op::Binding)),
            report.bindings,
            "step {i} {step}"
        );
        assert_eq!(
            u64::from(r.count(Count::Setups)),
            setups.saturating_add(mounts),
            "step {i} {step}"
        );
        assert_eq!(u64::from(r.count(Count::Unmounts)), unmounts, "step {i} {step}");
        assert_eq!(
            u64::from(r.count(Count::Writes)),
            report.record.writes(),
            "step {i} {step}"
        );
        assert_eq!(
            usize::try_from(r.count(Count::Nodes)).ok(),
            Some(report.diff.nodes),
            "step {i} {step}"
        );
        assert_eq!(depth(), 0, "step {i} {step}");
    }
}

// ── class 37: a mark lives exactly as long as its pending flag ───────────

/// The one effect op of `frame`, whose cause names a label.
fn the_effects_cause(frame: &Frame) -> Option<&'static str> {
    let effects = of(frame, Op::Effect);
    assert_eq!(sum(&effects), 1, "one effect op: {effects:?}");
    effects.first().and_then(|e| label(e.key.why))
}

/// Codex r1 #2: `a` 0 → 2 leaves the parity equal; the effect's check finds
/// it clean, and `b`'s later write is what it runs for.
#[test]
fn class37_a_clean_check_forgets_its_mark() {
    let a = Signal::labeled("a", 0_i32);
    let b = Signal::labeled("b", 0_i32);
    let parity = crate::reactive::Computed::new(move || a.get().rem_euclid(2));
    let _e = Effect::new(move || {
        parity.get();
        b.get();
    });
    end();
    a.set(2);
    assert!(of(&end(), Op::Effect).is_empty(), "the parity held: nothing ran");
    b.set(1);
    assert_eq!(the_effects_cause(&end()), Some("b"));
}

/// Claude r1: a threshold that stays shut is the same transition.
#[test]
fn class37_a_threshold_that_stays_shut_forgets_its_mark() {
    let a = Signal::labeled("claude_a", 0_i32);
    let b = Signal::labeled("claude_b", 0_i32);
    let big = crate::reactive::Computed::new(move || a.get() > 5);
    let _e = Effect::new(move || {
        big.get();
        b.get();
    });
    end();
    a.set(1);
    assert!(of(&end(), Op::Effect).is_empty(), "still not big: nothing ran");
    b.set(1);
    assert_eq!(the_effects_cause(&end()), Some("claude_b"));
}

/// An effect a cycle stops (`may_run`) loses its pending flag unrun: its
/// mark goes with it, and the next write it runs for is the next one's.
#[test]
fn class37_an_effect_a_cycle_stops_forgets_its_mark() {
    let a = Signal::labeled("spin", 0_i64);
    let b = Signal::labeled("spun", 0_i64);
    let later = Signal::labeled("later", 0_i64);
    let _ping = Effect::new(move || {
        later.get();
        let v = a.get();
        if v >= 1 {
            b.set(v.saturating_add(1));
        }
    });
    let _pong = Effect::new(move || {
        let v = b.get();
        if v >= 1 {
            a.set(v.saturating_add(1));
        }
    });
    end();
    a.set(1);
    let spun = end();
    assert!(sum(&of(&spun, Op::Effect)) > 2, "the cycle ran until it was stopped");
    later.set(1);
    let frame = end();
    let effects = of(&frame, Op::Effect);
    assert!(!effects.is_empty());
    for e in &effects {
        assert_eq!(label(e.key.why), Some("later"), "{effects:?}");
    }
}

// ── class 16: what a window's turn gathers is that window's ──────────────

fn small_window() -> crate::Scenario {
    let mut s = crate::Scenario::measuring(|| div().into_element(), 100, 100, 1.0).expect("a scenario");
    s.settle().expect("settled");
    s
}

/// Codex r1 #1: B's frame never takes the writes (nor the ops) A's turn made.
#[test]
fn class16_each_window_records_its_own_turns_writes() {
    let mut a = small_window();
    let mut b = small_window();
    let v = Signal::labeled("A only", 0_i32);
    let _e = Effect::new(move || {
        v.get();
    });
    a.frame("A settles").expect("a frame");
    b.frame("B settles").expect("a frame");
    a.act("write in A", || v.set(1));
    let other = b.frame("B first").expect("a frame").record;
    let owner = a.frame("A next").expect("a frame").record;
    assert_eq!((other.writes(), owner.writes()), (0, 1));
    assert_eq!(
        (sum(&of(&other, Op::Effect)), sum(&of(&owner, Op::Effect))),
        (0, 1),
        "the effect A's write ran is A's"
    );
    assert_eq!(other.cause_bits(), 0, "B was caused by nothing");
}

/// Work of no window's turn (a test's top level) goes to the next record
/// drawn on the thread, whichever window draws it, and only once.
#[test]
fn class16_work_of_no_windows_turn_goes_to_the_next_record_once() {
    let mut a = small_window();
    let mut b = small_window();
    let v = Signal::labeled("nobody's", 0_i32);
    a.frame("A settles").expect("a frame");
    b.frame("B settles").expect("a frame");
    v.set(1);
    let first = b.frame("B first").expect("a frame").record;
    let second = a.frame("A next").expect("a frame").record;
    assert_eq!((first.writes(), second.writes()), (1, 0));
}

// ── delivered work names its delivery ────────────────────────────────────

/// Codex r1 #3, mail: what a mailbox's handler writes is caused by the mail.
#[test]
fn delivered_mail_sets_its_frame_cause() {
    let mut s = small_window();
    let v = Signal::labeled("mail value", 0_i32);
    let _e = Effect::new(move || {
        v.get();
    });
    let tx = s.read(|| crate::mailbox(move |(): ()| v.set(2)));
    s.frame("quiet").expect("a frame");
    tx.send(()).expect("sent");
    let mail = s.frame("after mail").expect("a frame");
    assert_eq!(v.get_untracked(), 2);
    assert_eq!(mail.record.cause_bits(), CauseKind::Mail.bit());
    let effects = of(&mail.record, Op::Effect);
    assert_eq!(sum(&effects), 1);
    assert!(
        effects.iter().all(|e| e.key.why.kind() == CauseKind::Mail),
        "{effects:?}"
    );
}

/// Codex r1 #3, timers: what a due timer writes is caused by the timer.
/// Every timer enters its owner's window through `clock::run_timer`.
#[test]
fn a_due_timer_sets_its_frame_cause() {
    let mut s = small_window();
    let v = Signal::labeled("timer value", 0_i32);
    let _e = Effect::new(move || {
        v.get();
    });
    s.act("schedule", || {
        crate::clock::after(std::time::Duration::ZERO, move || v.set(1));
    });
    s.at(std::time::Duration::from_millis(1));
    let frame = s.frame("after timer").expect("a frame");
    assert_eq!(v.get_untracked(), 1);
    assert_eq!(frame.record.cause_bits(), CauseKind::Timer.bit());
}

/// An effect made outside any instance is at the root: it is charged
/// there, never at whatever site runs when it does.
#[test]
fn an_effect_made_at_the_root_is_charged_at_the_root() {
    let a = Signal::labeled("rooted", 0_i32);
    let _e = Effect::new(move || {
        a.get();
    });
    end();
    let elsewhere = intern_site(Site::ROOT, "Elsewhere");
    {
        let _here = enter(elsewhere, Cause::UNKNOWN);
        a.set(1);
    }
    let effects = of(&end(), Op::Effect);
    assert_eq!(sum(&effects), 1);
    assert!(effects.iter().all(|e| e.key.site == Site::ROOT), "{effects:?}");
}

// ── §11.3: work is charged where it was paid, named by what caused it ────

#[test]
fn work_charged_at_the_effects_instance_for_the_handlers_write() {
    let shared = Signal::labeled("shared", 0_i32);
    let ran = counter();
    let r = Rc::clone(&ran);
    let mut s = scenario(move || {
        let r = Rc::clone(&r);
        div()
            .size(pct(100.0))
            .child(
                once::component(move || {
                    let r = Rc::clone(&r);
                    Effect::new(move || {
                        shared.get();
                        bump(&r);
                    });
                    text("watcher")
                })
                .named("Watcher"),
            )
            .child(
                once::component(move || {
                    div()
                        .width(100.0)
                        .height(40.0)
                        .child(text("press"))
                        .on_click(move |_| shared.set(1))
                })
                .named("Button"),
            )
    });
    let (x, y) = s.locate("press").expect("the button");
    s.click(x, y);
    let report = s.frame("clicked").expect("a frame");
    assert_eq!(ran.get(), 2);
    let effects = of(&report.record, Op::Effect);
    let e = effects.first().copied().expect("the effect ran");
    assert!(
        site_labelled(e.key.site, "Watcher"),
        "paid at {}",
        site_path(e.key.site)
    );
    assert_eq!(label(e.key.why), Some("shared"), "caused by the handler's write");
    let h = of(&report.record, Op::Handler).first().copied().expect("a handler op");
    assert!(
        site_labelled(h.key.site, "Button"),
        "the handler at {}",
        site_path(h.key.site)
    );
}

#[test]
fn rows_a_write_mounts_are_charged_at_their_path_for_that_write() {
    let show = Signal::labeled("open", false);
    let mut s = scenario(move || {
        div().size(pct(100.0)).child(
            once::component(move || {
                crate::component::show(move || show.get(), || once::component(|| text("child")).named("Child"))
            })
            .named("Panel"),
        )
    });
    s.act("open", || show.set(true));
    let report = s.frame("opened").expect("a frame");
    let setups = of(&report.record, Op::Setup);
    assert!(!setups.is_empty());
    for e in &setups {
        assert_eq!(
            label(e.key.why),
            Some("open"),
            "{} mounted for the write",
            site_path(e.key.site)
        );
        assert!(
            site_path(e.key.site).contains("Panel"),
            "under its parent: {}",
            site_path(e.key.site)
        );
    }
    assert!(setups.iter().any(|e| site_labelled(e.key.site, "Child")));
}

// ── class 8: a site is a component's identity, not its short name (issue 118) ──

/// Two component types of one short name, `card`, in two modules.
mod alpha {
    pub(super) fn card() -> crate::ComponentElement {
        crate::once::component(|| crate::text("alpha"))
    }
}

mod beta {
    pub(super) fn card() -> crate::ComponentElement {
        crate::once::component(|| crate::text("beta"))
    }
}

/// The mount frame's setups, as `(site, count)` with the site's path.
fn setups_at_mount<E: IntoElement>(view: impl FnOnce() -> E + Clone + 'static) -> Vec<(Site, String, u32)> {
    let mut s = crate::Scenario::measuring(view, 320, 240, 1.0).expect("a scenario");
    if crate::app::cold_check_asked() {
        s.check_cold(true);
    }
    let report = s.frame("mount").expect("mounted");
    of(&report.record, Op::Setup)
        .into_iter()
        .map(|e| (e.key.site, site_path(e.key.site), e.count))
        .collect()
}

/// Class 8 (issue 118): two component types that share a short name are two
/// sites, each named by its own module's path, unlabelled or labelled alike.
#[test]
fn class8_two_component_types_of_one_short_name_are_two_sites() {
    for labelled in [false, true] {
        let setups = setups_at_mount(move || {
            let (a, b) = if labelled {
                (alpha::card().named("Card"), beta::card().named("Card"))
            } else {
                (alpha::card(), beta::card())
            };
            div().size(pct(100.0)).child(a).child(b)
        });
        // A site's display name is only its label or short name (D392): the
        // test tells the two apart by the body type each site holds.
        let of_mod = |m: &str| {
            setups
                .iter()
                .filter(|(site, _, _)| site_name(*site).is_some_and(|n| n.ty().contains(&format!("{m}::card"))))
                .collect::<Vec<_>>()
        };
        let (a, b) = (of_mod("alpha"), of_mod("beta"));
        assert_eq!((a.len(), b.len()), (1, 1), "labelled {labelled}: {setups:?}");
        assert_ne!(a[0].0, b[0].0, "labelled {labelled}: {setups:?}");
        assert_eq!((a[0].2, b[0].2), (1, 1), "labelled {labelled}: {setups:?}");
    }
}

/// Class 8: a label stays part of a site's identity, so two components that
/// one function makes (one closure type path) under two labels are two
/// sites, and one type under one label mounted twice is one site.
#[test]
fn class8_labels_split_one_functions_components_and_rows_share_a_site() {
    let setups = setups_at_mount(|| {
        div()
            .size(pct(100.0))
            .child(once::component(|| text("left")).named("Left"))
            .child(once::component(|| text("right")).named("Right"))
    });
    let left = setups.iter().filter(|(_, p, _)| p.contains("Left")).count();
    let right = setups.iter().filter(|(_, p, _)| p.contains("Right")).count();
    assert_eq!((left, right), (1, 1), "{setups:?}");
    let rows = setups_at_mount(|| div().size(pct(100.0)).child(alpha::card()).child(alpha::card()));
    let cards: Vec<_> = rows.iter().filter(|(_, p, _)| p.contains("card")).collect();
    assert_eq!(cards.len(), 1, "one type, one site: {rows:?}");
    assert_eq!(cards[0].2, 2, "{rows:?}");
}

/// Bodies that r1's text key merged (review r1 findings 1, 5, 6, 7) and
/// sibling closures (issue 1030), each kind mounted once beside its twin.
mod twins {
    use crate::{ComponentElement, Element, text};

    pub(super) struct Panel;

    pub(super) trait A {
        fn card(&self) -> ComponentElement;
    }

    pub(super) trait B {
        fn card(&self) -> ComponentElement;
    }

    impl A for Panel {
        fn card(&self) -> ComponentElement {
            crate::once::component(|| text("a"))
        }
    }

    impl B for Panel {
        fn card(&self) -> ComponentElement {
            crate::once::component(|| text("b"))
        }
    }

    pub(super) struct W<T>(std::marker::PhantomData<T>);

    impl W<u8> {
        pub(super) fn card() -> ComponentElement {
            crate::once::component(|| text("u8"))
        }
    }

    impl W<u16> {
        pub(super) fn card() -> ComponentElement {
            crate::once::component(|| text("u16"))
        }
    }

    pub(super) struct Field<T>(std::marker::PhantomData<T>);

    pub(super) trait Show {
        fn card() -> ComponentElement;
    }

    impl Show for Field<bool> {
        fn card() -> ComponentElement {
            crate::once::component(|| text("bool"))
        }
    }

    impl Show for Field<String> {
        fn card() -> ComponentElement {
            crate::once::component(|| text("string"))
        }
    }

    pub(super) fn glyph<const C: char>() -> ComponentElement {
        crate::once::component(|| text(C.to_string()))
    }

    fn home() -> Element {
        text("home").into_element()
    }

    fn settings() -> Element {
        text("settings").into_element()
    }

    /// A router's table: one fn pointer type, one call site.
    pub(super) const PAGES: [fn() -> Element; 2] = [home, settings];

    pub(super) fn page(f: fn() -> Element) -> ComponentElement {
        crate::once::component(f)
    }

    /// The table boxed: one `Box<fn() -> Element>` type, one call site.
    pub(super) fn boxed_page(f: fn() -> Element) -> ComponentElement {
        crate::once::component(Box::new(f))
    }

    /// Two components of one function, unlabelled (issue 1030).
    pub(super) fn siblings() -> [ComponentElement; 2] {
        [
            crate::once::component(|| text("left")),
            crate::once::component(|| text("right")),
        ]
    }

    /// Two components of one macro expansion: one call site, one type name.
    macro_rules! two {
        () => {
            [
                crate::once::component(|| text("first")),
                crate::once::component(|| text("second")),
            ]
        };
    }

    pub(super) fn expanded() -> [ComponentElement; 2] {
        two!()
    }

    use crate::IntoElement as _;
}

/// The setups of `view`'s mount as `(site, name, count)`: each site once.
fn named_setups<E: IntoElement>(
    view: impl FnOnce() -> E + Clone + 'static,
) -> Vec<(Site, super::super::site::SiteName, u32)> {
    setups_at_mount(view)
        .into_iter()
        .filter_map(|(site, _, n)| Some((site, site_name(site)?, n)))
        .filter(|(_, name, _)| name.is_body())
        .collect()
}

/// `f` in a fresh session: a new thread, so a new field interner (D395).
fn in_session<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> R {
    std::thread::spawn(f)
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// A body made in `scrub_twin.rs`, which the two modules below include
/// under two spellings of its path (D395 §3).
#[track_caller]
fn through(f: fn() -> Element) -> crate::ComponentElement {
    once::component(f)
}

#[track_caller]
fn here() -> &'static std::panic::Location<'static> {
    std::panic::Location::caller()
}

fn scrub_page() -> Element {
    text("scrub").into_element()
}

mod scrub_rel {
    include!("scrub_twin.rs");
}

mod scrub_abs {
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/profile/wire/scrub_twin.rs"));
}

/// A body maker the session tests mount: it wraps the given inner view.
type Make = fn(Rc<dyn Fn() -> Element>) -> crate::ComponentElement;

/// The codes `pair`'s bodies get in fresh sessions that mount them in the
/// orders [A, B], [B, A], [A] and [B] (`broken`: a wrong interner). Each
/// body must have one code in every session, the two bodies two codes.
fn judge_session_codes(pair: [Make; 2], broken: Option<super::super::site::Broken>) -> Result<(), String> {
    let mut codes: [std::collections::BTreeSet<u64>; 2] = Default::default();
    for order in [vec![0, 1], vec![1, 0], vec![0], vec![1]] {
        let seen = in_session(move || {
            let log: Rc<std::cell::RefCell<Vec<(usize, Site)>>> = Rc::default();
            let view_log = Rc::clone(&log);
            let mut s = crate::Scenario::measuring(
                move || {
                    break_sites(broken, None);
                    order.iter().fold(div().size(pct(100.0)), |d, &i| {
                        let log = Rc::clone(&view_log);
                        d.child(pair[i](Rc::new(move || {
                            log.borrow_mut().push((i, site()));
                            text("x").into_element()
                        })))
                    })
                },
                320,
                240,
                1.0,
            )
            .expect("a scenario");
            if crate::app::cold_check_asked() {
                s.check_cold(true);
            }
            s.frame("mount").expect("mounted");
            // The live mount's site per body (a cold rebuild runs again after).
            let mut first = std::collections::BTreeMap::new();
            for &(i, site) in log.borrow().iter() {
                first.entry(i).or_insert(site);
            }
            first
                .into_iter()
                .map(|(i, site)| (i, site_name(site).map_or(0, |n| n.code())))
                .collect::<Vec<_>>()
        });
        for (i, code) in seen {
            codes[i].insert(code);
        }
    }
    let [a, b] = &codes;
    if a.len() != 1 || b.len() != 1 {
        return Err(format!("a body's code depends on the session: {a:x?} {b:x?}"));
    }
    if a == b {
        return Err(format!("two bodies, one code: {a:x?}"));
    }
    Ok(())
}

/// Class 47 (D395 §2; review r2 finding 1): a body's code is the same in
/// every session, whatever was mounted before it: two bodies of one macro
/// expansion (one call site, one type name), sibling closures, and two
/// `TypeId`s at one call site. r2's first-mount order is caught.
#[test]
fn class47_a_bodys_code_is_the_same_in_every_session() {
    let pairs: [(&str, [Make; 2]); 3] = [
        (
            "a macro expansion",
            [|i| gen_twins::expanded(i, false), |i| gen_twins::expanded(i, true)],
        ),
        (
            "sibling closures",
            [|i| gen_twins::sibling(i, false), |i| gen_twins::sibling(i, true)],
        ),
        ("two types at one call site", [gamma::item::<u8>, gamma::item::<u16>]),
    ];
    for (what, pair) in pairs {
        judge_session_codes(pair, None).unwrap_or_else(|e| panic!("{what}: {e}"));
    }
    use super::super::site::Broken;
    assert!(
        judge_session_codes(pairs[0].1, Some(Broken::FirstMountOrder)).is_err(),
        "r2's first-mount order is caught"
    );
    assert!(
        judge_session_codes(pairs[2].1, Some(Broken::NoTypeId)).is_err(),
        "a code without the TypeId is caught"
    );
}

/// D395 §5 (review r2 findings 3, 4): a body chosen at run time, from a
/// fn-pointer table or a `Box<fn() -> Element>` table at one call site, is
/// one site with one code in either mount order; `.named()` makes each its
/// own site, with a code that does not depend on the order.
#[test]
fn class8_a_body_chosen_at_run_time_is_one_site_unless_named() {
    type Table = fn(fn() -> Element) -> crate::ComponentElement;
    let tables: [(&str, Table); 2] = [
        ("a fn-pointer table", twins::page),
        ("a boxed table", twins::boxed_page),
    ];
    for (what, make) in tables {
        for named in [false, true] {
            let mut seen: std::collections::BTreeMap<&str, std::collections::BTreeSet<u64>> =
                std::collections::BTreeMap::new();
            for order in [[0usize, 1], [1, 0]] {
                let setups = in_session(move || {
                    named_setups(move || {
                        order.iter().fold(div().size(pct(100.0)), |d, &i| {
                            let c = make(twins::PAGES[i]);
                            d.child(if named { c.named(["home", "settings"][i]) } else { c })
                        })
                    })
                    .into_iter()
                    .map(|(_, n, count)| (n.name(), n.code(), count))
                    .collect::<Vec<_>>()
                });
                let sites = if named { 2 } else { 1 };
                assert_eq!(setups.len(), sites, "{what}, named {named}: {setups:?}");
                assert_eq!(
                    setups.iter().map(|s| s.2).sum::<u32>(),
                    2,
                    "{what}, named {named}: {setups:?}"
                );
                for (name, code, _) in setups {
                    seen.entry(name).or_default().insert(code);
                }
            }
            assert!(seen.values().all(|c| c.len() == 1), "{what}, named {named}: {seen:x?}");
            let codes: std::collections::BTreeSet<_> = seen.values().flatten().collect();
            assert_eq!(codes.len(), seen.len(), "{what}, named {named}: {seen:x?}");
        }
    }
}

/// D395 §3 (review r2 finding 2): two raw call sites whose files scrub to
/// one path (a relative and an absolute spelling of one file), with one
/// type and label, are one site with one code; a raw-key interner with no
/// alias on the code is caught. D395 §4: an unlabelled fn-pointer body in
/// another file is another kind under the same shown name.
#[test]
fn class8_two_spellings_of_one_file_are_one_site() {
    use super::super::site::Broken;
    let (rel, abs) = (scrub_rel::at().file(), scrub_abs::at().file());
    assert_ne!(rel, abs, "two raw spellings");
    assert_eq!(crate::field::signature_path(rel), crate::field::signature_path(abs));
    for (broken, sites) in [(None, 1), (Some(Broken::NoAlias), 2)] {
        let setups = in_session(move || {
            named_setups(move || {
                break_sites(broken, None);
                div().size(pct(100.0)).child(scrub_rel::card()).child(scrub_abs::card())
            })
        });
        assert_eq!(setups.len(), sites, "{broken:?}: {setups:?}");
        assert_eq!(setups.iter().map(|s| s.2).sum::<u32>(), 2, "{setups:?}");
    }
    let setups = in_session(|| {
        named_setups(|| {
            div()
                .size(pct(100.0))
                .child(scrub_rel::card())
                .child(twins::page(twins::PAGES[0]))
        })
    });
    let [(_, a, _), (_, b, _)] = setups.as_slice() else {
        panic!("two sites: {setups:?}")
    };
    assert_eq!((a.name(), a.ty()), (b.name(), b.ty()), "one shown name, one type");
    assert_ne!(a.at(), b.at());
    assert_ne!(a.kind(), b.kind(), "two files, two kinds");
}

/// Class 8 (issue 118, D395): each twin is its own site, set up once, and
/// no two of them carry one name or one code: two traits' method of one
/// name, an impl per type argument, two sibling closures, a const char
/// `'>'`, two components of one macro expansion, labels holding `>`, `@` or
/// NUL, a long label. (A body chosen at run time is one site:
/// `class8_a_body_chosen_at_run_time_is_one_site_unless_named`.)
#[test]
fn class8_bodies_that_share_a_name_are_apart() {
    use twins::Show as _;
    let long: &'static str = "L".repeat(400).leak();
    type View = fn() -> Element;
    let cases: Vec<(&str, usize, View)> = vec![
        ("two traits", 2, || {
            div()
                .child(twins::A::card(&twins::Panel))
                .child(twins::B::card(&twins::Panel))
                .into_element()
        }),
        ("an impl per type argument", 4, || {
            div()
                .child(twins::W::<u8>::card())
                .child(twins::W::<u16>::card())
                .child(twins::Field::<bool>::card())
                .child(twins::Field::<String>::card())
                .into_element()
        }),
        ("sibling closures", 2, || {
            let [a, b] = twins::siblings();
            div().child(a).child(b).into_element()
        }),
        ("a const char", 2, || {
            div()
                .child(twins::glyph::<'>'>())
                .child(twins::glyph::<'x'>())
                .into_element()
        }),
        ("a macro expansion", 2, || {
            let [a, b] = twins::expanded();
            div().child(a).child(b).into_element()
        }),
    ];
    for (what, expected, view) in cases {
        let setups = named_setups(move || div().size(pct(100.0)).child(view()));
        assert_eq!(setups.len(), expected, "{what}: {setups:?}");
        assert!(setups.iter().all(|(_, _, n)| *n == 1), "{what}: {setups:?}");
        for (i, (_, a, _)) in setups.iter().enumerate() {
            for (_, b, _) in setups.iter().skip(i.saturating_add(1)) {
                assert_ne!(a, b, "{what}: two sites, one name");
                assert_ne!(a.code(), b.code(), "{what}: two sites, one code");
            }
        }
    }
    // Odd and long labels on one body are sites of their own, shown verbatim.
    let labels: [&'static str; 5] = ["a", "a>b", "a@b", "a\0b", long];
    let setups = named_setups(move || {
        labels
            .iter()
            .fold(div().size(pct(100.0)), |d, &l| d.child(alpha::card().named(l)))
    });
    let mut shown: Vec<_> = setups.iter().map(|(_, n, _)| n.name()).collect();
    shown.sort_unstable();
    let mut want = labels.to_vec();
    want.sort_unstable();
    assert_eq!(shown, want);
}

/// D395: two components of one macro expansion share a call site and a
/// type name and are still two sites, told apart by their `TypeId`s.
#[test]
fn class8_one_macro_expansions_bodies_are_two_sites_of_one_call_site() {
    let setups = named_setups(|| {
        let [a, b] = twins::expanded();
        div().size(pct(100.0)).child(a).child(b).into_element()
    });
    let ats: std::collections::BTreeSet<_> = setups.iter().map(|(_, n, _)| n.at()).collect();
    let tys: std::collections::BTreeSet<_> = setups.iter().map(|(_, n, _)| n.ty()).collect();
    assert_eq!((setups.len(), ats.len(), tys.len()), (2, 1, 1), "{setups:?}");
    assert_ne!(setups[0].1.code(), setups[1].1.code(), "{setups:?}");
}

/// D392: one body under one parent is one site, mounted twice or remounted;
/// a generic component splits per instantiation and its label still counts.
#[test]
fn class8_one_body_under_one_parent_is_one_site() {
    let setups = named_setups(|| {
        div()
            .size(pct(100.0))
            .child(gamma::item::<u8>(Rc::new(|| text("8").into_element())))
            .child(gamma::item::<u16>(Rc::new(|| text("16").into_element())))
            .child(gamma::item::<u16>(Rc::new(|| text("16").into_element())))
            .child(gamma::item::<u16>(Rc::new(|| text("16").into_element())).named("Card"))
    });
    let mut counts: Vec<_> = setups
        .iter()
        .map(|(_, n, c)| (n.ty().contains("u16"), n.name(), *c))
        .collect();
    counts.sort_unstable();
    assert_eq!(
        counts,
        [(false, "item", 1), (true, "Card", 1), (true, "item", 2)],
        "{setups:?}"
    );
}

// ── the seeded generator (structure and identity: field sites, issue 118) ──

/// Component types of one short name in three modules, one generic.
mod gen_alpha {
    pub(super) fn card(inner: std::rc::Rc<dyn Fn() -> crate::Element>) -> crate::ComponentElement {
        crate::once::component(move || inner())
    }
}

mod gen_beta {
    pub(super) fn card(inner: std::rc::Rc<dyn Fn() -> crate::Element>) -> crate::ComponentElement {
        crate::once::component(move || inner())
    }
}

mod gamma {
    pub(super) fn item<T: 'static>(inner: std::rc::Rc<dyn Fn() -> crate::Element>) -> crate::ComponentElement {
        crate::once::component(move || {
            let _of = std::marker::PhantomData::<T>;
            inner()
        })
    }
}

/// The generator's other body kinds, in twins (D392): two traits' method of
/// one name, an impl per type argument, a const char, sibling closures, two
/// bodies of one macro expansion, and a fn-pointer table (leaves: a fn
/// pointer captures nothing).
mod gen_twins {
    use std::rc::Rc;

    use crate::{ComponentElement, Element, IntoElement as _, text};

    type Inner = Rc<dyn Fn() -> Element>;

    pub(super) struct Panel;

    pub(super) trait A {
        fn card(&self, inner: Inner) -> ComponentElement;
    }

    pub(super) trait B {
        fn card(&self, inner: Inner) -> ComponentElement;
    }

    impl A for Panel {
        fn card(&self, inner: Inner) -> ComponentElement {
            crate::once::component(move || inner())
        }
    }

    impl B for Panel {
        fn card(&self, inner: Inner) -> ComponentElement {
            crate::once::component(move || inner())
        }
    }

    pub(super) struct W<T>(std::marker::PhantomData<T>);

    impl W<u8> {
        pub(super) fn card(inner: Inner) -> ComponentElement {
            crate::once::component(move || inner())
        }
    }

    impl W<u16> {
        pub(super) fn card(inner: Inner) -> ComponentElement {
            crate::once::component(move || inner())
        }
    }

    pub(super) fn glyph<const C: char>(inner: Inner) -> ComponentElement {
        crate::once::component(move || {
            let _c = C;
            inner()
        })
    }

    pub(super) fn sibling(inner: Inner, second: bool) -> ComponentElement {
        if second {
            crate::once::component(move || inner())
        } else {
            crate::once::component(move || inner())
        }
    }

    macro_rules! two {
        ($a:expr, $b:expr) => {
            [crate::once::component($a), crate::once::component($b)]
        };
    }

    pub(super) fn expanded(inner: Inner, second: bool) -> ComponentElement {
        let other = Rc::clone(&inner);
        let [a, b] = two!(move || inner(), move || other());
        if second { b } else { a }
    }

    fn home() -> Element {
        text("home").into_element()
    }

    fn settings() -> Element {
        text("settings").into_element()
    }

    const PAGES: [fn() -> Element; 2] = [home, settings];

    /// A router's table, mounted at one call site.
    pub(super) fn page(second: bool) -> ComponentElement {
        crate::once::component(PAGES[usize::from(second)])
    }

    /// The table boxed, mounted at one call site.
    pub(super) fn boxed(second: bool) -> ComponentElement {
        crate::once::component(Box::new(PAGES[usize::from(second)]))
    }
}

/// The generator's body kinds, in pairs `2k`, `2k + 1` that a wrong key
/// merges or splits.
const GEN_KINDS: usize = 20;
/// Kinds at and past this are fn-pointer leaves: they log nothing.
const GEN_LEAVES: usize = 14;

/// A kind's declared identity (D395 §5): a body chosen at run time (a
/// table's page, plain or boxed) is one body per call site, and the scrub
/// twins are one file; every other kind is its own.
fn ident(kind: usize) -> usize {
    match kind {
        15 | 17 | 19 => kind.saturating_sub(1),
        _ => kind,
    }
}

/// A component as declared: its kind (one of [`GEN_KINDS`], see
/// [`build_made`]), its label, its children; `id` names its instance.
#[derive(Clone, Debug)]
struct Made {
    id: usize,
    kind: usize,
    label: Option<&'static str>,
    children: Vec<Made>,
}

const GEN_LABELS: [Option<&str>; 6] = [None, None, Some("Card"), Some("a>b"), Some("a@b"), Some("a\0b")];

fn made(rng: &mut Rng, depth: usize, next: &mut usize) -> Made {
    let id = *next;
    *next = next.saturating_add(1);
    let kind = rng.below(GEN_KINDS);
    let label = GEN_LABELS[rng.below(GEN_LABELS.len())];
    let fanout = if depth < 2 && kind < GEN_LEAVES {
        rng.below(4)
    } else {
        0
    };
    let mut children: Vec<Made> = (0..fanout).map(|_| made(rng, depth.saturating_add(1), next)).collect();
    twin_up(rng, &mut children);
    Made {
        id,
        kind,
        label,
        children,
    }
}

/// Make some siblings twins (kinds `2k` and `2k + 1`, one label): the
/// pairs that one text, one call site or one order would merge.
fn twin_up(rng: &mut Rng, siblings: &mut [Made]) {
    for i in 1..siblings.len() {
        if rng.below(2) == 0 {
            let before = &siblings[i.saturating_sub(1)];
            let (kind, label) = (before.kind ^ 1, before.label);
            let twin = &mut siblings[i];
            twin.kind = kind;
            twin.label = label;
            if kind >= GEN_LEAVES {
                twin.children.clear();
            }
        }
    }
}

/// What the instances' setups saw: `(phase, instance, site)`, the phase
/// being the first mount (0) or the remount past the cap (1).
#[derive(Default)]
struct GenLog {
    seen: std::cell::RefCell<Vec<(u8, usize, Site)>>,
    phase: Cell<u8>,
}

type SiteLog = Rc<GenLog>;

/// `m` as elements: each instance's setup logs the site it runs at, as the
/// engine stamped it (the live output the referee judges).
fn build_made(m: &Made, log: &SiteLog) -> Element {
    let (id, kids, log2) = (m.id, m.children.clone(), Rc::clone(log));
    let inner: Rc<dyn Fn() -> Element> = Rc::new(move || {
        log2.seen.borrow_mut().push((log2.phase.get(), id, site()));
        kids.iter()
            .fold(div(), |d, k| d.child(build_made(k, &log2)))
            .into_element()
    });
    let c = match m.kind {
        0 => gen_alpha::card(inner),
        1 => gen_beta::card(inner),
        2 => gamma::item::<u8>(inner),
        3 => gamma::item::<u16>(inner),
        4 => gen_twins::A::card(&gen_twins::Panel, inner),
        5 => gen_twins::B::card(&gen_twins::Panel, inner),
        6 => gen_twins::W::<u8>::card(inner),
        7 => gen_twins::W::<u16>::card(inner),
        8 => gen_twins::glyph::<'>'>(inner),
        9 => gen_twins::glyph::<'x'>(inner),
        10 | 11 => gen_twins::sibling(inner, m.kind == 11),
        12 | 13 => gen_twins::expanded(inner, m.kind == 13),
        14 | 15 => gen_twins::page(m.kind == 15),
        16 | 17 => gen_twins::boxed(m.kind == 17),
        18 => scrub_rel::card(),
        _ => scrub_abs::card(),
    };
    match m.label {
        Some(l) => c.named(l),
        None => c,
    }
    .into_element()
}

/// One declared segment: the body's declared identity ([`ident`]) and its
/// label. The referee reads identity from the declaration alone, never
/// from the engine's names or codes.
type Declared = (usize, Option<&'static str>);

fn declared(m: &Made) -> Declared {
    (ident(m.kind), m.label)
}

/// Every instance under `m`, with its declared identity path.
fn identities<'m>(m: &'m Made, above: &[Declared], out: &mut Vec<(&'m Made, Vec<Declared>)>) {
    let mut path = above.to_vec();
    path.push(declared(m));
    for k in &m.children {
        identities(k, &path, out);
    }
    out.push((m, path));
}

/// The log's id of the run's frame: the one component the roots mount
/// under (one label in every session: a session is a fresh thread).
const GEN_FRAME: usize = usize::MAX;

/// `m` with its children, and theirs, in an order `rng` shuffles: a mount
/// order the declaration does not fix.
fn reordered(m: &Made, rng: &mut Rng) -> Made {
    let mut children: Vec<Made> = m.children.iter().map(|k| reordered(k, rng)).collect();
    for i in (1..children.len()).rev() {
        children.swap(i, rng.below(i.saturating_add(1)));
    }
    Made { children, ..m.clone() }
}

/// Mount seed `seed`'s tree in two or three fresh sessions, each in a
/// shuffled order, with the interner `broken` (none: as built). Within a
/// session ([`judge_session`]) the sites are what the code declares; across
/// sessions each instance has one code path (class 47).
fn judge_sites(seed: u64, broken: Option<super::super::site::Broken>) -> Result<(), String> {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut next = 0;
    let mut roots: Vec<Made> = (0..rng.below(3).saturating_add(2))
        .map(|_| made(&mut rng, 0, &mut next))
        .collect();
    twin_up(&mut rng, &mut roots);
    let mut paths: std::collections::BTreeMap<usize, Vec<u64>> = std::collections::BTreeMap::new();
    for session in 0..rng.below(2).saturating_add(2) {
        let mut order: Vec<Made> = roots.iter().map(|m| reordered(m, &mut rng)).collect();
        for i in (1..order.len()).rev() {
            order.swap(i, rng.below(i.saturating_add(1)));
        }
        for (id, path) in in_session(move || judge_session(seed, &order, broken))? {
            let first = paths.entry(id).or_insert_with(|| path.clone());
            if *first != path {
                return Err(format!(
                    "seed {seed}: instance {id} has code path {first:x?}, then {path:x?} in session {session}"
                ));
            }
        }
    }
    Ok(())
}

/// One session of [`judge_sites`]: mount `roots`, then remount them past a
/// cap lowered to the sites named. The referee, from the declaration:
/// - logged instances share a site exactly when their declared paths match;
/// - a site has as many child sites as the distinct identities declared
///   under it (no merge, no split, the fn-pointer leaves too);
/// - a parent's child sites and their codes correspond one to one;
/// - the remount past the cap finds every site it had.
///
/// Returns each logged instance's code path.
fn judge_session(
    seed: u64,
    roots: &[Made],
    broken: Option<super::super::site::Broken>,
) -> Result<Vec<(usize, Vec<u64>)>, String> {
    let roots = roots.to_vec();
    let log: SiteLog = Rc::default();
    let visible = Signal::new(true);
    let (view_roots, view_log) = (roots.clone(), Rc::clone(&log));
    let mut s = crate::Scenario::measuring(
        move || {
            break_sites(broken, None);
            div().size(pct(100.0)).child(crate::component::show(
                move || visible.get(),
                move || {
                    let (roots, log) = (view_roots.clone(), Rc::clone(&view_log));
                    once::component(move || {
                        log.seen.borrow_mut().push((log.phase.get(), GEN_FRAME, site()));
                        roots
                            .iter()
                            .fold(div(), |d, m| d.child(build_made(m, &log)))
                            .into_element()
                    })
                    .named("frame")
                },
            ))
        },
        320,
        240,
        1.0,
    )
    .map_err(|e| format!("{e:?}"))?;
    if crate::app::cold_check_asked() {
        s.check_cold(true);
    }
    let verdict = judge_run(seed, &roots, &log, &mut s, visible, broken);
    s.act("restore", || break_sites(None, None));
    break_sites(None, None);
    verdict
}

fn judge_run(
    seed: u64,
    roots: &[Made],
    log: &SiteLog,
    s: &mut crate::Scenario,
    visible: Signal<bool>,
    broken: Option<super::super::site::Broken>,
) -> Result<Vec<(usize, Vec<u64>)>, String> {
    s.frame("mount").map_err(|e| format!("{e:?}"))?;
    // The live mount's setups, first per instance and phase (a cold
    // rebuild runs bodies again, after the live frame).
    let seen = |phase: u8| {
        let mut at = std::collections::BTreeMap::new();
        for &(_, id, site) in log.seen.borrow().iter().filter(|e| e.0 == phase) {
            at.entry(id).or_insert(site);
        }
        at
    };
    let live = seen(0);
    let mut instances = Vec::new();
    for m in roots {
        identities(m, &[], &mut instances);
    }
    let logged: Vec<_> = instances.iter().filter(|(m, _)| m.kind < GEN_LEAVES).collect();
    let site_of = |id: usize| {
        live.get(&id)
            .copied()
            .ok_or(format!("seed {seed}: instance {id} never set up"))
    };
    for (a, path_a) in &logged {
        for (b, path_b) in &logged {
            let (sa, sb) = (site_of(a.id)?, site_of(b.id)?);
            if (sa == sb) != (path_a == path_b) {
                return Err(format!(
                    "seed {seed}: instances {} {path_a:?} at {} and {} {path_b:?} at {}",
                    a.id,
                    site_path(sa),
                    b.id,
                    site_path(sb)
                ));
            }
        }
    }
    // Each parent site: the distinct identities declared under every
    // instance at it (the frame's are the roots).
    let mut under: std::collections::BTreeMap<Site, std::collections::BTreeSet<Declared>> =
        std::collections::BTreeMap::new();
    under
        .entry(site_of(GEN_FRAME)?)
        .or_default()
        .extend(roots.iter().map(declared));
    for (m, _) in &logged {
        under
            .entry(site_of(m.id)?)
            .or_default()
            .extend(m.children.iter().map(declared));
    }
    for (parent, want) in &under {
        let children = site_children(*parent);
        if children.len() != want.len() {
            return Err(format!(
                "seed {seed}: {} has {} child sites for {} declared identities {want:?}",
                site_path(*parent),
                children.len(),
                want.len()
            ));
        }
        for (i, (_, a)) in children.iter().enumerate() {
            if children
                .iter()
                .skip(i.saturating_add(1))
                .any(|(_, b)| a.code() == b.code())
            {
                return Err(format!(
                    "seed {seed}: two child sites of {} carry one code {a:?}",
                    site_path(*parent)
                ));
            }
        }
    }
    let paths = logged
        .iter()
        .map(|(m, _)| Ok((m.id, site_codes(site_of(m.id)?))))
        .collect::<Result<Vec<_>, String>>()?;
    // Remount past a cap lowered to what is named: every site is known.
    s.act("hide", || visible.set(false));
    s.frame("hidden").map_err(|e| format!("{e:?}"))?;
    log.phase.set(1);
    let named = sites_named();
    s.act("show", move || {
        break_sites(broken, Some(named));
        visible.set(true);
    });
    s.frame("shown").map_err(|e| format!("{e:?}"))?;
    let again = seen(1);
    for (id, site) in &live {
        if again.get(id) != Some(site) {
            return Err(format!(
                "seed {seed}: instance {id} at {} remounted at {:?} past the cap",
                site_path(*site),
                again.get(id).map(|s| site_path(*s))
            ));
        }
    }
    Ok(paths)
}

/// A text key of a body's label, else its short name (the tree before
/// issue 118).
fn short_text_key(ty: &'static str, label: Option<&'static str>) -> &'static str {
    label.unwrap_or_else(|| super::super::site::short_type_name(ty))
}

/// r1's text key, `label@canonical(type)` (review r1 findings 1, 5, 6, 7).
fn r1_text_key(ty: &'static str, label: Option<&'static str>) -> &'static str {
    let mut text = String::new();
    if let Some(label) = label {
        text.push_str(label);
        text.push('@');
    }
    r1_canonical(ty, &mut |piece| text.push_str(piece));
    text.leak()
}

/// r1's canonical type path, kept as the broken variant it was.
fn r1_canonical(ty: &str, emit: &mut dyn FnMut(&str)) {
    fn closing(s: &str) -> Option<usize> {
        let (mut depth, mut previous) = (0usize, ' ');
        for (i, c) in s.char_indices() {
            match c {
                '<' => depth = depth.saturating_add(1),
                '>' if previous != '-' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            }
            previous = c;
        }
        None
    }
    fn self_type(inner: &str) -> &str {
        let (mut depth, mut previous) = (0usize, ' ');
        for (i, c) in inner.char_indices() {
            match c {
                '<' => depth = depth.saturating_add(1),
                '>' if previous != '-' => depth = depth.saturating_sub(1),
                ' ' if depth == 0 && inner.get(i..).is_some_and(|r| r.starts_with(" as ")) => {
                    return inner.get(..i).unwrap_or(inner);
                }
                _ => {}
            }
            previous = c;
        }
        inner
    }
    let mut rest = ty;
    let mut started = false;
    while let Some(open) = rest.find('<') {
        let (before, after) = rest.split_at(open);
        let Some(close) = closing(after) else { break };
        let inner = after.get(1..close).unwrap_or_default();
        if !started && before.is_empty() {
            r1_canonical(self_type(inner), emit);
        } else {
            emit(before.strip_suffix("::").unwrap_or(before));
        }
        started = true;
        rest = after.get(close.saturating_add(1)..).unwrap_or_default();
    }
    emit(rest);
}

/// The structure-and-identity generator for field sites (issue 118, D395):
/// seeded trees of every body kind (closures in modules, generics, trait
/// impls, impls per type argument, a const char, sibling closures, a macro
/// expansion, a fn-pointer table plain and boxed, one file under two path
/// spellings) under odd labels, mounted in two or three fresh sessions in
/// shuffled orders; the referee judges every site against the declared
/// identities, then a remount past the cap, and each instance's code path
/// across the sessions.
#[test]
fn class8_seeded_sites_are_what_the_code_declares() {
    for seed in 1..=48 {
        judge_sites(seed, None).unwrap_or_else(|e| panic!("{e}"));
    }
}

/// The referee catches each wrong interner (D395): r2's first-mount order
/// in the code (class 47), sites by raw key with no alias on the code
/// (scrub drift), a code without the `TypeId`, text keys (r1's short-name
/// rule: the label, else the short name), r1's canonical text, and the cap
/// checked before the known key.
#[test]
fn class8_the_site_referee_catches_each_broken_interner() {
    use super::super::site::Broken;
    for (what, broken) in [
        ("a first-mount order", Broken::FirstMountOrder),
        ("no alias", Broken::NoAlias),
        ("no TypeId", Broken::NoTypeId),
        ("text keys", Broken::Text(short_text_key)),
        ("r1's canonical text", Broken::Text(r1_text_key)),
        ("the cap first", Broken::CapFirst),
    ] {
        let caught = (1..=48)
            .filter(|&seed| judge_sites(seed, Some(broken)).is_err())
            .count();
        println!("SITE-REFEREE {what} caught on {caught} of 48 seeds");
        assert!(caught > 0, "{what}: the broken variant passed every seed");
    }
}

// ── the seeded generator (reactive area) ─────────────────────────────────

/// A small seeded generator: xorshift, no clock.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x.wrapping_shl(13);
        x ^= x.wrapping_shr(7);
        x ^= x.wrapping_shl(17);
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        let n = u64::try_from(n.max(1)).unwrap_or(1);
        usize::try_from(self.next().checked_rem(n).unwrap_or(0)).unwrap_or(0)
    }
}

const SIGNAL_LABELS: [&str; 8] = ["g0", "g1", "g2", "g3", "g4", "g5", "g6", "g7"];

/// A random graph in two layers: layer-0 signals, computeds over some of
/// them, relay effects that read layer 0 and write one layer-1 signal, and
/// sink effects that read one layer only (so each runs at most once a
/// step). Values only grow; a computed either sums its parts (it changes
/// whenever an input does) or halves the sum, so a write can leave it
/// equal: the readers it marked find it clean and do not run (class 37).
struct Graph {
    signals: Vec<Signal<i64>>,
    /// Every node as declared: the signals first, then the computeds.
    decls: Vec<Decl>,
    effects: Vec<Watcher>,
    _keep: Vec<crate::reactive::Computed<i64>>,
}

/// A node as declared: what the referee evaluates, never the live path.
#[derive(Clone, Debug)]
enum Decl {
    Signal(usize),
    /// The sum of its parts, halved when `half`.
    Sum {
        parts: Vec<usize>,
        half: bool,
    },
}

/// An effect of the graph as declared: the node it reads, its layer, the
/// signal it writes, and its own count of runs.
struct Watcher {
    node: usize,
    layer: usize,
    writes: Option<usize>,
    runs: Rc<Cell<u32>>,
}

/// Node `n`'s value over signal values `vals`, from its declaration.
fn eval(decls: &[Decl], n: usize, vals: &[i64]) -> i64 {
    match &decls[n] {
        Decl::Signal(i) => vals[*i],
        Decl::Sum { parts, half } => {
            let sum = parts
                .iter()
                .map(|p| eval(decls, *p, vals))
                .fold(0_i64, i64::saturating_add);
            if *half { sum.div_euclid(2) } else { sum }
        }
    }
}

/// The signals node `n` reads, through its parts.
fn reached(decls: &[Decl], n: usize) -> Vec<usize> {
    let mut out = match &decls[n] {
        Decl::Signal(i) => vec![*i],
        Decl::Sum { parts, .. } => parts.iter().flat_map(|p| reached(decls, *p)).collect(),
    };
    out.sort_unstable();
    out.dedup();
    out
}

fn graph(rng: &mut Rng) -> Graph {
    let layer0 = 4;
    let signals: Vec<Signal<i64>> = SIGNAL_LABELS.iter().map(|l| Signal::labeled(l, 1)).collect();
    let mut decls: Vec<Decl> = (0..signals.len()).map(Decl::Signal).collect();
    let mut keep = Vec::new();
    let mut reads: Vec<Rc<dyn Fn() -> i64>> = signals
        .iter()
        .map(|s| {
            let s = *s;
            let read: Rc<dyn Fn() -> i64> = Rc::new(move || s.get());
            read
        })
        .collect();
    // Computeds within one layer; one in two halves its sum.
    for _ in 0..6 {
        let layer = rng.below(2);
        let pool: Vec<usize> = (0..decls.len())
            .filter(|&n| layer_of(&reached(&decls, n), layer0) == Some(layer))
            .collect();
        let picks: Vec<usize> = (0..2)
            .map(|_| pool[rng.below(pool.len())])
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let half = rng.below(2) == 0;
        let parts: Vec<Rc<dyn Fn() -> i64>> = picks.iter().map(|p| Rc::clone(&reads[*p])).collect();
        let c = crate::reactive::Computed::new(move || {
            let sum = parts.iter().map(|f| f()).fold(0_i64, i64::saturating_add);
            if half { sum.div_euclid(2) } else { sum }
        });
        keep.push(c);
        let read: Rc<dyn Fn() -> i64> = Rc::new(move || c.get());
        decls.push(Decl::Sum { parts: picks, half });
        reads.push(read);
    }
    let mut effects = Vec::new();
    for _ in 0..6 {
        let relay = rng.below(3) == 0;
        let layer = if relay { 0 } else { rng.below(2) };
        let pool: Vec<usize> = (0..decls.len())
            .filter(|&n| layer_of(&reached(&decls, n), layer0) == Some(layer))
            .collect();
        let pick = pool[rng.below(pool.len())];
        let target = relay.then(|| layer0.saturating_add(rng.below(signals.len().saturating_sub(layer0))));
        let read = Rc::clone(&reads[pick]);
        let runs = counter();
        let r = Rc::clone(&runs);
        let out = target.map(|t| signals[t]);
        Effect::new(move || {
            read();
            bump(&r);
            if let Some(out) = out {
                out.set(out.get_untracked().saturating_add(1));
            }
        });
        effects.push(Watcher {
            node: pick,
            layer,
            writes: target,
            runs,
        });
    }
    Graph {
        signals,
        decls,
        effects,
        _keep: keep,
    }
}

/// The layer every signal `reached` is in, if one.
fn layer_of(reached: &[usize], layer0: usize) -> Option<usize> {
    let first = usize::from(*reached.first()? >= layer0);
    reached
        .iter()
        .all(|&s| usize::from(s >= layer0) == first)
        .then_some(first)
}

/// What the referee expects of one step.
struct Expected {
    /// Which effects run.
    ran: Vec<bool>,
    /// The writes made: the step's own and the relays'.
    writes: u64,
    /// The signal values after the step.
    after: Vec<i64>,
    /// Effects a written signal reaches that do not run: a computed between
    /// gave an equal value, so their mark resolved clean.
    skipped: u32,
}

/// The referee: from the declared graph and a model of the signal values
/// alone, what writing `by` more into signal `w` does. Layer-0 effects run
/// when the node they read changed; the relays among them each add one to
/// their layer-1 signal; layer-1 effects then run when theirs changed.
fn expected(g: &Graph, before: &[i64], w: usize, by: i64) -> Expected {
    let mut after = before.to_vec();
    after[w] = after[w].saturating_add(by);
    let mut written = vec![false; before.len()];
    written[w] = true;
    let mut ran = vec![false; g.effects.len()];
    let mut writes = 1_u64;
    let changed = |n: usize, now: &[i64]| eval(&g.decls, n, now) != eval(&g.decls, n, before);
    for (i, e) in g.effects.iter().enumerate() {
        if e.layer == 0 && changed(e.node, &after) {
            ran[i] = true;
        }
    }
    for (i, e) in g.effects.iter().enumerate() {
        if let (true, Some(o)) = (ran[i], e.writes) {
            after[o] = after[o].saturating_add(1);
            written[o] = true;
            writes = writes.saturating_add(1_u64);
        }
    }
    for (i, e) in g.effects.iter().enumerate() {
        if e.layer == 1 && changed(e.node, &after) {
            ran[i] = true;
        }
    }
    let skipped = g
        .effects
        .iter()
        .zip(&ran)
        .filter(|(e, ran)| !**ran && reached(&g.decls, e.node).iter().any(|&s| written[s]))
        .count();
    Expected {
        ran,
        writes,
        after,
        skipped: u32::try_from(skipped).unwrap_or(u32::MAX),
    }
}

/// Seeds the generator runs: `FIELD_WIRE_SEEDS` raises it.
fn seeds() -> u64 {
    std::env::var("FIELD_WIRE_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(48)
}

#[test]
fn generated_reactive_steps_charge_each_effect_once_for_the_root_write() {
    let mut skipped = 0_u32;
    for seed in 1..=seeds() {
        let scope = Scope::new();
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let g = scope.run(|| graph(&mut rng));
        // Every signal starts at 1, and each relay wrote once as it was made.
        let mut vals = vec![1_i64; g.signals.len()];
        for o in g.effects.iter().filter_map(|e| e.writes) {
            vals[o] = vals[o].saturating_add(1);
        }
        for step in 0..32 {
            end();
            let before: Vec<u32> = g.effects.iter().map(|e| e.runs.get()).collect();
            let w = rng.below(4);
            let by = if rng.below(2) == 0 { 1_i64 } else { 2_i64 };
            let Expected {
                ran,
                writes,
                after,
                skipped: clean,
            } = expected(&g, &vals, w, by);
            skipped = skipped.saturating_add(clean);
            g.signals[w].update(|v| *v = v.saturating_add(by));
            let frame = end();
            assert_eq!(frame.record.detectors, 0, "seed {seed} step {step}");
            vals = after;
            let live: Vec<i64> = g.signals.iter().map(|s| s.get_untracked()).collect();
            assert_eq!(live, vals, "seed {seed} step {step}: the model's values");
            let runs: Vec<bool> = g.effects.iter().zip(&before).map(|(e, b)| e.runs.get() > *b).collect();
            assert_eq!(runs, ran, "seed {seed} step {step}: the effects that ran");
            let effects = of(&frame, Op::Effect);
            let want = u64::try_from(ran.iter().filter(|r| **r).count()).unwrap_or(0);
            assert_eq!(sum(&effects), want, "seed {seed} step {step}: one op per run");
            for e in &effects {
                assert_eq!(
                    label(e.key.why),
                    Some(SIGNAL_LABELS[w]),
                    "seed {seed} step {step}: {e:?}"
                );
            }
            assert_eq!(frame.writes(), writes, "seed {seed} step {step}: writes");
            assert_eq!(depth(), 0);
        }
        drop(g);
        scope.dispose();
    }
    // The equal-computed transition is exercised: marks that resolve clean
    // and must be forgotten before the next write wakes their effect.
    assert!(skipped > 0, "no mark resolved clean: the generator misses class 37");
}

// ── off ──────────────────────────────────────────────────────────────────

#[test]
fn off_counts_nothing_and_writes_no_record() {
    let (sink, mut feed) = super::super::pool();
    sink.attach();
    let a = Signal::labeled("off", 0_i32);
    let _e = Effect::new(move || {
        a.get();
    });
    super::super::enable(false);
    a.set(1);
    let frame = end();
    super::super::enable(true);
    assert_eq!(frame, Frame::default());
    assert_eq!(feed.drain(|_, _| {}), 0);
}

/// Review N4: a timebase the host did not give (0/0) times a span as 0,
/// never as `u64::MAX`; a known one converts exactly and saturates past
/// `u64` nanoseconds.
#[test]
fn a_span_on_an_unknown_timebase_is_zero_not_the_maximum() {
    use crate::clock::Timebase;
    assert_eq!(span_ns(Timebase(0, 0), 3_000), 0);
    assert_eq!(span_ns(Timebase(1, 0), 3_000), 0);
    assert_eq!(span_ns(Timebase(125, 3), 3), 125);
    assert_eq!(span_ns(Timebase(1, 1), 7), 7);
    assert_eq!(span_ns(Timebase(u32::MAX, 1), u64::MAX), u64::MAX);
}
