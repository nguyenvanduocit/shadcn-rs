//! Replace a decoded image through a stable spatial pattern.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{picture, size, tween, unit};
use super::pixel_image::{EffectImageStatus, EffectRaster, grid, ordered, raster_cells};
use super::threshold_reveal::{image_error, photo};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Callback, Live, Signal, div, text_bound};

/// Spatial order in which the new image appears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DissolveOrder {
    /// Seeded scatter.
    #[default]
    Random,
    /// Ordered 8 × 8 pattern.
    Bayer,
    /// Expand from the center.
    Center,
    /// Downward rows, in reading order.
    Rows,
    /// Diagonal sweep.
    Diagonal,
}

/// Status of the currently requested image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DissolveStatus {
    /// Awaiting a decoded image.
    Loading,
    /// Transition in progress.
    Dissolving,
    /// Finished.
    Ready,
    /// Decode failed.
    Error,
}

/// Provide grain at handling for dissolve status.
pub(super) fn grain_at(x: u16, y: u16, seed: u32) -> f32 {
    let key = u32::from(x).wrapping_mul(0x045d_9f3b)
        ^ u32::from(y).wrapping_mul(0x27d4_eb2d)
        ^ seed.wrapping_mul(0x9e37_79b9);
    let key = (key ^ (key >> 16)).wrapping_mul(0x7feb_352d);
    let key = (key ^ (key >> 15)).wrapping_mul(0x846c_a68b);
    f32::from(u16::try_from((key ^ (key >> 16)) & 0xffff).unwrap_or(0)) / 65_535.0
}

fn threshold(order: DissolveOrder, coords: (u16, u16, u16, u16), seed: u32, rtl: bool) -> f32 {
    let (x, y, cols, rows) = coords;
    let (u, v) = (
        f32::from(x) / f32::from(cols.max(1)),
        f32::from(y) / f32::from(rows.max(1)),
    );
    let u = if rtl { 1.0 - u } else { u };
    match order {
        DissolveOrder::Random => grain_at(x, y, seed),
        DissolveOrder::Bayer => ordered(x, y, 8),
        DissolveOrder::Center => unit((u - 0.5).hypot(v - 0.5) * 1.414_214),
        DissolveOrder::Rows => unit((v * f32::from(rows) + u) / f32::from(rows.max(1))),
        DissolveOrder::Diagonal => (u + v) * 0.5,
    }
}

/// Inputs to [dissolve_transition].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DissolveTransitionProps {
    /// image.
    pub image: Option<EffectRaster>,
    /// alt.
    pub alt: String,
    /// status.
    pub status: EffectImageStatus,
    /// seed.
    pub seed: u32,
    /// order.
    pub order: DissolveOrder,
    /// cell size.
    pub cell_size: f32,
    /// duration ms.
    pub duration_ms: u16,
    /// appear.
    pub appear: bool,
    /// edge.
    pub edge: bool,
    /// announcement.
    pub announcement: Option<String>,
    /// announce.
    pub announce: bool,
    /// error text.
    pub error_text: String,
    /// retry label.
    pub retry_label: String,
    /// rtl.
    pub rtl: bool,
    /// offscreen.
    pub offscreen: bool,
    /// width.
    pub width: f32,
    /// aspect ratio.
    pub aspect_ratio: f32,
    /// on dissolve end.
    pub on_dissolve_end: Option<Callback<()>>,
    /// on status change.
    pub on_status_change: Option<Callback<DissolveStatus>>,
    /// on retry.
    pub on_retry: Option<Callback<()>>,
}

impl Default for DissolveTransitionProps {
    fn default() -> Self {
        Self {
            image: Default::default(),
            alt: Default::default(),
            status: Default::default(),
            seed: 1,
            order: Default::default(),
            cell_size: 4.0,
            duration_ms: 640,
            appear: Default::default(),
            edge: true,
            announcement: Default::default(),
            announce: true,
            error_text: "This variation could not load. The current picture is unchanged.".into(),
            retry_label: "Retry".into(),
            rtl: Default::default(),
            offscreen: Default::default(),
            width: 320.0,
            aspect_ratio: 1.0,
            on_dissolve_end: Default::default(),
            on_status_change: Default::default(),
            on_retry: Default::default(),
        }
    }
}

