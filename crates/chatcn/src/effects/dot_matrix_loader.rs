//! Show a scrolling label, a moving glyph, or both on an LED face.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::led_matrix::{LedMatrixProps, MatrixSize, MatrixValue, dot_path, led_matrix};
use super::line_draw_reveal::{elapsed, picture, visible};
use super::pixel_font::PixelDot;
use super::pixel_grid_loader::{LoaderPattern, light};
use super::scanline_loader::delayed;
use crate::data::parts::canvas;
use crate::observability::parts::row;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{div, text_bound};

/// Parts of the matrix to render.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DotMatrixVariant {
    /// Scrolling label.
    #[default]
    Label,
    /// Dot glyph.
    Glyph,
    /// Both parts, side by side.
    Both,
}

/// Inputs to [dot_matrix_loader].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DotMatrixLoaderProps {
    /// label.
    pub label: String,
    /// variant.
    pub variant: DotMatrixVariant,
    /// glyph.
    pub glyph: LoaderPattern,
    /// length.
    pub length: Option<u16>,
    /// size.
    pub size: MatrixSize,
    /// shape.
    pub shape: PixelDot,
    /// speed.
    pub speed: f32,
    /// paused.
    pub paused: bool,
    /// still.
    pub still: bool,
    /// pending.
    pub pending: bool,
    /// delay ms.
    pub delay_ms: u16,
    /// offscreen.
    pub offscreen: bool,
}

impl Default for DotMatrixLoaderProps {
    fn default() -> Self {
        Self {
            label: "Thinking".into(),
            variant: Default::default(),
            glyph: LoaderPattern::Orbit,
            length: Default::default(),
            size: Default::default(),
            shape: PixelDot::Round,
            speed: 1.0,
            paused: Default::default(),
            still: Default::default(),
            pending: true,
            delay_ms: Default::default(),
            offscreen: Default::default(),
        }
    }
}

impl DotMatrixLoaderProps {
    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set variant.
    #[must_use]
    pub fn variant(mut self, value: DotMatrixVariant) -> Self {
        self.variant = value;
        self
    }

    /// Set glyph.
    #[must_use]
    pub fn glyph(mut self, value: LoaderPattern) -> Self {
        self.glyph = value;
        self
    }

    /// Set length.
    #[must_use]
    pub fn length(mut self, value: Option<u16>) -> Self {
        self.length = value;
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: MatrixSize) -> Self {
        self.size = value;
        self
    }

    /// Set shape.
    #[must_use]
    pub fn shape(mut self, value: PixelDot) -> Self {
        self.shape = value;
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

/// Show a scrolling label, a moving glyph, or both on an LED face.
pub fn dot_matrix_loader<M>(props: impl IntoValue<DotMatrixLoaderProps, M>) -> Element {
    let props: Value<DotMatrixLoaderProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let pitch = move || data.with(|p| p.size.pitch());
        let label = move || data.with(|p| p.label.clone());
        let variant = move || data.with(|p| p.variant);
        let count = move || {
            data.with(|p| {
                p.length
                    .unwrap_or_else(|| u16::try_from(p.label.chars().count().min(10)).unwrap_or(10))
                    .clamp(1, 96)
            })
        };
        let shown = delayed(move || data.with(|p| p.pending), move || data.with(|p| p.delay_ms));
        let still = move || data.with(|p| p.still) || crate::motion::reduced();
        let elapsed = elapsed(
            move || {
                shown.get()
                    && !still()
                    && visible()
                    && variant() != DotMatrixVariant::Label
                    && data.with(|p| !p.paused && !p.offscreen && p.speed.is_finite() && p.speed > 0.0)
            },
            36,
        );
        let extent = move || pitch() * 7.0;
        let frame = Computed::new(move || {
            if still() {
                0.46
            } else {
                (elapsed() * data.with(|p| p.speed) * 24.0).floor() / 24.0
            }
        });
        div().named("dot-matrix-loader").min_height(extent).child(show(
            move || shown.get(),
            move || {
                picture("dot-matrix-loader-face", label).child(
                    row(5.0)
                        .aria_hidden(true)
                        .child(show(
                            move || variant() != DotMatrixVariant::Label,
                            move || {
                                canvas(move || {
                                    data.with(|p| {
                                        let ink = c.get().fg;
                                        let pitch = pitch();
                                        let phase = (frame.get() / 2.0).rem_euclid(1.0);
                                        let mut figures = Vec::new();
                                        for y in 0_u8..7 {
                                            for x in 0_u8..7 {
                                                figures.push(
                                                    dot_path(
                                                        f32::from(x) * pitch,
                                                        f32::from(y) * pitch,
                                                        pitch,
                                                        p.shape,
                                                    )
                                                    .fill(ink.opacity(light(p.glyph, x, y, 7, phase))),
                                                );
                                            }
                                        }
                                        figures
                                    })
                                })
                                .width(extent)
                                .height(extent)
                                .aria_hidden(true)
                            },
                        ))
                        .child(show(
                            move || variant() != DotMatrixVariant::Glyph,
                            move || {
                                div()
                                    .child(show(
                                        move || label().is_ascii(),
                                        move || {
                                            led_matrix(move || {
                                                data.with(|p| {
                                                    LedMatrixProps::default()
                                                        .value(MatrixValue::Text(p.label.clone()))
                                                        .length(Some(if still() {
                                                            u16::try_from(p.label.chars().count())
                                                                .unwrap_or(96)
                                                                .clamp(1, 96)
                                                        } else {
                                                            count()
                                                        }))
                                                        .size(p.size)
                                                        .shape(p.shape)
                                                        .scroll(!still())
                                                        .speed(p.speed * 14.0)
                                                        .paused(p.paused || p.offscreen)
                                                        .transition(false)
                                                })
                                            })
                                        },
                                    ))
                                    .child(show(
                                        move || !label().is_ascii(),
                                        move || text_bound(label).font_family(move || c.mono()),
                                    ))
                            },
                        )),
                )
            },
        ))
    })
    .into_element()
}
