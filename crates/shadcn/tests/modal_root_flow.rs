//! MODAL-ROOT-FLOW: a modal root takes a place in flow only while it shows a trigger (cove: chatcn markdown +12 px).
//!
//! Radix `Dialog.Root` renders no box; only `Dialog.Trigger` sits in flow, and the panel presents on a layer. So a
//! controlled dialog, sheet, alert dialog or drawer with no trigger adds no flex gap to the column that holds it.

#![expect(clippy::expect_used, reason = "a missing node fails the scenario")]

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};
use shadcn::{DrawerDirection, SheetSide, alert_dialog, dialog, drawer, sheet};

const LINE: f32 = 24.0;
const GAP: f32 = 12.0;
const TRIGGER: f32 = 30.0;
const EPS: f32 = 0.01;

/// A column with gap 12 holding a 24 px line and the modal.
fn column(modal: impl IntoElement) -> Element {
    div()
        .child(
            div()
                .named("column")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(GAP)
                .child(div().named("line").height(LINE))
                .child(modal),
        )
        .into_element()
}

fn trigger() -> gui::Div {
    div().named("open-trigger").width(80.0).height(TRIGGER).child("Open")
}

fn bounds(s: &Scenario, name: &str) -> gui::Bounds {
    s.last()
        .walk()
        .find(|n| n.name == Some(name))
        .expect("mounted")
        .bounds(gui::inspect::OUTSIDE)
}

fn assert_near(actual: f32, expected: f32, what: &str) {
    assert!((actual - expected).abs() < EPS, "{what}: {actual}, expected {expected}");
}

/// A controlled modal of each kind, closed, with no trigger.
fn assert_out_of_flow(root: &str, make: fn(Signal<bool>) -> Element) -> Result<(), ScenarioError> {
    let open = Signal::new(false);
    let mut s = Scenario::measuring(move || column(make(open)), 640, 480, 1.0)?;
    s.settle()?;
    assert_near(bounds(&s, "column").height, LINE, "column");
    let r = bounds(&s, root);
    assert_near(r.width, 0.0, "root width");
    assert_near(r.height, 0.0, "root height");
    Ok(())
}

#[test]
fn a_controlled_dialog_adds_no_gap() -> Result<(), ScenarioError> {
    assert_out_of_flow("dialog", |open| dialog("Settings", |p| p).open(open).into_element())
}

#[test]
fn a_controlled_sheet_adds_no_gap() -> Result<(), ScenarioError> {
    assert_out_of_flow("sheet", |open| {
        sheet(SheetSide::Right, "Settings", |p| p).open(open).into_element()
    })
}

#[test]
fn a_controlled_alert_dialog_adds_no_gap() -> Result<(), ScenarioError> {
    assert_out_of_flow("alert-dialog", |open| {
        alert_dialog("Confirm", |p| p.footer(|f| f.cancel("Cancel")))
            .open(open)
            .into_element()
    })
}

#[test]
fn a_controlled_drawer_adds_no_gap() -> Result<(), ScenarioError> {
    assert_out_of_flow("drawer", |open| {
        drawer(DrawerDirection::Down, "Settings", |p| p)
            .open(open)
            .into_element()
    })
}

#[test]
fn a_dialog_with_a_trigger_keeps_its_layout() -> Result<(), ScenarioError> {
    let mut s = Scenario::measuring(|| column(dialog("Settings", |p| p).trigger(trigger())), 640, 480, 1.0)?;
    s.settle()?;
    let column = bounds(&s, "column");
    assert_near(column.height, LINE + GAP + TRIGGER, "column");
    let root = bounds(&s, "dialog");
    assert_near(root.y - column.y, LINE + GAP, "root y");
    assert_near(root.height, TRIGGER, "root height");
    assert_near(bounds(&s, "open-trigger").y - column.y, LINE + GAP, "trigger y");
    Ok(())
}

#[test]
fn trigger_when_moves_the_root_into_and_out_of_flow() -> Result<(), ScenarioError> {
    let shown = Signal::new(false);
    let mut s = Scenario::measuring(
        move || column(dialog("Settings", |p| p).trigger_when(move || shown.get(), trigger())),
        640,
        480,
        1.0,
    )?;
    s.settle()?;
    let root = s.last().walk().find(|n| n.name == Some("dialog")).map(|n| n.id);
    for on in [false, true, false, true] {
        s.act("toggle trigger", || shown.set(on));
        s.settle()?;
        let (height, trigger) = if on {
            (LINE + GAP + TRIGGER, TRIGGER)
        } else {
            (LINE, 0.0)
        };
        assert_near(bounds(&s, "column").height, height, "column");
        assert_near(bounds(&s, "dialog").height, trigger, "root height");
        assert_eq!(
            s.last().walk().any(|n| n.name == Some("open-trigger")),
            on,
            "trigger shown"
        );
        assert_eq!(
            s.last().walk().find(|n| n.name == Some("dialog")).map(|n| n.id),
            root,
            "the root is retained"
        );
    }
    Ok(())
}

#[test]
fn a_controlled_dialog_opens_shows_its_panel_and_closes() -> Result<(), ScenarioError> {
    let open = Signal::new(false);
    let mut s = Scenario::measuring(move || column(dialog("Settings", |p| p).open(open)), 640, 480, 1.0)?;
    s.settle()?;
    assert!(s.open_layers().is_empty());
    s.act("open", || open.set(true));
    s.settle()?;
    assert_eq!(s.open_layers().len(), 1);
    assert!(s.last().walk().any(|n| n.name == Some("dialog-content")));
    assert_near(bounds(&s, "column").height, LINE, "column while open");
    s.act("close", || open.set(false));
    s.settle()?;
    assert!(s.open_layers().is_empty());
    assert!(!s.last().walk().any(|n| n.name == Some("dialog-content")));
    assert_near(bounds(&s, "column").height, LINE, "column after close");
    Ok(())
}
