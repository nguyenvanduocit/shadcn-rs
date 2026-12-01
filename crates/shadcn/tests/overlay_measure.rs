//! Deterministic construction and binding work for opening and closing each overlay.

use gui::prelude::*;
use gui::{Scenario, ScenarioError, Signal, div};
use shadcn::{dialog, toast, toaster, tooltip};

#[expect(clippy::print_stdout, reason = "score.py reads the counters")]
fn measure(s: &mut Scenario, case: &str, act: impl FnOnce()) -> Result<(), ScenarioError> {
    let before = gui::component::stats();
    s.act(case, act);
    let frame = s.frame(case)?;
    let bindings = frame.bindings;
    let frame_setups = frame.setups.len();
    let after = gui::component::stats();
    println!(
        "OVERLAY-MEASURE {case}: setups {} unmounts {} bindings {bindings} frame_setups {frame_setups}",
        after.setups.abs_diff(before.setups),
        after.unmounts.abs_diff(before.unmounts)
    );
    s.settle()
}

#[test]
#[ignore = "score.py --measure"]
fn open_close() -> Result<(), ScenarioError> {
    let dialog_open = Signal::new(false);
    let tooltip_open = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(dialog("Editor", |p| p).open(dialog_open))
                .child(tooltip(div().child("Help"), "Hint").open(tooltip_open))
                .child(toaster())
                .into_element()
        },
        800,
        600,
        1.0,
    )?;
    s.settle()?;
    measure(&mut s, "dialog-open", || dialog_open.set(true))?;
    s.locate("Editor")?;
    measure(&mut s, "dialog-close", || dialog_open.set(false))?;
    measure(&mut s, "tooltip-open", || tooltip_open.set(true))?;
    s.locate("Hint")?;
    measure(&mut s, "tooltip-close", || tooltip_open.set(false))?;
    let mut id = None;
    measure(&mut s, "toast-open", || id = Some(toast("Saved")))?;
    s.locate("Saved")?;
    measure(&mut s, "toast-close", || toast::dismiss(id.expect("toast opened")))?;
    Ok(())
}

fn opening_writes(background_rows: usize, row_height: f32) -> Result<[u64; 3], ScenarioError> {
    let dialog_open = Signal::new(false);
    let tooltip_open = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            gui::column(|lay| {
                for _ in 0..background_rows {
                    lay.hug(div().height(row_height));
                }
                lay.hug(dialog("Editor", |p| p).open(dialog_open));
                lay.hug(tooltip(div().child("Help"), "Hint").open(tooltip_open));
                lay.hug(toaster());
            })
            .into_element()
        },
        800,
        600,
        1.0,
    )?;
    s.settle()?;
    s.act("open dialog", || dialog_open.set(true));
    let dialog = s.frame("dialog")?.visits.placed;
    s.act("close dialog", || dialog_open.set(false));
    s.settle()?;
    s.act("open tooltip", || tooltip_open.set(true));
    let tooltip = s.frame("tooltip")?.visits.placed;
    s.act("close tooltip", || tooltip_open.set(false));
    s.settle()?;
    s.act("notify", || {
        toast("Saved");
    });
    let toast = s.frame("toast")?.visits.placed;
    Ok([dialog, tooltip, toast])
}

#[test]
fn opening_overlays_preserves_background_frame_entries() -> Result<(), ScenarioError> {
    // The trigger has the same position in both pages, so the tooltip chooses the same side.
    assert_eq!(opening_writes(4, 16.0)?, opening_writes(64, 1.0)?);
    Ok(())
}
