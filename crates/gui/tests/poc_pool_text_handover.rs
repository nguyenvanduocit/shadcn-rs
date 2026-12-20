//! Repro (cove T-031): text a layout pool thread shaped is shaped again by paint. 40 rows shaped like cove's
//! project page (a name, then a 1.5-3 KB argument line cut with an ellipsis, then three numbers) mount at once;
//! the mount's layout runs on the pool (`jobs` > 0). Every distinct piece shaped once reads `text shaped` near
//! the count of distinct pieces (40 argument lines and a few shared labels); paint shaping them again doubles it.
//! Run: `cargo test --release -p gui --test poc_pool_text_handover -- --ignored --nocapture`.

use gui::app::Scenario;
use gui::prelude::*;
use gui::{Signal, div, text};

const ROWS: usize = 40;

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

/// The mount frame's report line (time) and its counts line (jobs, text shaped).
#[expect(clippy::unwrap_used, reason = "a repro that cannot run is a failed test")]
fn mount(len: usize) -> String {
    let component = move || {
        gui::component::once::component(move || {
            let more = Signal::labeled("poc_more", false);
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .child(gui::component::show(
                    move || more.get(),
                    move || {
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .children((0..ROWS).map(|i| row(args(len, i))))
                    },
                ))
        })
        .into_element()
    };
    let scenario = Scenario::measuring(component, 1280, 1400, 2.0).unwrap();
    let mut s = gui::devtools::Session::new(scenario).unwrap();
    s.run("frame").unwrap();
    let out = s.run("set poc_more true").unwrap();
    let time = out
        .lines()
        .find(|l| l.contains("time "))
        .unwrap_or("")
        .trim()
        .to_owned();
    let calls = out
        .lines()
        .find(|l| l.contains("text shaped"))
        .map(|l| l.get(l.find("calls").unwrap_or(0)..).unwrap_or("").to_owned());
    format!("{time} | {}", calls.unwrap_or_default())
}

#[test]
#[ignore = "repro: prints timings and shape counts"]
fn poc_pool_text_handover_mount() {
    for len in [40, 1500, 3000, 40, 1500, 3000] {
        println!("POC rows={ROWS} len={len:>5}: {}", mount(len));
    }
}
