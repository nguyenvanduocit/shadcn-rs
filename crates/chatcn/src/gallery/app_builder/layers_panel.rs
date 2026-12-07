//! The booking page's element tree as layers: select, rename, hide, lock and reorder, and the panel's states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, NamedKey, Scenario, ScenarioError, Signal, div, text_bound};

use super::{MockNode, booking, labelled};
use crate::app_builder::{LayerChange, LayerKind, LayerNode, LayersPanelProps, layers_panel};
use crate::gallery::{click_named, example, page_frame};
use crate::theme::use_chatcn;

fn kind_of(n: &MockNode) -> LayerKind {
    match n.tag {
        "h1" | "h2" => LayerKind::Heading,
        "p" => LayerKind::Text,
        "button" | "a" if n.children.is_empty() => LayerKind::Button,
        "section" | "header" => LayerKind::Section,
        "article" | "aside" => LayerKind::Component,
        _ if n.name.contains("grid") || n.name.contains("Grid") => LayerKind::Grid,
        _ if n.children.is_empty() => LayerKind::Frame,
        _ => LayerKind::Stack,
    }
}

/// The booking page as layers, ids by path.
pub(crate) fn layers() -> Vec<LayerNode> {
    fn conv(n: &MockNode, id: String) -> LayerNode {
        let mut l = LayerNode::new(id.clone(), n.name, kind_of(n)).children(
            n.children
                .iter()
                .enumerate()
                .map(|(k, c)| conv(c, format!("{id}.{k}")))
                .collect(),
        );
        l.tag = Some(n.tag.to_owned());
        l
    }
    booking()
        .children
        .iter()
        .enumerate()
        .map(|(k, c)| conv(c, k.to_string()))
        .collect()
}

fn says(change: &LayerChange) -> String {
    match change {
        LayerChange::Move { id, parent, index } => {
            format!("Moved {id} to {} at {index}", parent.as_deref().unwrap_or("the top"))
        }
        LayerChange::Rename { id, name } => format!("Renamed {id} to {name}"),
        LayerChange::Visibility { id, hidden } => format!("{} {id}", if *hidden { "Hid" } else { "Showed" }),
        LayerChange::Lock { id, locked } => format!("{} {id}", if *locked { "Locked" } else { "Unlocked" }),
    }
}

/// The demo, the last change it wrote back, and the states.
pub fn render() -> Element {
    component(|| {
        let c = use_chatcn();
        let last: Signal<Option<String>> = Signal::new(None);
        page_frame(
            "Layers panel",
            "The page's elements as a tree. Select one to outline it, drag or press Alt and an arrow to reorder, F2 to \
             rename, and hide or lock it from its row.",
            [
                example(
                    "The booking page",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(10.0)
                        .width(300.0)
                        .child(
                            layers_panel(
                                LayersPanelProps::default()
                                    .max_height(Some(420.0))
                                    .on_layers_change(move |_, ch| last.set(Some(says(&ch)))),
                            )
                            .default_layers(layers())
                            .default_selected_id(Some("1.0.0".to_owned()))
                            .default_expanded(vec!["1".to_owned(), "1.0".to_owned()]),
                        )
                        .child(
                            text_bound(move || last.get().unwrap_or_else(|| "No changes yet".to_owned()))
                                .named("layers-panel-demo-last")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                        ),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .gap(16.0)
                        .align_items(Align::Start)
                        .child(labelled(
                            "Read only while the agent edits",
                            layers_panel(LayersPanelProps::default().read_only(true))
                                .default_layers(layers())
                                .default_expanded(vec!["0".to_owned()]),
                        ))
                        .child(labelled(
                            "Reading the page",
                            layers_panel(LayersPanelProps::default().loading(true)),
                        ))
                        .child(labelled("No page yet", layers_panel(LayersPanelProps::default())))
                        .child(labelled(
                            "Could not read the page",
                            layers_panel(LayersPanelProps::default().error(Some(
                                "The preview stopped responding. Reload it, then retry.".to_owned(),
                            ))),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Select a row, move it down, then hide it.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "layers-panel-row")?;
    s.press(NamedKey::ArrowDown, gui::Modifiers::default());
    s.settle()?;
    s.frame("next row")?;
    click_named(s, "layers-panel-eye")?;
    s.frame("hidden")?;
    Ok(())
}
