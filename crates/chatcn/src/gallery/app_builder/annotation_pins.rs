//! Notes pinned on the booking page and sent to the agent as one message, and the pins' states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal, div, text_bound};

use super::{PAGE, booking_page, kiln, labelled, pick_tree};
use crate::app_builder::{
    AnnotationPin, AnnotationPinsProps, TargetAt, annotation_pins, format_annotation_message, path_text, pick_at,
    picked,
};
use crate::computer_use::Screen;
use crate::gallery::{click_named, example, page_frame};
use crate::theme::use_chatcn;

/// What is under a point of the booking page, as the picker names it.
pub(crate) fn target_at() -> TargetAt {
    let tree = pick_tree();
    TargetAt::new(move |x, y| {
        let path = pick_at(&tree, x, y)?;
        picked(&tree, &path_text(&path)).map(|e| e.label())
    })
}

/// The demo's notes.
pub(crate) fn pins() -> Vec<AnnotationPin> {
    let at = |x: f32, y: f32| (x / PAGE.0, y / PAGE.1);
    let (x1, y1) = at(150.0, 150.0);
    let (x2, y2) = at(620.0, 180.0);
    let (x3, y3) = at(120.0, 380.0);
    vec![
        AnnotationPin::new("pin-1", x1, y1, "Make the headline shorter, two lines at most.").on("h1 Headline"),
        AnnotationPin::new("pin-2", x2, y2, "Show the instructor's name on the next class card.")
            .on("aside Next class"),
        AnnotationPin::new("pin-3", x3, y3, "Use the brand orange for the section title.")
            .on("h2 Section title")
            .resolved(true),
    ]
}

/// The demo, the message it sent, and the states.
pub fn render() -> Element {
    component(|| {
        let c = use_chatcn();
        let sent: Signal<Option<String>> = Signal::new(None);
        let screen = Screen::new(|| booking_page(kiln).into_element());
        let (s2, s3) = (screen.clone(), screen.clone());
        page_frame(
            "Annotation pins",
            "Press C or Add note, click the preview to drop a pin and write what should change. Send gives the agent \
             every open note as one numbered message, each saying where it is.",
            [
                example(
                    "Notes on the booking page",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(12.0)
                        .width(762.0)
                        .child(
                            annotation_pins(
                                AnnotationPinsProps::default()
                                    .screen(screen)
                                    .target_at(target_at())
                                    .on_send(move |p| sent.set(Some(format_annotation_message(&p)))),
                            )
                            .default_pins(pins()),
                        )
                        .child(
                            text_bound(move || sent.get().unwrap_or_else(|| "Nothing sent yet".to_owned()))
                                .named("annotation-pins-demo-sent")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                        ),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .width(762.0)
                        .child(labelled(
                            "Sending",
                            annotation_pins(AnnotationPinsProps::default().screen(s2).height(200.0).sending(true))
                                .default_pins(pins()),
                        ))
                        .child(labelled(
                            "Disabled while the agent edits",
                            annotation_pins(
                                AnnotationPinsProps::default()
                                    .screen(s3)
                                    .height(200.0)
                                    .disabled(true)
                                    .disabled_reason(Some("Notes come back when the agent finishes.".to_owned())),
                            ),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Open a note, then send.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "annotation-pins-pin")?;
    s.frame("note open")?;
    click_named(s, "annotation-pins-send")?;
    s.frame("sent")?;
    Ok(())
}
