//! Compare decoded variants in a stable image frame.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{picture, size, tween};
use super::pixel_image::{EffectImageStatus, EffectRaster};
use super::threshold_reveal::{fade_seconds, photo};
use crate::observability::parts::{col, row};
use crate::theme::use_chatcn;
use gui::component::{each, show};
use gui::{Bind, FocusHandle, Live, NamedKey, Role, Signal, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use std::collections::BTreeMap;

/// One variant and its stable selection key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImageVariant {
    /// Stable producer id.
    pub id: String,
    /// Decoded variant.
    pub image: Option<EffectRaster>,
    /// Optional decoded thumbnail.
    pub thumbnail: Option<EffectRaster>,
    /// Accessible picture description.
    pub alt: String,
    /// Chip and toggle text.
    pub label: Option<String>,
    /// Secondary metadata.
    pub meta: Option<String>,
    /// Decode state if bytes have not arrived.
    pub status: EffectImageStatus,
}

/// Inputs to [variant_crossfade].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct VariantCrossfadeProps {
    /// variants.
    pub variants: Vec<ImageVariant>,
    /// value.
    pub value: Bind<Option<String>>,
    /// aspect ratio.
    pub aspect_ratio: f32,
    /// width.
    pub width: f32,
    /// show thumbnails.
    pub show_thumbnails: bool,
    /// show label.
    pub show_label: bool,
    /// duration ms.
    pub duration_ms: u16,
    /// error text.
    pub error_text: String,
    /// rtl.
    pub rtl: bool,
}

impl Default for VariantCrossfadeProps {
    fn default() -> Self {
        Self {
            variants: Default::default(),
            value: Default::default(),
            aspect_ratio: 1.0,
            width: 340.0,
            show_thumbnails: true,
            show_label: true,
            duration_ms: 200,
            error_text: "Could not load this variant.".into(),
            rtl: Default::default(),
        }
    }
}

impl VariantCrossfadeProps {
    /// Set variants.
    #[must_use]
    pub fn variants(mut self, value: Vec<ImageVariant>) -> Self {
        self.variants = value;
        self
    }

    /// Set value.
    #[must_use]
    pub fn value(mut self, value: Bind<Option<String>>) -> Self {
        self.value = value;
        self
    }

