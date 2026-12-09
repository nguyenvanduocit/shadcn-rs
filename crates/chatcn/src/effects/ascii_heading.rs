//! Set a real heading underneath a responsive terminal face.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::ascii_video::text_grid;
use super::line_draw_reveal::{count_length, size};
use super::pixel_font::{PixelFace, layout_pixel_text};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Role, Signal, div, text_bound};

/// Heading raster face.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AsciiHeadingFont {
    /// Solid terminal blocks.
    #[default]
    Block,
    /// Blocks with a one-cell shadow.
    Shadow,
    /// A narrow face with shorter rows.
    Compact,
}
/// Treatment when the art cannot fit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AsciiHeadingFallback {
    /// Try the compact face then use ordinary type.
    #[default]
    Compact,
    /// Use ordinary type immediately.
    Text,
}

/// Return the heading's terminal lines, preserving leading spaces.
#[must_use]
pub fn render_ascii_heading(text: &str, font: AsciiHeadingFont) -> Vec<String> {
    let shape = layout_pixel_text(
        &text.to_ascii_uppercase(),
        PixelFace::Lcd,
        if font == AsciiHeadingFont::Compact { 1 } else { 2 },
        false,
        2,
    );
    let compact = font == AsciiHeadingFont::Compact;
    let shadow = font == AsciiHeadingFont::Shadow;
    let divisor = if compact { 2 } else { 1 };
    let lit = shape
        .lit
        .into_iter()
        .map(|(x, y)| (x / divisor, y / divisor))
        .collect::<std::collections::BTreeSet<_>>();
    let columns = shape.width.div_ceil(divisor).saturating_add(usize::from(shadow));
    let lines = shape.height.div_ceil(divisor).saturating_add(usize::from(shadow));
    let cols = u16::try_from(columns).unwrap_or(u16::MAX);
    let rows = u16::try_from(lines).unwrap_or(u16::MAX);
    text_grid(cols, rows, |x, y| {
        let (x, y) = (usize::from(x), usize::from(y));
        if lit.contains(&(x, y)) {
            '█'
        } else if shadow && x > 0 && y > 0 && lit.contains(&(x.saturating_sub(1), y.saturating_sub(1))) {
            '░'
        } else {
            ' '
        }
    })
    .split('\n')
    .map(str::to_owned)
    .collect()
}

/// Inputs to [ascii_heading].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct AsciiHeadingProps {
    /// text.
    pub text: String,
    /// level.
    pub level: u8,
    /// font.
    pub font: AsciiHeadingFont,
    /// cell size.
    pub cell_size: f32,
    /// fallback.
    pub fallback: AsciiHeadingFallback,
    /// width.
    pub width: Option<f32>,
}

impl Default for AsciiHeadingProps {
    fn default() -> Self {
        Self {
            text: Default::default(),
            level: 2,
            font: Default::default(),
            cell_size: 10.0,
            fallback: Default::default(),
            width: Default::default(),
        }
    }
}

impl AsciiHeadingProps {
    /// Set text.
    #[must_use]
    pub fn text(mut self, value: String) -> Self {
        self.text = value;
        self
    }

    /// Set level.
    #[must_use]
    pub fn level(mut self, value: u8) -> Self {
        self.level = value;
        self
    }

    /// Set font.
    #[must_use]
    pub fn font(mut self, value: AsciiHeadingFont) -> Self {
        self.font = value;
        self
    }

    /// Set cell size.
    #[must_use]
    pub fn cell_size(mut self, value: f32) -> Self {
        self.cell_size = value;
        self
    }

    /// Set fallback.
    #[must_use]
    pub fn fallback(mut self, value: AsciiHeadingFallback) -> Self {
        self.fallback = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: Option<f32>) -> Self {
        self.width = value;
        self
    }
}

/// Set a real heading underneath a responsive terminal face.
pub fn ascii_heading<M>(props: impl IntoValue<AsciiHeadingProps, M>) -> Element {
    let props: Value<AsciiHeadingProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let measured = Signal::new(0.0_f32);
        let cell = move || size(data.with(|p| p.cell_size), 10.0);
        let art = Computed::new(move || data.with(|p| render_ascii_heading(&p.text, p.font)));
        let compact = Computed::new(move || data.with(|p| render_ascii_heading(&p.text, AsciiHeadingFont::Compact)));
        let available = move || data.with(|p| p.width).unwrap_or_else(|| size(measured.get(), 480.0));
        let width = |lines: &[String]| count_length(lines.iter().map(|s| s.chars().count()).max().unwrap_or(0));
        let visible = Computed::new(move || {
            data.with(|p| {
                if !p.text.is_ascii() {
                    return None;
                }
                if art.with(|s| width(s)) * cell() <= available() {
                    Some(art.with(|s| s.join("\n")))
                } else if p.fallback == AsciiHeadingFallback::Compact
                    && compact.with(|s| width(s)) * cell() <= available()
                {
                    Some(compact.with(|s| s.join("\n")))
                } else {
                    None
                }
            })
        });
        div()
            .named("ascii-heading")
            .role(Role::Heading)
            .aria_level(move || usize::from(data.with(|p| p.level.clamp(1, 6))))
            .width(move || data.with(|p| p.width.map_or(pct(100.0), px)))
            .on_measured(move |gui::Placed { bounds: b, .. }| measured.set(b.width))
            .child(
                text_bound(move || data.with(|p| p.text.clone()))
                    .font_weight(600)
                    .text_size(move || cell() * 2.2)
                    .position(move || {
                        if visible.with(Option::is_some) {
                            Position::Absolute
                        } else {
                            Position::Relative
                        }
                    })
                    .opacity(move || if visible.with(Option::is_some) { 0.0 } else { 1.0 }),
            )
            .child(show(
                move || visible.with(Option::is_some),
                move || {
                    text_bound(move || visible.get().unwrap_or_default())
                        .aria_hidden(true)
                        .font_family(move || c.mono())
                        .text_size(move || cell() / 0.6)
                        .line_height(move || LineHeight::Px(cell()))
                },
            ))
    })
    .into_element()
}