impl DissolveTransitionProps {
    /// Set image.
    #[must_use]
    pub fn image(mut self, value: Option<EffectRaster>) -> Self {
        self.image = value;
        self
    }

    /// Set alt.
    #[must_use]
    pub fn alt(mut self, value: String) -> Self {
        self.alt = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: EffectImageStatus) -> Self {
        self.status = value;
        self
    }

    /// Set seed.
    #[must_use]
    pub fn seed(mut self, value: u32) -> Self {
        self.seed = value;
        self
    }

    /// Set order.
    #[must_use]
    pub fn order(mut self, value: DissolveOrder) -> Self {
        self.order = value;
        self
    }

    /// Set cell size.
    #[must_use]
    pub fn cell_size(mut self, value: f32) -> Self {
        self.cell_size = value;
        self
    }

    /// Set duration ms.
    #[must_use]
    pub fn duration_ms(mut self, value: u16) -> Self {
        self.duration_ms = value;
        self
    }

    /// Set appear.
    #[must_use]
    pub fn appear(mut self, value: bool) -> Self {
        self.appear = value;
        self
    }

    /// Set edge.
    #[must_use]
    pub fn edge(mut self, value: bool) -> Self {
        self.edge = value;
        self
    }

    /// Set announcement.
    #[must_use]
    pub fn announcement(mut self, value: Option<String>) -> Self {
        self.announcement = value;
        self
    }

    /// Set announce.
    #[must_use]
    pub fn announce(mut self, value: bool) -> Self {
        self.announce = value;
        self
    }

    /// Set error text.
    #[must_use]
    pub fn error_text(mut self, value: String) -> Self {
        self.error_text = value;
        self
    }

    /// Set retry label.
    #[must_use]
    pub fn retry_label(mut self, value: String) -> Self {
        self.retry_label = value;
        self
    }

    /// Set rtl.
    #[must_use]
    pub fn rtl(mut self, value: bool) -> Self {
        self.rtl = value;
        self
    }

