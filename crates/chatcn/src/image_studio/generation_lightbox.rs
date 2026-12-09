//! Inspect one generation, compare siblings, and return focus to the feed.

use super::generation_metadata::{GenerationMetadataProps, ImageParameters, generation_metadata};
use super::generation_parts::{StudioImage, modal};
use super::studio_parts::{action, arrow, button, character, checked, col, finite, picture, picture_height, row};
use super::studio_parts::{binding, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Element};
use gui::{Computed, DragPhase, FocusHandle, Role, Signal, text_bound};

/// Configuration for generation lightbox.
#[non_exhaustive]
#[derive(Clone)]
pub struct GenerationLightboxProps {
    /// Viewer open state.
    pub open: Bind<bool>,
    /// Image navigation order.
    pub images: Value<Vec<StudioImage>>,
    /// Current image index.
    pub index: Bind<usize>,
    /// Fallback prompt.
    pub prompt: Value<String>,
    /// Comparison candidates.
    pub siblings: Value<Option<Vec<StudioImage>>>,
    /// Viewer controls.
    pub actions: Option<Element>,
    /// Thumbnail to focus on close.
    pub return_focus: Option<FocusHandle>,
    /// Start with metadata visible.
    pub default_panel_open: bool,
    /// Start with comparison active.
    pub default_compare: bool,
    /// Initial comparison sibling.
    pub default_compare_id: Option<String>,
    /// Mirror horizontal shortcuts.
    pub rtl: Value<bool>,
    /// Viewer accessible name.
    pub label: Value<String>,
    /// Optional opener.
    pub trigger: Option<gui::Div>,
}

impl Default for GenerationLightboxProps {
    fn default() -> Self {
        Self {
            open: Bind::default_value(false),
            images: Value::Fixed(Vec::new()),
            index: Bind::default_value(0),
            prompt: Value::Fixed(String::new()),
            siblings: Value::Fixed(None),
            actions: None,
            return_focus: None,
            default_panel_open: true,
            default_compare: false,
            default_compare_id: None,
            rtl: Value::Fixed(false),
            label: Value::Fixed("Image viewer".into()),
            trigger: None,
        }
    }
}

impl GenerationLightboxProps {
    setters!(actions: Option<Element>, return_focus: Option<FocusHandle>, default_panel_open: bool, default_compare: bool, default_compare_id: Option<String>, trigger: Option<gui::Div>);
    reactive!(images: Vec<StudioImage>, prompt: String, siblings: Option<Vec<StudioImage>>, rtl: bool, label: String);
    binding!(open, bool, open_model, default_open, on_open_change);
    binding!(index, usize, index_model, default_index, on_index_change);
}

