//! Slide a seeded permutation of image pieces back into place.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::dissolve_transition::{DissolveOrder, grain_at};
use super::dither_reveal::{ImageReveal, reveal_frame};
use super::line_draw_reveal::unit;
use super::tile_reveal::{cell_order, crop_tile, tile_grid, tiles};
use gui::div;

/// Inputs to [mosaic_shuffle].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct MosaicShuffleProps {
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

impl Default for MosaicShuffleProps {
    fn default() -> Self {
        Self {
            reveal: Default::default(),
            columns: 4,
            rows: Default::default(),
            order: DissolveOrder::Diagonal,
            seed: 1,
        }
    }
}

impl MosaicShuffleProps {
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

/// Slide a seeded permutation of image pieces back into place.
pub fn mosaic_shuffle<M>(props: impl IntoValue<MosaicShuffleProps, M>) -> Element {
    let props: Value<MosaicShuffleProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        reveal_frame(
            "mosaic-shuffle",
            move || data.with(|p| p.reveal.clone()),
            move || source.now(|p| p.reveal.clone()),
            1600,
            1,
            move |view| {
                let source = Computed::new(move || view.input.with(|p| p.image.as_ref().and_then(|r| r.original())));
                let grid = move || data.with(|p| tile_grid(view, p.columns, p.rows));
                let dx = move || view.width() / f32::from(grid().0);
                let dy = move || view.height() / f32::from(grid().1);
                let shuffled = Computed::new(move || {
                    let (cols, rows) = grid();
                    let seed = data.with(|p| p.seed);
                    let mut all = (0..rows)
                        .flat_map(|y| (0..cols).map(move |x| (x, y)))
                        .collect::<Vec<_>>();
                    all.sort_by(|&(x, y), &(a, b)| {
                        grain_at(x, y, seed)
                            .total_cmp(&grain_at(a, b, seed))
                            .then((y, x).cmp(&(b, a)))
                    });
                    all
                });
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
                                        let delay = cell_order(p.order, tile.col, tile.row, cols, rows, p.seed) * 0.5;
                                        let t = unit((view.progress.get() - delay) * 2.0);
                                        1.0 - (1.0 - t).powi(3)
                                    })
                                };
                                let from = move || {
                                    shuffled.with(|all| {
                                        all.get(
                                            usize::from(tile.row)
                                                .saturating_mul(usize::from(grid().0))
                                                .saturating_add(usize::from(tile.col)),
                                        )
                                        .copied()
                                        .unwrap_or((tile.col, tile.row))
                                    })
                                };
                                crop_tile(view, grid, tile, source)
                                    .left(move || f32::from(tile.col) * dx())
                                    .top(move || f32::from(tile.row) * dy())
                                    .translate_x(move || {
                                        Calc::px((f32::from(from().0) - f32::from(tile.col)) * (1.0 - t()) * dx())
                                    })
                                    .translate_y(move || {
                                        Calc::px((f32::from(from().1) - f32::from(tile.row)) * (1.0 - t()) * dy())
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
