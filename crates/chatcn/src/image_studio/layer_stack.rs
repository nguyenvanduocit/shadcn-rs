//! Arrange, hide and regenerate layers of a composition.

use super::studio_parts::{PictureKey, StudioStatus, action, button, card, checked, col, finite, heading, row, window};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::dynamic_view;
use gui::component::once::{component, use_model};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, DragPhase, Key, ListState, NamedKey, Role, Signal, text_bound};

/// Editable layer metadata.
#[derive(Clone, Debug, PartialEq)]
pub struct StudioLayer {
    /// Stable id.
    pub id: String,
    /// Layer name.
    pub name: String,
    /// Optional layer kind.
    pub kind: String,
    /// Decoded layer pixels.
    pub content: Option<gui::ImageSource>,
    /// Whether the layer is composited.
    pub visible: bool,
    /// Generation state.
    pub status: StudioStatus,
    /// Failure reason.
    pub error: Option<String>,
    /// Generation prompt.
    pub prompt: String,
    /// Prevent moves and regeneration.
    pub locked: bool,
}
impl Default for StudioLayer {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            kind: String::new(),
            content: None,
            visible: true,
            status: StudioStatus::Ready,
            error: None,
            prompt: String::new(),
            locked: false,
        }
    }
}
/// Configuration for layer stack.
#[non_exhaustive]
#[derive(Clone)]
pub struct LayerStackProps {
    /// Layers in top-first order.
    pub layers: Value<Vec<StudioLayer>>,
    /// Report the complete order.
    pub on_reorder: Option<Callback<Vec<String>>>,
    /// Toggle an individual layer.
    pub on_visibility_change: Option<Callback<(String, bool)>>,
    /// Regenerate with an edited prompt.
    pub on_regenerate: Option<Callback<(String, String)>>,
    /// Active layer id.
    pub selected: Bind<String>,
    /// Canvas aspect ratio.
    pub aspect: Value<f32>,
    /// Lock editing.
    pub disabled: Value<bool>,
}

impl Default for LayerStackProps {
    fn default() -> Self {
        Self {
            layers: Value::Fixed(Vec::new()),
            on_reorder: None,
            on_visibility_change: None,
            on_regenerate: None,
            selected: Bind::default_value(String::new()),
            aspect: Value::Fixed(0.6666667),
            disabled: Value::Fixed(false),
        }
    }
}

impl LayerStackProps {
    reactive!(layers: Vec<StudioLayer>, aspect: f32, disabled: bool);
    handler!(on_reorder: Vec<String>, on_visibility_change: (String,bool), on_regenerate: (String,String));
    binding!(selected, String, selected_model, default_selected, on_selected_change);
}

