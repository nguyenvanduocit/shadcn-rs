//! Uncover decoded image tiles in a seeded order.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::dissolve_transition::{DissolveOrder, grain_at};
use super::dither_reveal::RevealView;
use super::dither_reveal::{ImageReveal, reveal_frame};
use super::line_draw_reveal::{pixel_count, unit};
use super::pixel_image::ordered;
use super::threshold_reveal::decoded_photo;
use gui::component::each;
use gui::{Div, div};

/// Provide cell order handling for this component.
pub(super) fn cell_order(order: DissolveOrder, x: u16, y: u16, cols: u16, rows: u16, seed: u32) -> f32 {
    let u = (f32::from(x) + 0.5) / f32::from(cols.max(1));
    let v = (f32::from(y) + 0.5) / f32::from(rows.max(1));
    match order {
        DissolveOrder::Random => grain_at(x, y, seed),
        DissolveOrder::Bayer => ordered(x, y, 8),
        DissolveOrder::Center => unit((u - 0.5).hypot(v - 0.5) * 1.414_214),
        DissolveOrder::Rows => unit((f32::from(y) + u) / f32::from(rows.max(1))),
        DissolveOrder::Diagonal => (u + v) * 0.5,
    }
}

/// Provide tile grid handling for this component.
pub(super) fn tile_grid(view: RevealView, columns: u16, rows: Option<u16>) -> (u16, u16) {
    let cols = columns.clamp(1, 24);
    let rows = rows.unwrap_or_else(|| {
        u16::try_from(pixel_count((view.height() / view.width() * f32::from(cols)).round())).unwrap_or(24)
    });
    (cols, rows.clamp(1, 24))
}

/// Tile for this component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Tile {
    /// The col for this record.
    pub col: u16,
    /// The row for this record.
    pub row: u16,
}
/// Provide tiles handling for tile.
pub(super) fn tiles(grid: impl Fn() -> (u16, u16) + Copy + 'static, view: impl Fn(Tile) -> Div + 'static) -> Element {
    each(
        move || {
            let (cols, rows) = grid();
            (0..rows)
                .flat_map(|row| (0..cols).map(move |col| Tile { col, row }))
                .collect()
        },
        |tile| (tile.col, tile.row),
        move |item| {
            let (col, row) = item.key();
            view(Tile { col, row })
        },
    )
    .into_element()
}

/// Provide crop tile handling for tile.
pub(super) fn crop_tile(
    view: RevealView,
    grid: impl Fn() -> (u16, u16) + Copy + 'static,
    tile: Tile,
    source: Computed<Option<gui::ImageSource>>,
) -> Div {
    let w = move || view.width();
    let h = move || view.height();
    let dx = move || w() / f32::from(grid().0);
    let dy = move || h() / f32::from(grid().1);
    div()
        .position(Position::Absolute)
        .width(dx)
        .height(dy)
        .overflow(Overflow::Hidden)
        .aria_hidden(true)
        .child(
            div()
                .position(Position::Absolute)
                .left(move || -f32::from(tile.col) * dx())
                .top(move || -f32::from(tile.row) * dy())
                .child(decoded_photo(move || source.get(), w, h, || 1.0)),
        )
}

/// Inputs to [tile_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TileRevealProps {
    /// reveal.
    pub reveal: ImageReveal,
    /// columns.
    pub columns: u16,
    /// rows.
    pub rows: Option<u16>,
    /// order.
    pub order: DissolveOrder,
    /// seed.
    pub seed: u32,
}

impl Default for TileRevealProps {
    fn default() -> Self {
        Self {
            reveal: Default::default(),
            columns: 8,
            rows: Default::default(),
            order: Default::default(),
            seed: 1,
        }
    }
}

impl TileRevealProps {
    /// Set reveal.
    #[must_use]
    pub fn reveal(mut self, value: ImageReveal) -> Self {
        self.reveal = value;
        self
    }

    /// Set columns.
    #[must_use]
    pub fn columns(mut self, value: u16) -> Self {
        self.columns = value;
        self
    }

    /// Set rows.
    #[must_use]
    pub fn rows(mut self, value: Option<u16>) -> Self {
        self.rows = value;
        self
    }

    /// Set order.
    #[must_use]
    pub fn order(mut self, value: DissolveOrder) -> Self {
        self.order = value;
        self
    }

    /// Set seed.
    #[must_use]
    pub fn seed(mut self, value: u32) -> Self {
        self.seed = value;
        self
    }
}

/// Uncover decoded image tiles in a seeded order.
pub fn tile_reveal<M>(props: impl IntoValue<TileRevealProps, M>) -> Element {
    let props: Value<TileRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        reveal_frame(
            "tile-reveal",
            move || data.with(|p| p.reveal.clone()),
            move || source.now(|p| p.reveal.clone()),
            1400,
            1,
            move |view| {
                let source = Computed::new(move || view.input.with(|p| p.image.as_ref().and_then(|r| r.original())));
                let grid = move || data.with(|p| tile_grid(view, p.columns, p.rows));
                let dx = move || view.width() / f32::from(grid().0);
                let dy = move || view.height() / f32::from(grid().1);
                gui::component::show(
                    move || view.running.get(),
                    move || {
                        div()
                            .position(Position::Relative)
                            .width(move || view.width())
                            .height(move || view.height())
                            .child(tiles(grid, move |tile| {
                                let t = move || {
                                    data.with(|p| {
                                        let (cols, rows) = grid();
                                        let delay = cell_order(p.order, tile.col, tile.row, cols, rows, p.seed) * 0.78;
                                        unit((view.progress.get() - delay) / 0.22)
                                    })
                                };
                                crop_tile(view, grid, tile, source)
                                    .left(move || f32::from(tile.col) * dx())
                                    .top(move || f32::from(tile.row) * dy())
                                    .opacity(t)
                                    .scale(move || {
                                        if crate::motion::reduced() {
                                            1.0
                                        } else {
                                            0.94 + 0.06 * t()
                                        }
                                    })
                            }))
                    },
                )
                .into_element()
            },
        )
    })
    .into_element()
}