    /// Set offscreen.
    #[must_use]
    pub fn offscreen(mut self, value: bool) -> Self {
        self.offscreen = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set aspect ratio.
    #[must_use]
    pub fn aspect_ratio(mut self, value: f32) -> Self {
        self.aspect_ratio = value;
        self
    }

    /// Set the on dissolve end callback.
    #[must_use]
    pub fn on_dissolve_end(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_dissolve_end = Some(Callback::new(callback));
        self
    }

    /// Set the on status change callback.
    #[must_use]
    pub fn on_status_change(mut self, callback: impl Fn(DissolveStatus) + 'static) -> Self {
        self.on_status_change = Some(Callback::new(callback));
        self
    }

    /// Set the on retry callback.
    #[must_use]
    pub fn on_retry(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(Callback::new(callback));
        self
    }
}

/// Replace a decoded image through a stable spatial pattern.
pub fn dissolve_transition<M>(props: impl IntoValue<DissolveTransitionProps, M>) -> Element {
    let props: Value<DissolveTransitionProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let w = move || size(data.with(|p| p.width), 320.0);
        let h = move || w() / size(data.with(|p| p.aspect_ratio), 1.0);
        let target = move || {
            data.with(|p| {
                if p.status == EffectImageStatus::Error {
                    None
                } else {
                    p.image.clone().map(|frame| (frame, p.alt.clone()))
                }
            })
        };
        let current = Signal::new(None::<(EffectRaster, String)>);
        let previous = Signal::new(None::<EffectRaster>);
        let serial = Signal::new(0_u64);
        let pending = Signal::new(false);
        let phase = tween(
            move || serial.get(),
            move || {
                data.with(|p| {
                    if p.offscreen {
                        0.0
                    } else {
                        f32::from(p.duration_ms) / 1_000.0
                    }
                })
            },
            false,
        );
        let install = move |next: Option<(EffectRaster, String)>, appear: bool| {
            if let Some(next) = next {
                let before = current.get_untracked();
                if before.as_ref() == Some(&next) {
                    return;
                }
                let play = (before.is_some() || appear)
                    && !data.with_untracked(|p| p.offscreen)
                    && !gui::untrack(crate::motion::reduced);
                previous.set(before.map(|(image, _)| image));
                current.set(Some(next));
                pending.set(play);
                if play {
                    serial.update(|id| *id = id.saturating_add(1));
                }
            }
        };
        gui::component::on_mounted(move || install(gui::untrack(target), data.with_untracked(|p| p.appear)));
        gui::watch(target, move |next, _| install(next.clone(), true));
        gui::watch(
            move || phase() >= 1.0,
            move |settled, _| {
                if *settled && pending.get_untracked() {
                    pending.set(false);
                    previous.set(None);
                    source.now(|p| {
                        if let Some(complete) = &p.on_dissolve_end {
                            complete.call(());
                        }
                    });
                }
            },
        );
        let status = move || {
            if data.with(|p| p.status == EffectImageStatus::Error) {
                DissolveStatus::Error
            } else if pending.get() {
                DissolveStatus::Dissolving
            } else if current.with(Option::is_some) {
                DissolveStatus::Ready
            } else {
                DissolveStatus::Loading
            }
        };
        let notify = move |status| {
            source.now(|p| {
                if let Some(call) = &p.on_status_change {
                    call.call(status);
                }
            })
        };
        gui::component::on_mounted(move || notify(gui::untrack(status)));
        gui::watch(status, move |s, _| notify(*s));
        picture("dissolve-transition", move || {
            current
                .with(|c| c.as_ref().map(|(_, alt)| alt.clone()))
                .unwrap_or_else(|| data.with(|p| p.alt.clone()))
        })
        .width(w)
        .height(h)
        .overflow(Overflow::Hidden)
        .background(move || c.get().inset)
        .aria_busy(move || matches!(status(), DissolveStatus::Loading | DissolveStatus::Dissolving))
        .child(photo(move || previous.get(), w, h, || 1.0))
        .child(div().position(Position::Absolute).top(0.0).left(0.0).child(photo(
            move || current.with(|c| c.as_ref().map(|(image, _)| image.clone())),
            w,
            h,
            move || if pending.get() { 0.0 } else { 1.0 },
        )))
        .child(
            canvas(move || {
                if !pending.get() {
                    return Vec::new();
                }
                let t = phase();
                current.with(|image| {
                    data.with(|p| {
                        let Some((image, _)) = image else { return Vec::new() };
                        let (cols, rows, dx, dy) = grid(w(), h(), None, p.cell_size);
                        raster_cells(image, (cols, rows, dx, dy), |light, x, y| {
                            let key = threshold(p.order, (x, y, cols, rows), p.seed, p.rtl);
                            if key > t {
                                return gui::Color::TRANSPARENT;
                            }
                            if p.edge && t - key < 0.035 {
                                return c.get().fg;
                            }
                            c.get().gray.get(100).mix_oklab(c.get().gray.get(1000), 1.0 - light)
                        })
                    })
                })
            })
            .position(Position::Absolute)
            .top(0.0)
            .left(0.0)
            .width(w)
            .height(h)
            .aria_hidden(true),
        )
        .child(div().aria_live(Live::Polite).child(text_bound(move || {
            if status() != DissolveStatus::Ready || !data.with(|p| p.announce) {
                return String::new();
            }
            data.with(|p| p.announcement.clone()).unwrap_or_else(|| {
                current.with(|c| c.as_ref().map(|(_, alt)| format!("Showing: {alt}")).unwrap_or_default())
            })
        })))
        .child(show(
            move || status() == DissolveStatus::Error,
            move || {
                image_error(
                    "dissolve-transition-error",
                    move || data.with(|p| p.error_text.clone()),
                    move || data.with(|p| p.retry_label.clone()),
                    move || data.with(|p| p.on_retry.is_some()),
                    move || {
                        source.now(|p| {
                            if let Some(retry) = &p.on_retry {
                                retry.call(());
                            }
                        })
                    },
                )
            },
        ))
    })
    .into_element()
}
