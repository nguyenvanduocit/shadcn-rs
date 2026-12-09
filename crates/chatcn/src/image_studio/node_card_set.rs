//! Controls and port definitions for the stock image workflow cards.

use gui::component::once::component;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Element, Key, NamedKey, Role, TextField, text, text_bound};

use super::node_canvas::{CanvasNode, CanvasPort};
use super::relight_sphere::range;
use super::studio_parts::{StudioStatus, action, button, card, checked, col, finite, handler, heading, reactive, row};
use crate::read;

/// A stock card definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MediaNodeSpec {
    /// Stable renderer id.
    pub id: &'static str,
    /// Palette title.
    pub title: &'static str,
    /// Palette description.
    pub description: &'static str,
}
/// Available media workflow cards.
pub const MEDIA_NODE_SPECS: [MediaNodeSpec; 7] = [
    MediaNodeSpec {
        id: "prompt",
        title: "Prompt",
        description: "Write the image prompt",
    },
    MediaNodeSpec {
        id: "image-input",
        title: "Image input",
        description: "Supply a source image",
    },
    MediaNodeSpec {
        id: "model",
        title: "Image model",
        description: "Generate new images",
    },
    MediaNodeSpec {
        id: "upscale",
        title: "Upscale",
        description: "Increase output dimensions",
    },
    MediaNodeSpec {
        id: "mask",
        title: "Mask",
        description: "Select part of an image",
    },
    MediaNodeSpec {
        id: "llm",
        title: "Language model",
        description: "Transform prompt text",
    },
    MediaNodeSpec {
        id: "output",
        title: "Output",
        description: "Review generated images",
    },
];
impl MediaNodeSpec {
    /// A new node with typed ports and usable starting values.
    pub fn node(self, id: impl Into<String>, x: f32, y: f32) -> CanvasNode {
        let specs: &[(&str, &str, bool, bool)] = match self.id {
            "prompt" => &[("text", "text", true, false)],
            "image-input" => &[("image", "image", true, false)],
            "model" => &[
                ("prompt", "text", false, false),
                ("image", "image", false, false),
                ("mask", "mask", false, false),
                ("images", "image", true, false),
            ],
            "upscale" => &[("image-in", "image", false, false), ("image-out", "image", true, false)],
            "mask" => &[("image", "image", false, false), ("mask", "mask", true, false)],
            "llm" => &[("text-in", "text", false, false), ("text-out", "text", true, false)],
            "output" => &[("images", "image", false, true)],
            _ => &[],
        };
        let ports = specs
            .iter()
            .map(|&(id, kind, output, multiple)| CanvasPort {
                id: id.into(),
                label: id.into(),
                kind: kind.into(),
                output,
                multiple,
            })
            .collect();
        let data = match self.id {
            "prompt" => serde_json::json!({"text":""}),
            "image-input" => serde_json::json!({"src":"","alt":"","name":"","width":0,"height":0}),
            "model" => {
                serde_json::json!({"model":"Default","models":["Default"],"steps":28,"guidance":7,"seed":null,"count":1})
            }
            "upscale" => serde_json::json!({"factor":2,"width":0,"height":0}),
            "mask" => serde_json::json!({"mode":"subject","src":""}),
            "llm" => serde_json::json!({"instruction":"","model":"Default","output":""}),
            "output" => serde_json::json!({"images":[],"count":1}),
            _ => serde_json::json!({}),
        };
        CanvasNode {
            id: id.into(),
            kind: self.id.into(),
            label: self.title.into(),
            x,
            y,
            ports,
            data,
            ..Default::default()
        }
    }
}
/// A standalone card.
#[derive(Clone)]
#[non_exhaustive]
pub struct NodeCardProps {
    /// Node data.
    pub node: Value<CanvasNode>,
    /// Selection styling.
    pub selected: Value<bool>,
    /// Lock controls.
    pub read_only: Value<bool>,
    /// Report updated data.
    pub on_node_change: Option<Callback<CanvasNode>>,
    /// Ask the host to pick the source image.
    pub on_pick_image: Option<Callback<String>>,
    /// Ask the host to save output.
    pub on_save: Option<Callback<String>>,
}
impl Default for NodeCardProps {
    fn default() -> Self {
        Self {
            node: Value::Fixed(
                MEDIA_NODE_SPECS
                    .first()
                    .map_or_else(CanvasNode::default, |s| s.node("prompt", 0.0, 0.0)),
            ),
            selected: Value::Fixed(false),
            read_only: Value::Fixed(false),
            on_node_change: None,
            on_pick_image: None,
            on_save: None,
        }
    }
}
impl NodeCardProps {
    reactive!(node:CanvasNode,selected:bool,read_only:bool);
    handler!(on_node_change:CanvasNode,on_pick_image:String,on_save:String);
}
fn data_field(
    label: &'static str,
    key: &'static str,
    node: gui::Computed<CanvasNode>,
    change: Callback<(&'static str, crate::Json)>,
) -> Element {
    component(move || {
        let read = move || {
            node.with(|n| {
                n.data
                    .get(key)
                    .and_then(crate::Json::as_str)
                    .unwrap_or_default()
                    .to_owned()
            })
        };
        let field = TextField::new(gui::untrack(read));
        let key_change = change.clone();
        let _sync = gui::watch(read, move |text, _| {
            if field.text() != *text {
                field.set_text(text.clone());
            }
        });
        col(4.0)
            .child(text(label))
            .child(shadcn::textarea().field(field).named("node-card-text").map(move |el| {
                let change = key_change.clone();
                el.on_key_down(move |e| {
                    if e.key == Key::Named(NamedKey::Enter)
                        && e.modifiers.primary()
                        && field.edit.with_untracked(|e| e.preedit().is_none())
                    {
                        change.call((key, crate::Json::String(field.text())));
                        true
                    } else {
                        false
                    }
                })
            }))
            .child(action("node-card-apply-text", "Apply", move || {
                change.call((key, crate::Json::String(field.text())));
            }))
    })
    .into_element()
}
/// Render a stock card using typed node data.
pub fn node_card(props: NodeCardProps) -> Element {
    component(move || {
        let node = gui::Computed::new(move || read(&props.node));
        let read_only = props.read_only;
        let lock = read_only.clone();
        let change = Callback::new(move |(key, value): (&'static str, crate::Json)| {
            if read(&lock) {
                return;
            }
            let mut updated = node.get_untracked();
            if !updated.data.is_object() {
                updated.data = serde_json::json!({});
            }
            if let Some(data) = updated.data.as_object_mut() {
                data.insert(key.into(), value);
            }
            if let Some(f) = &props.on_node_change {
                f.call(updated);
            }
        });
        let c = crate::use_chatcn();
        card()
            .named("node-card")
            .border_color(move || {
                if read(&props.selected) {
                    c.get().accent
                } else {
                    c.get().border
                }
            })
            .child(text_bound(move || node.with(|n| n.label.clone())).font_weight(600))
            .child(text_bound(move || node.with(|n| n.status.label().into())).role(Role::Status))
            .child(show(
                move || node.with(|n| n.status == StudioStatus::Failed),
                move || text_bound(move || node.with(|n| n.error.clone().unwrap_or_default())).role(Role::Alert),
            ))
            .child(col(4.0).disabled(move || read(&read_only)).child(dynamic_view(
                move || node.with(|n| n.kind.clone()),
                move |kind| {
                    let edit_text = |label, key| data_field(label, key, node, change.clone());
                    let numeric =
                        |name: &'static str, key: &'static str, min: f32, max: f32, step: f32, default: f32| {
                            let change = change.clone();
                            range(
                                "node-card-number",
                                name,
                                min,
                                max,
                                step,
                                move || {
                                    node.with(|n| {
                                        n.data
                                            .get(key)
                                            .and_then(crate::Json::as_f64)
                                            .map(crate::observability::parts::narrow)
                                            .unwrap_or(default)
                                    })
                                },
                                move |v| {
                                    change.call((key, serde_json::json!(finite(v, min, max, default))));
                                },
                            )
                        };
                    match kind.as_str() {
                        "prompt" => col(4.0).child(edit_text("Prompt", "text")),
                        "image-input" => col(4.0)
                            .child(text_bound(move || {
                                node.with(|n| {
                                    n.data
                                        .get("name")
                                        .and_then(crate::Json::as_str)
                                        .unwrap_or("No image selected")
                                        .to_owned()
                                })
                            }))
                            .children(props.on_pick_image.clone().into_iter().map(|f| {
                                action("node-card-pick", "Choose image", move || {
                                    f.call(node.with_untracked(|n| n.id.clone()));
                                })
                            })),
                        "model" => col(4.0)
                            .child(edit_text("Model", "model"))
                            .child(numeric("Steps", "steps", 1.0, 100.0, 1.0, 28.0))
                            .child(numeric("Guidance", "guidance", 0.0, 30.0, 0.5, 7.0))
                            .child(numeric("Images", "count", 1.0, 8.0, 1.0, 1.0))
                            .child(action("node-card-random-seed", "Random seed", {
                                let change = change.clone();
                                move || {
                                    change.call(("seed", crate::Json::Null));
                                }
                            })),
                        "upscale" => {
                            row(4.0).children([2, 4].map(|factor| {
                                let change = change.clone();
                                button("node-card-factor", move || format!("{factor}×"))
                                    .aria_pressed(move || {
                                        checked(node.with(|n| {
                                            n.data.get("factor").and_then(crate::Json::as_i64) == Some(factor)
                                        }))
                                    })
                                    .on_click(move |_| {
                                        change.call(("factor", serde_json::json!(factor)));
                                    })
                            }))
                        }
                        "mask" => {
                            row(4.0).children(
                                [("Subject", "subject"), ("Background", "background"), ("Brush", "brush")].map(
                                    |(label, mode)| {
                                        let change = change.clone();
                                        action("node-card-mask-mode", label, move || {
                                            change.call(("mode", serde_json::json!(mode)));
                                        })
                                        .aria_pressed(move || {
                                            checked(node.with(|n| {
                                                n.data.get("mode").and_then(crate::Json::as_str) == Some(mode)
                                            }))
                                        })
                                    },
                                ),
                            )
                        }
                        "llm" => col(4.0)
                            .child(edit_text("Instruction", "instruction"))
                            .child(edit_text("Model", "model"))
                            .child(text_bound(move || {
                                node.with(|n| {
                                    n.data
                                        .get("output")
                                        .and_then(crate::Json::as_str)
                                        .unwrap_or_default()
                                        .to_owned()
                                })
                            })),
                        "output" => col(4.0)
                            .child(text_bound(move || {
                                node.with(|n| {
                                    format!(
                                        "{} images",
                                        n.data.get("images").and_then(crate::Json::as_array).map_or(0, Vec::len)
                                    )
                                })
                            }))
                            .children(props.on_save.clone().into_iter().map(|f| {
                                action("node-card-save", "Save output", move || {
                                    f.call(node.with_untracked(|n| n.id.clone()));
                                })
                            })),
                        _ => col(4.0).child(text("Unknown node type").role(Role::Alert)),
                    }
                },
            )))
    })
    .into_element()
}
/// The palette of nodes.
#[derive(Clone)]
#[non_exhaustive]
pub struct NodePaletteProps {
    /// Available node types.
    pub types: Value<Vec<MediaNodeSpec>>,
    /// Add the selected type.
    pub on_add: Option<Callback<MediaNodeSpec>>,
    /// Lock the palette.
    pub disabled: Value<bool>,
    /// Accessible title.
    pub label: Value<String>,
}
impl Default for NodePaletteProps {
    fn default() -> Self {
        Self {
            types: Value::Fixed(MEDIA_NODE_SPECS.to_vec()),
            on_add: None,
            disabled: Value::Fixed(false),
            label: Value::Fixed("Add node".into()),
        }
    }
}
impl NodePaletteProps {
    reactive!(types:Vec<MediaNodeSpec>,disabled:bool,label:String);
    handler!(on_add:MediaNodeSpec);
}
/// Render the keyboard-operable node palette.
pub fn node_palette(props: NodePaletteProps) -> Element {
    component(move || {
        card()
            .named("node-palette")
            .role(Role::Group)
            .aria_label(move || Some(read(&props.label)))
            .child(heading("Add node"))
            .disabled(move || read(&props.disabled))
            .child(each(
                move || read(&props.types),
                |t| t.id,
                move |item| {
                    let add = props.on_add.clone();
                    button("node-palette-entry", move || item.with_item(|t| t.title.to_owned()))
                        .aria_description(move || item.with_item(|t| t.description.to_owned()))
                        .on_click(move |_| {
                            if let Some(f) = &add {
                                f.call(item.item());
                            }
                        })
                },
            ))
    })
    .into_element()
}