/// Arrange, hide and regenerate layers of a composition.
pub fn layer_stack(props: LayerStackProps) -> Element {
    component(move || {
        let selected = use_model(props.selected);
        let layers = Computed::new(move || read(&props.layers));
        let disabled = props.disabled;
        let lock = disabled.clone();
        let edit_disabled = disabled.clone();
        let reorder = props.on_reorder;
        let can_move = reorder.is_some();
        let said = Signal::new(String::new());
        let move_layer = Callback::new(move |(id, steps): (String, i32)| {
            if read(&lock) || steps == 0 {
                return;
            }
            let all = layers.with_untracked(Clone::clone);
            let Some(i) = all.iter().position(|l| l.id == id && !l.locked) else {
                return;
            };
            let count = steps.unsigned_abs();
            let delta = usize::try_from(count).unwrap_or(usize::MAX);
            let target = if steps < 0 {
                i.saturating_sub(delta)
            } else {
                i.saturating_add(delta).min(all.len().saturating_sub(1))
            };
            if i == target
                || all
                    .get(i.min(target)..=i.max(target))
                    .is_some_and(|rows| rows.iter().any(|l| l.locked))
            {
                return;
            }
            if let Some(f) = &reorder {
                let mut ids: Vec<_> = all.iter().map(|l| l.id.clone()).collect();
                let moved = ids.remove(i);
                ids.insert(target, moved);
                let label = all.get(i).map(|l| l.name.as_str()).unwrap_or_default();
                said.set(format!(
                    "{label} moved to position {} of {}",
                    target.saturating_add(1),
                    ids.len()
                ));
                f.call(ids);
            }
        });
        let list = ListState::new(48.0);
        list.fit_rows(Some(360.0));
        let drag_y = Signal::new(None::<f32>);
        let selected_layer = Computed::new(move || {
            let id = selected.get().unwrap_or_default();
            layers.with(|all| all.iter().find(|l| l.id == id).cloned())
        });
        let images = Computed::new(move || {
            layers.with(|all| {
                all.iter()
                    .rev()
                    .filter(|l| l.visible)
                    .filter_map(|l| l.content.clone())
                    .collect::<Vec<_>>()
            })
        });
        let aspect = props.aspect;
        card()
            .named("layer-stack")
            .child(heading("Layers"))
            .child(
                row(12.0)
                    .child(
                        gui::div()
                            .named("layer-stack-preview")
                            .position(Position::Relative)
                            .height(224.0)
                            .width(move || 224.0 * finite(read(&aspect), 0.2, 2.0, 0.6666667))
                            .overflow(Overflow::Hidden)
                            .child(gui::component::dynamic_view(
                                move || images.get().into_iter().map(PictureKey).collect::<Vec<_>>(),
                                |all| {
                                    gui::div()
                                        .position(Position::Absolute)
                                        .width(pct(100.0))
                                        .height(pct(100.0))
                                        .children(all.iter().map(|image| {
                                            gui::image(image.0.clone())
                                                .position(Position::Absolute)
                                                .width(pct(100.0))
                                                .height(pct(100.0))
                                        }))
                                },
                            )),
                    )
                    .child(
                        col(4.0)
                            .flex_grow(1.0)
                            .role(Role::ListBox)
                            .aria_label("Layers")
                            .child(window(
                                &list,
                                layers,
                                |l| &l.id,
                                move |layer| {
                                    let locked = disabled.clone();
                                    let vis = props.on_visibility_change.clone();
                                    let reorder = move_layer.clone();
                                    let drag = reorder.clone();
                                    let active =
                                        move || selected.with(|id| layer.with(|l| &l.id == id)).unwrap_or_default();
                                    let c = crate::use_chatcn();
                                    row(4.0)
                                        .role(Role::ListBoxOption)
                                        .aria_selected(move || Some(active()))
                                        .background(move || active().then(|| c.get().fill_active))
                                        .child(
                                            button("layer-stack-grip", || "↕".into())
                                                .aria_label(move || Some(layer.with(|l| format!("Reorder {}", l.name))))
                                                .disabled(move || {
                                                    !can_move || read(&locked) || layer.with(|l| l.locked)
                                                })
                                                .on_key_down(move |e| {
                                                    let delta = match e.key {
                                                        Key::Named(NamedKey::ArrowUp) => -1,
                                                        Key::Named(NamedKey::ArrowDown) => 1,
                                                        _ => return false,
                                                    };
                                                    reorder.call((layer.with_untracked(|l| l.id.clone()), delta));
                                                    true
                                                })
                                                .on_drag(move |e| match e.phase {
                                                    DragPhase::Start => drag_y.set(Some(e.y)),
                                                    DragPhase::End => {
                                                        if let Some(y) = drag_y.get_untracked() {
                                                            let distance = e.y - y;
                                                            let steps = if distance.abs() < 20.0 {
                                                                0
                                                            } else if distance > 0.0 {
                                                                1
                                                            } else {
                                                                -1
                                                            };
                                                            drag.call((layer.with_untracked(|l| l.id.clone()), steps));
                                                        }
                                                        drag_y.set(None);
                                                    }
                                                    DragPhase::Cancel => drag_y.set(None),
                                                    DragPhase::Move => {}
                                                }),
                                        )
                                        .child(
                                            button("layer-stack-select", move || {
                                                layer.with(|l| format!("{} · {}", l.name, l.status.label()))
                                            })
                                            .flex_grow(1.0)
                                            .on_click(move |_| selected.set(layer.with_untracked(|l| l.id.clone()))),
                                        )
                                        .children(vis.into_iter().map(|f| {
                                            let disabled = disabled.clone();
                                            button("layer-stack-visibility", move || {
                                                layer.with(|l| {
                                                    format!("{} {}", if l.visible { "Hide" } else { "Show" }, l.name)
                                                })
                                            })
                                            .aria_pressed(move || checked(layer.with(|l| l.visible)))
                                            .disabled(move || read(&disabled))
                                            .on_click(move |_| {
                                                f.call(layer.with_untracked(|l| (l.id.clone(), !l.visible)));
                                            })
                                        }))
                                },
                            )),
                    ),
            )
            .child(dynamic_view(
                move || selected_layer.with(|l| l.as_ref().map(|l| l.id.clone())),
                move |id| {
                    let regenerate = props.on_regenerate.clone();
                    if id.is_none() || regenerate.is_none() {
                        return col(0.0).into_element();
                    }
                    let locked = edit_disabled.clone();
                    component(move || {
                        let field = gui::TextField::new(gui::untrack(|| {
                            selected_layer.with(|l| l.as_ref().map(|l| l.prompt.clone()).unwrap_or_default())
                        }));
                        let sent = Signal::new(None::<(String, String)>);
                        let _reset = gui::watch(
                            move || selected_layer.get(),
                            move |now, past| {
                                sent.set(None);
                                if let (Some(now), Some(past)) = (now, past) {
                                    if now.id == past.id && now.prompt != past.prompt && field.text() == past.prompt {
                                        field.set_text(now.prompt.clone());
                                    }
                                }
                            },
                        );
                        let run = move || {
                            if read(&locked) || field.edit.with_untracked(|e| e.preedit().is_some()) {
                                return;
                            }
                            if let (Some(l), Some(f)) = (selected_layer.get_untracked(), &regenerate) {
                                let prompt = field.text();
                                let request = (l.id, prompt);
                                if l.locked
                                    || l.status == StudioStatus::Running
                                    || sent.get_untracked().as_ref() == Some(&request)
                                {
                                    return;
                                }
                                sent.set(Some(request.clone()));
                                f.call(request);
                            }
                        };
                        let key = run.clone();
                        col(4.0)
                            .on_key_down(move |e| {
                                if e.key == Key::Named(NamedKey::Enter) && e.modifiers.primary() {
                                    key();
                                    true
                                } else {
                                    false
                                }
                            })
                            .child(
                                text_bound(move || {
                                    selected_layer
                                        .with(|l| l.as_ref().and_then(|l| l.error.clone()).unwrap_or_default())
                                })
                                .role(Role::Alert),
                            )
                            .child(shadcn::input().field(field).named("layer-stack-prompt"))
                            .child(action("layer-stack-regenerate", "Regenerate layer", run))
                    })
                    .into_element()
                },
            ))
            .child(crate::conversation::parts::announcer("layer-stack-live", move || {
                said.get()
            }))
    })
    .into_element()
}
