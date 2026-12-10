//! A text leaf is measured again only when what it measures changes (D334,
//! LAYOUT-MEASURE-COUNT): an equal re-render and a colour change run no
//! measure; a clamp toggle and a width change run some. Plain and under
//! `GUI_COLD_CHECK=1`, which the scenario honours (`check_cold`).
//!
//! The broken variant is `gui::layout::break_leaf_changed`, a switch
//! that forces `leaf_changed = false` in `patch.rs`; the test
//! `broken_leaf_changed_is_caught` shows who catches it.

use gui::element::text_bound;
use gui::prelude::*;
use gui::{Color, Scenario, ScenarioError, Signal, div};

#[derive(Clone, Copy)]
struct Knobs {
    tick: Signal<u32>,
    color: Signal<bool>,
    clamp: Signal<bool>,
    width: Signal<f32>,
    word: Signal<bool>,
}

fn knobs() -> Knobs {
    Knobs {
        tick: Signal::new(0),
        color: Signal::new(false),
        clamp: Signal::new(false),
        width: Signal::new(200.0),
        word: Signal::new(false),
    }
}

const LONG: &str = "The quick brown fox jumps over the lazy dog and keeps running through the whole field";

fn scenario(k: Knobs) -> Result<Scenario, ScenarioError> {
    let mut s = Scenario::measuring(
        move || {
            div().child(
                text_bound(move || {
                    // Reads `tick` so a write re-lays out with an equal value.
                    let _ = k.tick.get();
                    if k.word.get() {
                        format!("{LONG} again")
                    } else {
                        LONG.to_string()
                    }
                })
                .text_color(move || {
                    if k.color.get() {
                        Color::hex(0x00cc_2200)
                    } else {
                        Color::BLACK
                    }
                })
                .line_clamp(move || if k.clamp.get() { 1 } else { 100 })
                .width(move || k.width.get()),
            )
        },
        500,
        300,
        1.0,
    )?;
    s.check_cold(gui::app::cold_check_asked());
    s.settle()?;
    s.settle()?;
    Ok(s)
}

fn measures(s: &mut Scenario, change: impl FnOnce()) -> Result<u64, ScenarioError> {
    s.act("change", change);
    Ok(s.frame("step")?.layout.measures)
}

#[test]
fn text_leaf_is_measured_again_only_on_change() -> Result<(), ScenarioError> {
    let k = knobs();
    let mut s = scenario(k)?;
    let rebound_equal = measures(&mut s, || k.tick.set(1))?;
    let colour = measures(&mut s, || k.color.set(true))?;
    let clamp = measures(&mut s, || k.clamp.set(true))?;
    let width = measures(&mut s, || k.width.set(120.0))?;
    let content = measures(&mut s, || k.word.set(true))?;
    println!(
        "LAYOUT-MEASURE-COUNT rebound_equal_content {rebound_equal} colour {colour} clamp {clamp} width {width} content {content}"
    );
    assert_eq!(
        rebound_equal, 0,
        "a retained text binding re-evaluated with equal content measures nothing"
    );
    assert_eq!(colour, 0, "a colour change measures nothing");
    assert!(clamp > 0, "a clamp toggle measures");
    assert!(width > 0, "a width change measures");
    assert!(content > 0, "a content change measures");
    Ok(())
}

/// The broken variant (`leaf_changed = false` on a content change) is
/// caught twice: plain, by the counts (the content change measures 0 times,
/// where the good tree measures more than 0); under `GUI_COLD_CHECK=1`, by
/// the cold check (the leaf keeps its stale 200x96 where a cold build gives a
/// different size and the frame panics).
#[test]
fn broken_leaf_changed_is_caught() -> Result<(), ScenarioError> {
    let k = knobs();
    let mut s = scenario(k)?;
    let run = {
        let _broken = gui::layout::break_leaf_changed();
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| measures(&mut s, || k.word.set(true))))
    };
    if gui::app::cold_check_asked() {
        let Err(payload) = run else {
            panic!("cold: the cold check must see the stale leaf");
        };
        let msg = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .unwrap_or_default();
        assert!(
            msg.contains("differs from a cold one") && msg.contains("Text") && msg.contains("resized"),
            "cold: a text resize mismatch, got: {msg}"
        );
    } else {
        assert!(
            matches!(run, Ok(Ok(0))),
            "plain: the counts must see 0 measures on a content change"
        );
    }
    Ok(())
}

/// Codex's repro: a panic while the variant is on must not leak it into the
/// next scenario on the thread (the guard restores on unwind).
#[test]
fn a_panic_under_the_broken_variant_does_not_leak_it() -> Result<(), ScenarioError> {
    fn first_frame_measures() -> Result<u64, ScenarioError> {
        let mut scene = Scenario::measuring(|| div().child(gui::text("Measure me").width(200.0)), 500, 300, 1.0)?;
        Ok(scene.frame("first frame")?.layout.measures)
    }
    let baseline = first_frame_measures()?;
    assert!(baseline > 0);
    let unwound = std::panic::catch_unwind(|| {
        let _broken = gui::layout::break_leaf_changed();
        panic!("unwinds while the variant is on");
    });
    assert!(unwound.is_err());
    assert_eq!(
        first_frame_measures()?,
        baseline,
        "the variant must not outlive its guard"
    );
    Ok(())
}