    /// Set aspect ratio.
    #[must_use]
    pub fn aspect_ratio(mut self, value: f32) -> Self {
        self.aspect_ratio = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set show thumbnails.
    #[must_use]
    pub fn show_thumbnails(mut self, value: bool) -> Self {
        self.show_thumbnails = value;
        self
    }

    /// Set show label.
    #[must_use]
    pub fn show_label(mut self, value: bool) -> Self {
        self.show_label = value;
        self
    }

    /// Set duration ms.
    #[must_use]
    pub fn duration_ms(mut self, value: u16) -> Self {
        self.duration_ms = value;
        self
    }

    /// Set error text.
    #[must_use]
    pub fn error_text(mut self, value: String) -> Self {
        self.error_text = value;
        self
    }

    /// Set rtl.
    #[must_use]
    pub fn rtl(mut self, value: bool) -> Self {
        self.rtl = value;
        self
    }
}

/// Compare decoded variants in a stable image frame.
pub fn variant_crossfade<M>(props: impl IntoValue<VariantCrossfadeProps, M>) -> Element {
    let props: Value<VariantCrossfadeProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let selection = once::use_model(data.with_untracked(|p| p.value.clone()));
        let w = move || size(data.with(|p| p.width), 340.0);
        let h = move || w() / size(data.with(|p| p.aspect_ratio), 1.0);
        let selected = Computed::new(move || {
            data.with(|p| {
                let id = selection.get().flatten();
                p.variants
                    .iter()
                    .find(|v| Some(&v.id) == id.as_ref())
                    .or_else(|| p.variants.first())
                    .cloned()
            })
        });
        let shown = Signal::new(None::<ImageVariant>);
        let previous = Signal::new(None::<EffectRaster>);
        let epoch = Signal::new(0_u64);
        let instant = Signal::new(false);
        let handles = Signal::new(BTreeMap::<String, FocusHandle>::new());
        let frame_ref = gui::access::NodeRef::new();
        gui::watch(
            move || data.with(|p| p.variants.iter().map(|v| v.id.clone()).collect::<Vec<_>>()),
            move |ids, _| {
                handles.update(|map| map.retain(|id, _| ids.contains(id)));
            },
        );
        let phase = tween(
            move || epoch.get(),
            move || fade_seconds(f32::from(data.with(|p| p.duration_ms)) / 1_000.0),
            false,
        );
        let select = move |id: String, keyboard: bool| {
            if data.with_untracked(|p| p.variants.iter().any(|v| v.id == id)) {
                instant.set(keyboard);
                selection.set(Some(id));
            }
        };
        let ready = move || selected.with(|v| v.as_ref().filter(|v| v.image.is_some()).cloned());
        gui::component::on_mounted(move || shown.set(gui::untrack(ready)));
        gui::watch(ready, move |next, _| {
            if let Some(next) = next {
                let keyboard = instant.get_untracked();
                instant.set(false);
                if keyboard {
                    previous.set(None);
                } else {
                    previous.set(shown.with_untracked(|v| v.as_ref().and_then(|v| v.image.clone())));
                    epoch.update(|e| *e = e.saturating_add(1));
                }
                shown.set(Some(next.clone()));
            }
        });
        gui::watch(
            move || phase() >= 1.0,
            move |done, _| {
                if *done {
                    previous.set(None);
                }
            },
        );
        let alt = move || {
            shown
                .with(|v| v.as_ref().map(|v| v.alt.clone()))
                .unwrap_or_else(|| selected.with(|v| v.as_ref().map(|v| v.alt.clone()).unwrap_or_default()))
        };
        let keys = move |event: &gui::KeyEvent| {
            let Some(ch) = event
                .text
                .as_ref()
                .and_then(|s| s.chars().next())
                .and_then(|k| k.to_digit(10))
            else {
                return false;
            };
            if !(1..=9).contains(&ch) {
                return false;
            }
            let index = usize::try_from(ch.saturating_sub(1)).unwrap_or(0);
            if let Some(id) = data.with_untracked(|p| p.variants.get(index).map(|v| v.id.clone())) {
                select(id, true);
                true
            } else {
                false
            }
        };
        col(7.0)
            .named("variant-crossfade")
            .width(w)
            .on_key_down(keys)
            .child(
                picture("variant-crossfade-frame", alt)
                    .node_ref(Some(frame_ref))
                    .width(w)
                    .height(h)
                    .overflow(Overflow::Hidden)
                    .background(move || c.get().inset)
                    .aria_busy(move || {
                        selected.with(|v| {
                            v.as_ref()
                                .is_some_and(|v| v.image.is_none() && v.status != EffectImageStatus::Error)
                        })
                    })
                    .child(photo(move || previous.get(), w, h, || 1.0))
                    .child(div().position(Position::Absolute).left(0.0).top(0.0).child(photo(
                        move || shown.with(|v| v.as_ref().and_then(|v| v.image.clone())),
                        w,
                        h,
                        move || if previous.with(Option::is_some) { phase() } else { 1.0 },
                    )))
                    .child(show(
                        move || data.with(|p| p.show_label),
                        move || {
                            div()
                                .position(Position::Absolute)
                                .left(8.0)
                                .bottom(8.0)
                                .padding(4.0)
                                .background(move || c.get().card)
                                .child(text_bound(move || {
                                    shown.with(|v| {
                                        let Some(v) = v else { return String::new() };
                                        [v.label.clone(), v.meta.clone()]
                                            .into_iter()
                                            .flatten()
                                            .collect::<Vec<_>>()
                                            .join(" · ")
                                    })
                                }))
                        },
                    ))
                    .child(show(
                        move || selected.with(|v| v.as_ref().is_some_and(|v| v.status == EffectImageStatus::Error)),
                        move || {
                            div()
                                .position(Position::Absolute)
                                .top(8.0)
                                .left(8.0)
                                .role(Role::Alert)
                                .child(text_bound(move || data.with(|p| p.error_text.clone())))
                        },
                    )),
            )
            .child(show(
                move || data.with(|p| p.show_thumbnails),
                move || {
                    row(6.0)
                        .flex_wrap(true)
                        .role(Role::Group)
                        .aria_label(Some("Variants".into()))
                        .child(each(
                            move || data.with(|p| p.variants.iter().map(|v| v.id.clone()).collect::<Vec<_>>()),
                            String::clone,
                            move |item| {
                                let focus = FocusHandle::new();
                                gui::component::on_mounted(move || {
                                    handles.update(|r| {
                                        r.insert(item.key(), focus);
                                    })
                                });
                                let variant = Computed::new(move || {
                                    data.with(|p| p.variants.iter().find(|v| v.id == item.key()).cloned())
                                });
                                let picked = move || selected.with(|v| v.as_ref().is_some_and(|v| v.id == item.key()));
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("variant-crossfade-thumbnail")
                                    .track_focus(focus)
                                    .controls(frame_ref)
                                    .aria_selected(move || Some(picked()))
                                    .aria_label(move || {
                                        Some(variant.with(|v| v.as_ref().and_then(|v| v.label.clone())).map_or_else(
                                            || {
                                                format!(
                                                    "Variant {}, key {}",
                                                    item.index().saturating_add(1),
                                                    item.index().saturating_add(1)
                                                )
                                            },
                                            |label| format!("{label}, key {}", item.index().saturating_add(1)),
                                        ))
                                    })
                                    .child(photo(
                                        move || {
                                            variant.with(|v| {
                                                v.as_ref().and_then(|v| v.thumbnail.clone().or_else(|| v.image.clone()))
                                            })
                                        },
                                        || 36.0,
                                        || 26.0,
                                        || 1.0,
                                    ))
                                    .child(text_bound(move || {
                                        if variant
                                            .with(|v| v.as_ref().is_some_and(|v| v.status == EffectImageStatus::Error))
                                        {
                                            "Unavailable".into()
                                        } else {
                                            item.index().saturating_add(1).to_string()
                                        }
                                    }))
                                    .on_click(move |_| select(item.key(), false))
                                    .on_key_down(move |event| {
                                        if event.is(NamedKey::Enter) || event.is(NamedKey::Space) {
                                            select(item.key(), true);
                                            return true;
                                        }
                                        let left = event.is(NamedKey::ArrowLeft);
                                        if !left && !event.is(NamedKey::ArrowRight) {
                                            return false;
                                        }
                                        let reverse = left != data.with_untracked(|p| p.rtl);
                                        let id = item.key();
                                        let next = data.with_untracked(|p| {
                                            let index = p.variants.iter().position(|v| v.id == id)?;
                                            let next = if reverse {
                                                index.checked_sub(1).unwrap_or(p.variants.len().saturating_sub(1))
                                            } else {
                                                index.saturating_add(1).checked_rem(p.variants.len()).unwrap_or(0)
                                            };
                                            p.variants.get(next).map(|v| v.id.clone())
                                        });
                                        if let Some(id) = next
                                            && let Some(focus) = handles.with_untracked(|r| r.get(&id).copied())
                                        {
                                            focus.focus();
                                        }
                                        true
                                    })
                            },
                        ))
                },
            ))
            .child(div().aria_live(Live::Polite).child(text_bound(move || {
                shown.with(|v| {
                    v.as_ref().map_or_else(String::new, |v| {
                        data.with(|p| {
                            let i = p
                                .variants
                                .iter()
                                .position(|candidate| candidate.id == v.id)
                                .unwrap_or(0)
                                .saturating_add(1);
                            format!(
                                "{} of {}",
                                v.label.clone().unwrap_or_else(|| format!("Variant {i}")),
                                p.variants.len()
                            )
                        })
                    })
                })
            })))
    })
    .into_element()
}