/// Inspect one generation, compare siblings, and return focus to the feed.
pub fn generation_lightbox(props: GenerationLightboxProps) -> Element {
    component(move || {
        let open = use_model(props.open);
        let index = use_model(props.index);
        let all = Computed::new(move || read(&props.images));
        let candidates = Computed::new(move || read(&props.siblings).unwrap_or_else(|| all.get()));
        let current = Computed::new(move || {
            all.with(|all| {
                all.get(index.get().unwrap_or_default().min(all.len().saturating_sub(1)))
                    .cloned()
            })
        });
        let panel = Signal::new(props.default_panel_open);
        let compare = Signal::new(props.default_compare);
        let other = Signal::new(props.default_compare_id);
        let zoom = Signal::new(1.0_f32);
        let pan = Signal::new((0.0_f32, 0.0_f32));
        let origin = Signal::new(None::<(f32, f32, f32, f32)>);
        let stage = FocusHandle::new();
        let fallback = Computed::new(move || read(&props.prompt));
        let title = move || {
            current
                .with(|i| {
                    i.as_ref()
                        .and_then(|i| i.parameters.as_ref().map(|p| p.prompt.clone()))
                        .filter(|p| !p.is_empty())
                })
                .unwrap_or_else(|| fallback.get())
        };
        let go = move |forward: bool| {
            let len = all.with(Vec::len);
            if len == 0 {
                return;
            }
            let at = index.get_untracked().unwrap_or_default().min(len.saturating_sub(1));
            let next = if forward {
                at.saturating_add(1).checked_rem(len).unwrap_or(0)
            } else {
                at.checked_sub(1).unwrap_or(len.saturating_sub(1))
            };
            index.set(next);
        };
        let close_focus = props.return_focus;
        let _focus = gui::watch(
            move || open.get().unwrap_or_default(),
            move |on, _| {
                if *on {
                    stage.focus();
                } else if let Some(focus) = close_focus {
                    focus.focus();
                }
            },
        );
        gui::on_mounted(move || {
            if open.get_untracked().unwrap_or_default() {
                stage.focus();
            }
        });
        let _reset = gui::watch(
            move || current.with(|i| i.as_ref().map(|i| i.id.clone())),
            move |_, _| {
                zoom.set(1.0);
                pan.set((0.0, 0.0));
            },
        );
        let key_rtl = props.rtl;
        let change_zoom = move |n: f32| {
            zoom.set(finite(n, 1.0, 5.0, 1.0));
            if n <= 1.0 {
                pan.set((0.0, 0.0));
            }
        };
        let c = crate::use_chatcn();
        let frame = shadcn::dialog(
            text_bound(move || {
                let title = title();
                if title.is_empty() { read(&props.label) } else { title }
            }),
            move |p| {
                p.named("generation-lightbox-dialog").max_width(840.0).child(
                    col(8.0)
                        .padding(12.0)
                        .child(
                            row(5.0)
                                .child(action("generation-lightbox-prev", "Previous", move || go(false)))
                                .child(action("generation-lightbox-next", "Next", move || go(true)))
                                .child(action("generation-lightbox-zoom", "Zoom in", move || {
                                    change_zoom(zoom.get_untracked() + 0.5)
                                }))
                                .child(action("generation-lightbox-fit", "Fit", move || change_zoom(1.0)))
                                .child(
                                    action("generation-lightbox-compare", "Compare", move || {
                                        compare.set(!compare.get_untracked())
                                    })
                                    .aria_pressed(move || checked(compare.get())),
                                )
                                .child(
                                    action("generation-lightbox-details", "Details", move || {
                                        panel.set(!panel.get_untracked())
                                    })
                                    .aria_pressed(move || checked(panel.get())),
                                ),
                        )
                        .child(
                            text_bound(move || {
                                let n = all.with(Vec::len);
                                if n == 0 {
                                    "No images".into()
                                } else {
                                    format!(
                                        "Image {} of {n}",
                                        index
                                            .get()
                                            .unwrap_or_default()
                                            .min(n.saturating_sub(1))
                                            .saturating_add(1)
                                    )
                                }
                            })
                            .role(Role::Status),
                        )
                        .child(
                            row(10.0)
                                .child(
                                    col(0.0)
                                        .named("generation-lightbox-image")
                                        .height(284.0)
                                        .flex_grow(1.0)
                                        .position(Position::Relative)
                                        .overflow(Overflow::Hidden)
                                        .focusable()
                                        .track_focus(stage)
                                        .aria_label("Image controls")
                                        .on_key_down(move |e| {
                                            if character(e, "+") {
                                                change_zoom(zoom.get_untracked() + 0.5);
                                                return true;
                                            }
                                            if character(e, "-") {
                                                change_zoom(zoom.get_untracked() - 0.5);
                                                return true;
                                            }
                                            if character(e, "0") {
                                                change_zoom(1.0);
                                                return true;
                                            }
                                            if character(e, "c") && !e.repeat {
                                                compare.set(!compare.get_untracked());
                                                return true;
                                            }
                                            if let Some((x, y)) = arrow(e) {
                                                let x = if read(&key_rtl) { -x } else { x };
                                                if zoom.get_untracked() > 1.0 {
                                                    let speed = if e.modifiers.shift { 48.0 } else { 12.0 };
                                                    pan.update(|p| {
                                                        p.0 += x * speed;
                                                        p.1 += y * speed;
                                                    });
                                                    true
                                                } else if x != 0.0 {
                                                    go(x > 0.0);
                                                    true
                                                } else {
                                                    false
                                                }
                                            } else {
                                                false
                                            }
                                        })
                                        .on_drag(move |e| match e.phase {
                                            DragPhase::Start if zoom.get_untracked() > 1.0 => {
                                                let (x, y) = pan.get_untracked();
                                                origin.set(Some((e.x, e.y, x, y)));
                                            }
                                            DragPhase::Move | DragPhase::End => {
                                                if let Some((sx, sy, x, y)) = origin.get_untracked() {
                                                    pan.set((x + e.x - sx, y + e.y - sy));
                                                }
                                                if e.phase == DragPhase::End {
                                                    origin.set(None);
                                                }
                                            }
                                            _ => origin.set(None),
                                        })
                                        .child(
                                            col(0.0)
                                                .position(Position::Absolute)
                                                .width(move || pct(100.0 * zoom.get()))
                                                .left(move || pan.get().0)
                                                .top(move || pan.get().1)
                                                .child(picture_height(
                                                    move || current.with(|i| i.as_ref().and_then(StudioImage::preview)),
                                                    move || {
                                                        current.with(|i| {
                                                            i.as_ref().map(|i| i.alt.clone()).unwrap_or_default()
                                                        })
                                                    },
                                                    move || 284.0 * zoom.get(),
                                                )),
                                        ),
                                )
                                .child(show(
                                    move || compare.get(),
                                    move || {
                                        col(0.0).flex_grow(1.0).child(picture(
                                            move || {
                                                candidates.with(|images| {
                                                    let id = other.get();
                                                    let chosen = current.with(|i| i.as_ref().map(|i| i.id.clone()));
                                                    images
                                                        .iter()
                                                        .find(|i| {
                                                            Some(&i.id) == id.as_ref() && Some(&i.id) != chosen.as_ref()
                                                        })
                                                        .or_else(|| {
                                                            images.iter().find(|i| Some(&i.id) != chosen.as_ref())
                                                        })
                                                        .and_then(StudioImage::preview)
                                                })
                                            },
                                            || "Comparison image".into(),
                                            284.0,
                                        ))
                                    },
                                ))
                                .child(show(
                                    move || panel.get(),
                                    move || {
                                        col(6.0).width(220.0).children(props.actions.clone()).child(
                                            generation_metadata(GenerationMetadataProps::default().parameters(
                                                move || {
                                                    current
                                                        .with(|image| {
                                                            image.as_ref().and_then(|image| image.parameters.clone())
                                                        })
                                                        .unwrap_or_else(|| ImageParameters {
                                                            prompt: fallback.get(),
                                                            ..Default::default()
                                                        })
                                                },
                                            )),
                                        )
                                    },
                                )),
                        )
                        .child(
                            col(5.0)
                                .role(Role::ListBox)
                                .aria_label("Siblings")
                                .max_height(100.0)
                                .overflow(Overflow::Scroll)
                                .child(each(
                                    move || candidates.with(|items| items.iter().map(|i| i.id.clone()).collect()),
                                    Clone::clone,
                                    move |item| {
                                        let id = item.key();
                                        let clicking = id.clone();
                                        button("generation-lightbox-sibling", move || {
                                            candidates.with(|is| {
                                                is.iter()
                                                    .find(|i| i.id == id)
                                                    .map(|i| i.alt.clone())
                                                    .unwrap_or_default()
                                            })
                                        })
                                        .role(Role::ListBoxOption)
                                        .aria_selected(move || {
                                            Some(
                                                other.get().as_ref() == Some(&item.key())
                                                    || current.with(|i| i.as_ref().is_some_and(|i| i.id == item.key())),
                                            )
                                        })
                                        .background(move || {
                                            (other.get().as_ref() == Some(&item.key())).then(|| c.get().fill_active)
                                        })
                                        .on_click(move |_| {
                                            if compare.get_untracked() {
                                                other.set(Some(clicking.clone()));
                                            } else if let Some(at) =
                                                all.with_untracked(|a| a.iter().position(|i| i.id == clicking))
                                            {
                                                index.set(at);
                                            }
                                        })
                                    },
                                )),
                        ),
                )
            },
        );
        let frame = if let Some(trigger) = props.trigger {
            frame.trigger(trigger)
        } else {
            frame
        };
        modal(frame, open)
    })
    .into_element()
}
