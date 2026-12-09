//! Open a tiled gallery in a keyboard-operated lightbox.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{picture, size, tween};
use super::pixel_image::EffectRaster;
use super::threshold_reveal::photo;
use crate::observability::parts::{col, row};
use crate::theme::use_chatcn;
use gui::component::each;
use gui::list::{ListState, virtual_each};
use gui::{Bind, FocusHandle, Model, NamedKey, Role, Signal, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, dialog};
use std::collections::BTreeMap;

/// A lightbox item with a stable id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GalleryEffectItem {
    /// Stable image id.
    pub id: String,
    /// Full decoded image.
    pub image: Option<EffectRaster>,
    /// Optional decoded thumbnail.
    pub thumb: Option<EffectRaster>,
    /// Accessible image description.
    pub alt: String,
    /// Optional caption in the lightbox.
    pub caption: String,
    /// Intrinsic width supplied before decode.
    pub width: Option<u32>,
    /// Intrinsic height supplied before decode.
    pub height: Option<u32>,
}
impl GalleryEffectItem {
    fn aspect(&self) -> f32 {
        self.width
            .zip(self.height)
            .filter(|(w, h)| *w > 0 && *h > 0)
            .map_or_else(
                || self.image.as_ref().map_or(1.0, EffectRaster::aspect),
                |(w, h)| super::line_draw_reveal::count_float(w) / super::line_draw_reveal::count_float(h),
            )
    }
}
/// Layout transition path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GalleryTransition {
    /// Use measured tile and lightbox boxes when available.
    #[default]
    Auto,
    /// Request the shared image path; gui uses its measured FLIP equivalent.
    Shared,
    /// Use measured transforms.
    Flip,
    /// Opacity only.
    Fade,
}

/// Inputs to [gallery_view_transition].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct GalleryViewTransitionProps {
    /// items.
    pub items: Vec<GalleryEffectItem>,
    /// open item.
    pub open_item: Bind<Option<String>>,
    /// columns.
    pub columns: u16,
    /// tile aspect.
    pub tile_aspect: f32,
    /// transition.
    pub transition: GalleryTransition,
    /// label.
    pub label: String,
    /// width.
    pub width: f32,
    /// rtl.
    pub rtl: bool,
}

impl Default for GalleryViewTransitionProps {
    fn default() -> Self {
        Self {
            items: Default::default(),
            open_item: Default::default(),
            columns: 3,
            tile_aspect: 1.0,
            transition: Default::default(),
            label: "Gallery".into(),
            width: 540.0,
            rtl: Default::default(),
        }
    }
}

impl GalleryViewTransitionProps {
    /// Set items.
    #[must_use]
    pub fn items(mut self, value: Vec<GalleryEffectItem>) -> Self {
        self.items = value;
        self
    }

    /// Set open item.
    #[must_use]
    pub fn open_item(mut self, value: Bind<Option<String>>) -> Self {
        self.open_item = value;
        self
    }

    /// Set columns.
    #[must_use]
    pub fn columns(mut self, value: u16) -> Self {
        self.columns = value;
        self
    }

    /// Set tile aspect.
    #[must_use]
    pub fn tile_aspect(mut self, value: f32) -> Self {
        self.tile_aspect = value;
        self
    }

