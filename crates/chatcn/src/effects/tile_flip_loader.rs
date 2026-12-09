//! Turn tiles in a reading-order wave.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{size, unit};
use super::scanline_loader::{delayed, loading_name, rhythm};
use crate::data::parts::{canvas, rounded};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Role, div};

/// Square loader sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum LoaderSize {
    /// 12 pixels.
    Xs,
    /// 16 pixels.
    Sm,
    /// 24 pixels.
    #[default]
    Md,
    /// 40 pixels.
    Lg,
    /// 72 pixels.
    Xl,
    /// A caller-specified edge length.
    Pixels(f32),
}
impl LoaderSize {
    /// Provide pixels handling for loader size.
    pub(super) fn pixels(self) -> f32 {
        match self {
            Self::Xs => 12.0,
            Self::Sm => 16.0,
            Self::Md => 24.0,
            Self::Lg => 40.0,
            Self::Xl => 72.0,
            Self::Pixels(px) => size(px, 24.0),
        }
    }
}
/// Tile count on each edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileGrid {
    /// Four tiles.
    Two,
    /// Nine tiles.
    #[default]
    Three,
    /// Sixteen tiles.
    Four,
}
impl TileGrid {
    fn side(self) -> u8 {
        match self {
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
        }
    }
}

/// Inputs to [tile_flip_loader].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TileFlipLoaderProps {
    /// grid.
    pub grid: TileGrid,
    /// size.
    pub size: LoaderSize,
    /// speed.
    pub speed: f32,
    /// paused.
    pub paused: bool,
    /// still.
    pub still: bool,
    /// label.
    pub label: String,
    /// rtl.
    pub rtl: bool,
    /// pending.
    pub pending: bool,
    /// delay ms.
    pub delay_ms: u16,
    /// offscreen.
    pub offscreen: bool,
}

impl Default for TileFlipLoaderProps {
    fn default() -> Self {
        Self {
            grid: Default::default(),
            size: Default::default(),
            speed: 1.0,
            paused: Default::default(),
            still: Default::default(),
            label: "Loading".into(),
            rtl: Default::default(),
            pending: true,
            delay_ms: 300,
            offscreen: Default::default(),
        }
    }
}

impl TileFlipLoaderProps {
    /// Set grid.
    #[must_use]
    pub fn grid(mut self, value: TileGrid) -> Self {
        self.grid = value;
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: LoaderSize) -> Self {
        self.size = value;
        self
    }

    /// Set speed.
    #[must_use]
    pub fn speed(mut self, value: f32) -> Self {
        self.speed = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: bool) -> Self {
        self.paused = value;
        self
    }

    /// Set still.
    #[must_use]
    pub fn still(mut self, value: bool) -> Self {
        self.still = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set rtl.
    #[must_use]
    pub fn rtl(mut self, value: bool) -> Self {
        self.rtl = value;
        self
    }

    /// Set pending.
    #[must_use]
    pub fn pending(mut self, value: bool) -> Self {
        self.pending = value;
        self
    }

    /// Set delay ms.
    #[must_use]
    pub fn delay_ms(mut self, value: u16) -> Self {
        self.delay_ms = value;
        self
    }

    /// Set offscreen.
    #[must_use]
    pub fn offscreen(mut self, value: bool) -> Self {
        self.offscreen = value;
        self
    }
}

/// Turn tiles in a reading-order wave.
pub fn tile_flip_loader<M>(props: impl IntoValue<TileFlipLoaderProps, M>) -> Element {
    let props: Value<TileFlipLoaderProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let n = move || data.with(|p| p.size.pixels());
        let shown = delayed(move || data.with(|p| p.pending), move || data.with(|p| p.delay_ms));
        let speed = move || data.with(|p| p.speed);
        let still = move || data.with(|p| p.still) || crate::motion::reduced();
        let time = rhythm(shown, move || data.with(|p| p.paused || p.offscreen), still, speed, 24);
        div().named("tile-flip-loader").width(n).height(n).child(show(
            move || shown.get(),
            move || {
                div()
                    .width(n)
                    .height(n)
                    .role(move || {
                        if data.with(|p| p.label.is_empty()) {
                            Role::GenericContainer
                        } else {
                            Role::Image
                        }
                    })
                    .aria_label(loading_name(move || data.with(|p| p.label.clone())))
                    .child(
                        canvas(move || {
                            data.with(|p| {
                                let side = p.grid.side();
                                let step = n() / f32::from(side);
                                let tile = step * 0.79;
                                let inset = (step - tile) * 0.5;
                                let phase = (time() * speed().max(0.0)).rem_euclid(2.0);
                                let mut cells = Vec::with_capacity(usize::from(side).saturating_pow(2));
                                for y in 0..side {
                                    for x in 0..side {
                                        let from = if p.rtl {
                                            side.saturating_sub(x).saturating_sub(1)
                                        } else {
                                            x
                                        };
                                        let order = f32::from(from.saturating_add(y))
                                            / f32::from(side.saturating_sub(1).saturating_mul(2));
                                        let wave = if still() {
                                            0.0
                                        } else {
                                            unit((phase - 0.42 * order) / 0.58)
                                        };
                                        let angle = wave * std::f32::consts::TAU;
                                        let face = angle.cos();
                                        let width = (tile * face.abs()).max(0.3);
                                        let cx = f32::from(x) * step + step * 0.5;
                                        let top = f32::from(y) * step + inset;
                                        cells.push(
                                            rounded(cx - width * 0.5, top, width, tile, tile * 0.11)
                                                .fill(c.get().fg.opacity(if face < 0.0 { 0.38 } else { 0.88 })),
                                        );
                                    }
                                }
                                cells
                            })
                        })
                        .width(n)
                        .height(n)
                        .aria_hidden(true),
                    )
            },
        ))
    })
    .into_element()
}
