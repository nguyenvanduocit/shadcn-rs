//! Repro (cove T-031): a `truncate(true)` line costs its full length. Three rows shaped like cove's process
//! table (a name, then a long argument line cut with an ellipsis, then three fixed-width numbers) mount into a
//! settled table; the mount frame's layout and paint times grow with the argument's length, not with the nodes.
//! Run: `cargo test --release -p gui --test poc_truncate_long -- --ignored --nocapture`.

use gui::app::Scenario;
use gui::prelude::*;
use gui::{Signal, div, text};

fn row(args: String) -> gui::Element {
    div()
        .display(Display::Flex)
        .height(28.0)
        .min_width(0.0)
        .child(
            div()
                .display(Display::Flex)
                .flex_grow(1.0)
                .min_width(0.0)
                .overflow(Overflow::Hidden)
                .child(text("zsh").truncate(true).min_width(0.0).flex_shrink(0.0))
                .child(text(args).truncate(true).min_width(0.0)),
        )
        .child(text("0%").width(48.0).flex_shrink(0.0).nowrap(true))
        .child(text("2 MB").width(66.0).flex_shrink(0.0).nowrap(true))
        .child(text("0s").width(60.0).flex_shrink(0.0).nowrap(true))
        .into_element()
}

fn args(len: usize, seed: usize) -> String {
    format!("{seed} -c source /Users/x/.claude/shell-snapshots/snapshot-zsh.sh && eval 'cargo build' ")
        .chars()
        .cycle()
        .take(len)
        .collect()
}

/// The mount frame's (layout, paint) ms for three rows of `len`-byte arguments, and a hover frame's paint.
#[expect(clippy::unwrap_used, reason = "a repro that cannot run is a failed test")]
fn mount(len: usize) -> String {
    let component = move || {
        gui::component::once::component(move || {
            let more = Signal::labeled("poc_more", false);
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .children((0..20).map(|i| row(args(40, i))))
                .child(gui::component::show(
                    move || more.get(),
                    move || {
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .children((0_usize..3).map(|i| row(args(len, i.saturating_add(100)))))
                    },
                ))
        })
        .into_element()
    };
    let scenario = Scenario::measuring(component, 1280, 900, 2.0).unwrap();
    let mut s = gui::devtools::Session::new(scenario).unwrap();
    s.run("frame").unwrap();
    let out = s.run("set poc_more true").unwrap();
    let time = out
        .lines()
        .find(|l| l.contains("time "))
        .unwrap_or("")
        .trim()
        .to_owned();
    let calls = out.lines().find(|l| l.contains("text shaped")).map(|l| {
        let at = l.find("calls").unwrap_or(0);
        l.get(at..).unwrap_or("").to_owned()
    });
    format!("{time} | {}", calls.unwrap_or_default())
}

#[test]
#[ignore = "repro: prints timings"]
fn poc_truncate_long_mount() {
    for len in [40, 400, 3000, 40, 400, 3000] {
        println!("POC len={len:>5}: {}", mount(len));
    }
}

/// One scenario, the long rows mounted again and again (shaped afresh each time: unused text is let go after two
/// frames), for a profiler to sample.
#[test]
#[ignore = "repro: a loop to sample"]
fn poc_truncate_long_loop() {
    let component = move || {
        gui::component::once::component(move || {
            let more = Signal::labeled("poc_more", false);
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .children((0..20).map(|i| row(args(40, i))))
                .child(gui::component::show(
                    move || more.get(),
                    move || {
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .children((0_usize..3).map(|i| row(args(3000, i.saturating_add(100)))))
                    },
                ))
        })
        .into_element()
    };
    let scenario = Scenario::measuring(component, 1280, 900, 2.0).unwrap();
    let mut s = gui::devtools::Session::new(scenario).unwrap();
    s.run("frame").unwrap();
    for _ in 0..1500 {
        s.run("set poc_more true").unwrap();
        s.run("set poc_more false").unwrap();
        for _ in 0..3 {
            s.run("frame").unwrap();
        }
    }
}

/// The frame after only the numbers of 23 rows change (3 of them with `len`-byte arguments): (layout, paint).
#[expect(clippy::unwrap_used, reason = "a repro that cannot run is a failed test")]
fn numbers(len: usize) -> String {
    let component = move || {
        gui::component::once::component(move || {
            let tick = Signal::labeled("poc_tick", 0_i64);
            let row = move |args: String| {
                div()
                    .display(Display::Flex)
                    .height(28.0)
                    .min_width(0.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .overflow(Overflow::Hidden)
                            .child(text("zsh").truncate(true).min_width(0.0).flex_shrink(0.0))
                            .child(text(args).truncate(true).min_width(0.0)),
                    )
                    .child(
                        gui::text_bound(move || format!("{}%", tick.get()))
                            .width(48.0)
                            .flex_shrink(0.0)
                            .nowrap(true),
                    )
                    .child(
                        gui::text_bound(move || format!("{} MB", tick.get().saturating_mul(3)))
                            .width(66.0)
                            .flex_shrink(0.0)
                            .nowrap(true),
                    )
                    .child(
                        gui::text_bound(move || format!("{}s", tick.get().saturating_mul(7)))
                            .width(60.0)
                            .flex_shrink(0.0)
                            .nowrap(true),
                    )
            };
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .children((0..20).map(move |i| row(args(40, i))))
                .children((0_usize..3).map(move |i| row(args(len, i.saturating_add(100)))))
        })
        .into_element()
    };
    let scenario = Scenario::measuring(component, 1280, 900, 2.0).unwrap();
    let mut s = gui::devtools::Session::new(scenario).unwrap();
    s.run("frame").unwrap();
    let mut out = String::new();
    for n in 1..4 {
        let r = s.run(&format!("set poc_tick {n}")).unwrap();
        let time = r.lines().find(|l| l.contains("time ")).unwrap_or("").trim().to_owned();
        out.push_str(&time);
        out.push_str(" || ");
    }
    out
}

#[test]
#[ignore = "repro: prints timings"]
fn poc_truncate_long_numbers() {
    for len in [40, 3000, 40, 3000] {
        println!("POC numbers len={len:>5}: {}", numbers(len));
    }
}