    /// Set transition.
    #[must_use]
    pub fn transition(mut self, value: GalleryTransition) -> Self {
        self.transition = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set rtl.
    #[must_use]
    pub fn rtl(mut self, value: bool) -> Self {
        self.rtl = value;
        self
    }
}

/// Open a tiled gallery in a keyboard-operated lightbox.
pub fn gallery_view_transition<M>(props: impl IntoValue<GalleryViewTransitionProps, M>) -> Element {
    let props: Value<GalleryViewTransitionProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let selected = once::use_model(data.with_untracked(|p| p.open_item.clone()));
        let modal = Signal::new(false);
        let opener = Signal::new(None::<String>);
        let start = Signal::new(None::<gui::Bounds>);
        let end = Signal::new(None::<gui::Bounds>);
        let keyboard = Signal::new(false);
        let generation = Signal::new(0_u64);
        let handles = Signal::new(BTreeMap::<String, FocusHandle>::new());
        let chosen = Computed::new(move || {
            let id = selected.get().flatten();
            data.with(|p| id.and_then(|id| p.items.iter().find(|i| i.id == id).cloned()))
        });
        gui::component::on_mounted(move || modal.set(chosen.with_untracked(Option::is_some)));
        gui::watch(move || chosen.with(Option::is_some), move |open, _| modal.set(*open));
        let width = move || size(data.with(|p| p.width), 540.0);
        let columns = move || usize::from(data.with(|p| p.columns.clamp(1, 12)));
        let tile_width = move || {
            (width() - 6.0 * super::line_draw_reveal::count_length(columns().saturating_sub(1)))
                / super::line_draw_reveal::count_length(columns())
        };
        let tile_height = move || tile_width() / size(data.with(|p| p.tile_aspect), 1.0);
        let order = Computed::new(move || data.with(|p| p.items.iter().map(|i| i.id.clone()).collect::<Vec<_>>()));
        gui::watch(
            move || order.get(),
            move |ids, _| handles.update(|r| r.retain(|id, _| ids.contains(id))),
        );
        let viewport = ListState::new(128.0);
        viewport.fit_rows(Some(440.0));
        let row_count = move || u64::try_from(order.with(|ids| ids.len().div_ceil(columns()))).unwrap_or(u64::MAX);
        let open = move |id: String, bounds: Option<gui::Bounds>, by_key: bool| {
            opener.set(Some(id.clone()));
            start.set(bounds);
            end.set(None);
            keyboard.set(by_key);
            selected.set(Some(id));
        };
        let step = move |left: bool| {
            let rtl = data.with_untracked(|p| p.rtl);
            let ids = order.get_untracked();
            let current = selected
                .get_untracked()
                .flatten()
                .and_then(|id| ids.iter().position(|i| i == &id));
            if let Some(index) = current {
                let index = if left != rtl {
                    index.checked_sub(1).unwrap_or(ids.len().saturating_sub(1))
                } else {
                    index.saturating_add(1).checked_rem(ids.len()).unwrap_or(0)
                };
                if let Some(id) = ids.get(index) {
                    selected.set(Some(id.clone()));
                }
            }
        };
        let grid = virtual_each(
            &viewport,
            row_count,
            |id| gui::key_of(&id.to_string()),
            move |r| {
                let ids = Computed::new(move || {
                    let i = usize::try_from(r.index())
                        .unwrap_or(usize::MAX)
                        .saturating_mul(columns());
                    order.with(|ids| ids.iter().skip(i).take(columns()).cloned().collect::<Vec<_>>())
                });
                row(6.0).height(tile_height).child(each(
                    move || ids.get(),
                    String::clone,
                    move |item| {
                        let focus = FocusHandle::new();
                        gui::component::on_mounted(move || {
                            handles.update(|r| {
                                r.insert(item.key(), focus);
                            })
                        });
                        let image =
                            Computed::new(move || data.with(|p| p.items.iter().find(|v| v.id == item.key()).cloned()));
                        let alt = move || image.with(|v| v.as_ref().map(|v| v.alt.clone()).unwrap_or_default());
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("gallery-view-transition-tile")
                            .track_focus(focus)
                            .width(tile_width)
                            .height(tile_height)
                            .padding(0.0)
                            .aria_label(move || Some(format!("Open {}", alt())))
                            .child(photo(
                                move || {
                                    image.with(|v| v.as_ref().and_then(|v| v.thumb.clone().or_else(|| v.image.clone())))
                                },
                                tile_width,
                                tile_height,
                                || 1.0,
                            ))
                            .on_click(move |event| open(item.key(), Some(event.bounds), false))
                            .on_key_down(move |event| {
                                if event.is(NamedKey::Enter) || event.is(NamedKey::Space) {
                                    open(item.key(), None, true);
                                    true
                                } else {
                                    false
                                }
                            })
                    },
                ))
            },
        );
        let placement = move || data.with(|p| p.transition);
        let move_image = move || {
            !crate::motion::reduced()
                && !keyboard.get()
                && placement() != GalleryTransition::Fade
                && start.with(Option::is_some)
        };
        let phase = tween(
            move || generation.get(),
            move || {
                if move_image() {
                    crate::motion::PANEL
                } else {
                    crate::motion::DISCLOSE
                }
            },
            false,
        );
        gui::watch(
            move || (modal.get(), end.with(Option::is_some)),
            move |(open, measured), _| {
                if *open && *measured {
                    generation.update(|n| *n = n.saturating_add(1));
                }
            },
        );
        let position = move || {
            chosen.with(|item| {
                item.as_ref().map_or_else(
                    || "Gallery image".into(),
                    |item| {
                        order.with(|ids| {
                            let index = ids.iter().position(|id| id == &item.id).unwrap_or(0).saturating_add(1);
                            format!("{index} of {}", ids.len())
                        })
                    },
                )
            })
        };
        let alt = move || chosen.with(|item| item.as_ref().map(|i| i.alt.clone()).unwrap_or_default());
        let wide = move || width().min(620.0);
        let tall = move || {
            chosen
                .with(|i| wide() / size(i.as_ref().map_or(1.0, GalleryEffectItem::aspect), 1.0))
                .min(460.0)
        };
        let left = move || {
            start
                .get()
                .zip(end.get())
                .map_or(0.0, |(a, b)| a.x + a.width * 0.5 - b.x - b.width * 0.5)
        };
        let top = move || {
            start
                .get()
                .zip(end.get())
                .map_or(0.0, |(a, b)| a.y + a.height * 0.5 - b.y - b.height * 0.5)
        };
        let ease = move || 1.0 - (1.0 - phase()).powi(3);
        let close = move || selected.set(None);
        let popup = dialog(text_bound(alt), move |panel| {
            panel.width(move || wide() + 28.0).child(
                col(8.0)
                    .named("gallery-view-transition-lightbox")
                    .on_key_down(move |event| {
                        if event.is(NamedKey::ArrowLeft) || event.is(NamedKey::ArrowRight) {
                            step(event.is(NamedKey::ArrowLeft));
                            true
                        } else {
                            false
                        }
                    })
                    .child(text_bound(position))
                    .child(
                        picture("gallery-view-transition-full-image", alt)
                            .width(wide)
                            .height(tall)
                            .overflow(Overflow::Hidden)
                            .background(move || c.get().inset)
                            .on_measured(move |gui::Placed { bounds, .. }| {
                                if end.with_untracked(Option::is_none) {
                                    end.set(Some(*bounds));
                                }
                            })
                            .translate_x(move || Calc::px(if move_image() { left() * (1.0 - ease()) } else { 0.0 }))
                            .translate_y(move || Calc::px(if move_image() { top() * (1.0 - ease()) } else { 0.0 }))
                            .scale(move || {
                                if move_image() {
                                    let ratio = start.get().zip(end.get()).map_or(1.0, |(a, b)| {
                                        (a.width / b.width.max(1.0)).min(a.height / b.height.max(1.0))
                                    });
                                    (ratio - 1.0).mul_add(1.0 - ease(), 1.0)
                                } else {
                                    1.0
                                }
                            })
                            .opacity(move || if move_image() { 1.0 } else { ease() })
                            .child(photo(
                                move || chosen.with(|i| i.as_ref().and_then(|i| i.image.clone())),
                                wide,
                                tall,
                                || 1.0,
                            )),
                    )
                    .child(text_bound(move || {
                        chosen.with(|i| i.as_ref().map(|i| i.caption.clone()).unwrap_or_default())
                    }))
                    .child(
                        row(6.0)
                            .child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("gallery-view-transition-prev")
                                    .child("Previous")
                                    .on_click(move |_| step(true)),
                            )
                            .child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("gallery-view-transition-next")
                                    .child("Next")
                                    .on_click(move |_| step(false)),
                            )
                            .child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("gallery-view-transition-close")
                                    .child("Close")
                                    .on_click(move |_| close()),
                            ),
                    ),
            )
        })
        .open(Model::bind(modal))
        .on_open_change(move |open: bool| {
            if !open {
                selected.set(None);
                if let Some(focus) = opener
                    .get_untracked()
                    .and_then(|id| handles.with_untracked(|r| r.get(&id).copied()))
                {
                    focus.focus();
                }
            }
        });
        gui::watch(
            move || modal.get(),
            move |open, _| {
                if !*open
                    && let Some(focus) = opener
                        .get_untracked()
                        .and_then(|id| handles.with_untracked(|r| r.get(&id).copied()))
                {
                    focus.focus();
                }
            },
        );
        col(5.0)
            .named("gallery-view-transition")
            .width(width)
            .child(
                div()
                    .role(Role::List)
                    .aria_label(move || Some(data.with(|p| p.label.clone())))
                    .child(grid),
            )
            .child(popup)
    })
    .into_element()
}
