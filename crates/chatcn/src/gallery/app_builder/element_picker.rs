//! Picking on the booking page and attaching the element, and the picker's states.

use gui::component::each;
use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, NamedKey, Scenario, ScenarioError, Signal, div, text_bound};

use super::{booking_page, kiln, labelled, pick_tree};
use crate::app_builder::{ElementPickerProps, element_picker};
use crate::gallery::{click_named, example, page_frame};
use crate::theme::use_chatcn;

/// The demo, with what it attached, and the states.
pub fn render() -> Element {
    component(|| {
        let c = use_chatcn();
        // What the message has attached: each element's path and label.
        let attached: Signal<Vec<(String, String)>> = Signal::new(Vec::new());
        let screen = crate::computer_use::Screen::new(|| booking_page(kiln).into_element());
        let s2 = screen.clone();
        let s3 = screen.clone();
        let s4 = screen.clone();
        page_frame(
            "Element picker",
            "Hover the preview for tag, size and padding, click to select, walk the tree with the arrow keys and press \
             Command L to attach the element.",
            [
                example(
                    "Pick and attach",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(12.0)
                        .width(762.0)
                        .child(
                            element_picker(move || {
                                ElementPickerProps::default()
                                    .tree(pick_tree())
                                    .screen_slot(screen.clone())
                                    .in_chat(attached.with(|a| a.iter().map(|(p, _)| p.clone()).collect()))
                                    .on_add_to_chat(move |e| attached.update(|a| a.push((e.path.clone(), e.label()))))
                            })
                            .default_value(Some("0.1.0.0".to_owned())),
                        )
                        .child(
                            div()
                                .named("element-picker-demo-chips")
                                .display(Display::Flex)
                                .gap(6.0)
                                .min_height(24.0)
                                .child(each(
                                    move || attached.get(),
                                    |(p, _)| p.clone(),
                                    move |row| {
                                        div()
                                            .padding_x(8.0)
                                            .height(24.0)
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .radius(6.0)
                                            .border(1.0)
                                            .border_color(move || c.get().border)
                                            .text_size(12.0)
                                            .child(text_bound(move || row.with_item(|(_, l)| l.clone())))
                                    },
                                ))
                                .child(
                                    text_bound(move || match attached.with(Vec::len) {
                                        0 => "Nothing attached".to_owned(),
                                        1 => "1 element attached".to_owned(),
                                        n => format!("{n} elements attached"),
                                    })
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle),
                                ),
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
                            "Deep selection, the path folds in the middle",
                            element_picker(
                                ElementPickerProps::default()
                                    .tree(pick_tree())
                                    .screen_slot(s2)
                                    .height(Some(220.0)),
                            )
                            .default_value(Some("0.2.1.0".to_owned())),
                        ))
                        .child(labelled(
                            "Picking off, the preview is interactive",
                            element_picker(
                                ElementPickerProps::default()
                                    .tree(pick_tree())
                                    .screen_slot(s3)
                                    .height(Some(160.0)),
                            )
                            .default_active(false),
                        ))
                        .child(labelled(
                            "Disabled while the agent edits",
                            element_picker(
                                ElementPickerProps::default()
                                    .tree(pick_tree())
                                    .screen_slot(s4)
                                    .height(Some(160.0))
                                    .disabled(true)
                                    .disabled_reason(Some(
                                        "The agent is editing this page. Picking comes back when it finishes."
                                            .to_owned(),
                                    )),
                            ),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Walk to the parent, then attach.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "element-picker-crumb")?;
    s.frame("root picked")?;
    s.press(NamedKey::ArrowDown, gui::Modifiers::default());
    s.settle()?;
    click_named(s, "element-picker-add")?;
    s.frame("attached")?;
    Ok(())
}
