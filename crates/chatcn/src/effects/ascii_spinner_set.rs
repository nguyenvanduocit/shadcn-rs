//! Run terminal spinners in fixed-width character cells.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{elapsed, picture, pixel_count, visible};
use super::scanline_loader::delayed;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{div, text_bound};

/// Available terminal spinner patterns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AsciiSpinnerKind {
    /// braille.
    #[default]
    Braille,
    /// braille-fill.
    BrailleFill,
    /// braille-orbit.
    BrailleOrbit,
    /// braille-bounce.
    BrailleBounce,
    /// braille-rise.
    BrailleRise,
    /// braille-sand.
    BrailleSand,
    /// braille-snake.
    BrailleSnake,
    /// braille-scan.
    BrailleScan,
    /// block-rise.
    BlockRise,
    /// block-grow.
    BlockGrow,
    /// block-shade.
    BlockShade,
    /// block-bars.
    BlockBars,
    /// block-bounce.
    BlockBounce,
    /// arc.
    Arc,
    /// circle-quarters.
    CircleQuarters,
    /// circle-halves.
    CircleHalves,
    /// square-corners.
    SquareCorners,
    /// triangle.
    Triangle,
    /// quadrant.
    Quadrant,
    /// quadrant-fill.
    QuadrantFill,
    /// quadrant-swap.
    QuadrantSwap,
    /// ellipsis.
    Ellipsis,
    /// dot-fill.
    DotFill,
    /// dot-scan.
    DotScan,
    /// line.
    Line,
    /// pipe.
    Pipe,
    /// arrow.
    Arrow,
    /// bounce-bar.
    BounceBar,
    /// bounce-ball.
    BounceBall,
    /// shade-scan.
    ShadeScan,
}

/// Frames and cadence of a terminal spinner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsciiSpinnerDefinition {
    /// Stable name.
    pub name: &'static str,
    /// Pattern family.
    pub family: &'static str,
    /// Frames in playback order.
    pub frames: &'static [&'static str],
    /// Duration of each frame.
    pub interval_ms: u16,
}
impl AsciiSpinnerKind {
    /// Kinds in the order shown by the gallery.
    pub const ALL: [Self; 30] = [
        Self::Braille,
        Self::BrailleFill,
        Self::BrailleOrbit,
        Self::BrailleBounce,
        Self::BrailleRise,
        Self::BrailleSand,
        Self::BrailleSnake,
        Self::BrailleScan,
        Self::BlockRise,
        Self::BlockGrow,
        Self::BlockShade,
        Self::BlockBars,
        Self::BlockBounce,
        Self::Arc,
        Self::CircleQuarters,
        Self::CircleHalves,
        Self::SquareCorners,
        Self::Triangle,
        Self::Quadrant,
        Self::QuadrantFill,
        Self::QuadrantSwap,
        Self::Ellipsis,
        Self::DotFill,
        Self::DotScan,
        Self::Line,
        Self::Pipe,
        Self::Arrow,
        Self::BounceBar,
        Self::BounceBall,
        Self::ShadeScan,
    ];
    /// Read a spinner definition.
    #[must_use]
    pub const fn definition(self) -> AsciiSpinnerDefinition {
        match self {
            Self::Braille => AsciiSpinnerDefinition {
                name: "braille",
                family: "Braille",
                frames: &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"],
                interval_ms: 80,
            },
            Self::BrailleFill => AsciiSpinnerDefinition {
                name: "braille-fill",
                family: "Braille",
                frames: &["⠁", "⠃", "⠇", "⡇", "⡏", "⡟", "⡿", "⣿", "⡿", "⡟", "⡏", "⡇", "⠇", "⠃"],
                interval_ms: 85,
            },
            Self::BrailleOrbit => AsciiSpinnerDefinition {
                name: "braille-orbit",
                family: "Braille",
                frames: &["⠁", "⠈", "⠐", "⠠", "⢀", "⡀", "⠄", "⠂"],
                interval_ms: 100,
            },
            Self::BrailleBounce => AsciiSpinnerDefinition {
                name: "braille-bounce",
                family: "Braille",
                frames: &["⠁", "⠂", "⠄", "⡀", "⢀", "⠠", "⠐", "⠈", "⠐", "⠠", "⢀", "⡀", "⠄", "⠂"],
                interval_ms: 75,
            },
            Self::BrailleRise => AsciiSpinnerDefinition {
                name: "braille-rise",
                family: "Braille",
                frames: &["⣀", "⠤", "⠒", "⠉", "⠒", "⠤"],
                interval_ms: 105,
            },
            Self::BrailleSand => AsciiSpinnerDefinition {
                name: "braille-sand",
                family: "Braille",
                frames: &["⠿", "⠟", "⠛", "⠓", "⠑", "⠈", "⡀", "⣀", "⣄", "⣤", "⣦", "⣶"],
                interval_ms: 110,
            },
            Self::BrailleSnake => AsciiSpinnerDefinition {
                name: "braille-snake",
                family: "Braille",
                frames: &["⠉", "⠘", "⠰", "⢠", "⣀", "⡄", "⠆", "⠃"],
                interval_ms: 70,
            },
            Self::BrailleScan => AsciiSpinnerDefinition {
                name: "braille-scan",
                family: "Braille",
                frames: &["⠉", "⠒", "⠤", "⣀", "⠤", "⠒"],
                interval_ms: 110,
            },
            Self::BlockRise => AsciiSpinnerDefinition {
                name: "block-rise",
                family: "Blocks",
                frames: &["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█", "▇", "▆", "▅", "▄", "▃", "▂"],
                interval_ms: 95,
            },
            Self::BlockGrow => AsciiSpinnerDefinition {
                name: "block-grow",
                family: "Blocks",
                frames: &["▏", "▎", "▍", "▌", "▋", "▊", "▉", "█", "▉", "▊", "▋", "▌", "▍", "▎"],
                interval_ms: 95,
            },
            Self::BlockShade => AsciiSpinnerDefinition {
                name: "block-shade",
                family: "Blocks",
                frames: &["░", "▒", "▓", "█", "▓", "▒"],
                interval_ms: 125,
            },
            Self::BlockBars => AsciiSpinnerDefinition {
                name: "block-bars",
                family: "Blocks",
                frames: &["▂", "▅", "▇", "▄", "▂", "▆", "█", "▃"],
                interval_ms: 110,
            },
            Self::BlockBounce => AsciiSpinnerDefinition {
                name: "block-bounce",
                family: "Blocks",
                frames: &["▁", "▃", "▆", "█", "▆", "▃"],
                interval_ms: 105,
            },
            Self::Arc => AsciiSpinnerDefinition {
                name: "arc",
                family: "Arcs",
                frames: &["◜", "◝", "◞", "◟"],
                interval_ms: 110,
            },
            Self::CircleQuarters => AsciiSpinnerDefinition {
                name: "circle-quarters",
                family: "Arcs",
                frames: &["◴", "◷", "◶", "◵"],
                interval_ms: 120,
            },
            Self::CircleHalves => AsciiSpinnerDefinition {
                name: "circle-halves",
                family: "Arcs",
                frames: &["◐", "◓", "◑", "◒"],
                interval_ms: 120,
            },
            Self::SquareCorners => AsciiSpinnerDefinition {
                name: "square-corners",
                family: "Arcs",
                frames: &["◰", "◳", "◲", "◱"],
                interval_ms: 110,
            },
            Self::Triangle => AsciiSpinnerDefinition {
                name: "triangle",
                family: "Arcs",
                frames: &["◢", "◣", "◤", "◥"],
                interval_ms: 110,
            },
            Self::Quadrant => AsciiSpinnerDefinition {
                name: "quadrant",
                family: "Quadrants",
                frames: &["▘", "▝", "▗", "▖"],
                interval_ms: 120,
            },
            Self::QuadrantFill => AsciiSpinnerDefinition {
                name: "quadrant-fill",
                family: "Quadrants",
                frames: &["▖", "▙", "█", "▛", "▘"],
                interval_ms: 130,
            },
            Self::QuadrantSwap => AsciiSpinnerDefinition {
                name: "quadrant-swap",
                family: "Quadrants",
                frames: &["▚", "▞"],
                interval_ms: 150,
            },
            Self::Ellipsis => AsciiSpinnerDefinition {
                name: "ellipsis",
                family: "Dots",
                frames: &["·  ", "·· ", "···", " ··", "  ·"],
                interval_ms: 140,
            },
            Self::DotFill => AsciiSpinnerDefinition {
                name: "dot-fill",
                family: "Dots",
                frames: &["○○○", "●○○", "●●○", "●●●", "○●●", "○○●"],
                interval_ms: 125,
            },
            Self::DotScan => AsciiSpinnerDefinition {
                name: "dot-scan",
                family: "Dots",
                frames: &["●○○", "○●○", "○○●", "○●○"],
                interval_ms: 125,
            },
            Self::Line => AsciiSpinnerDefinition {
                name: "line",
                family: "Lines",
                frames: &["─", "╲", "│", "╱"],
                interval_ms: 115,
            },
            Self::Pipe => AsciiSpinnerDefinition {
                name: "pipe",
                family: "Lines",
                frames: &["┤", "┘", "┴", "└", "├", "┌", "┬", "┐"],
                interval_ms: 105,
            },
            Self::Arrow => AsciiSpinnerDefinition {
                name: "arrow",
                family: "Lines",
                frames: &["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"],
                interval_ms: 105,
            },
            Self::BounceBar => AsciiSpinnerDefinition {
                name: "bounce-bar",
                family: "Bars",
                frames: &["█  ", " █ ", "  █", " █ "],
                interval_ms: 125,
            },
            Self::BounceBall => AsciiSpinnerDefinition {
                name: "bounce-ball",
                family: "Bars",
                frames: &["●  ", " ● ", "  ●", " ● "],
                interval_ms: 125,
            },
            Self::ShadeScan => AsciiSpinnerDefinition {
                name: "shade-scan",
                family: "Bars",
                frames: &["█░░", "▒█░", "░▒█", "░█▒", "█▒░"],
                interval_ms: 135,
            },
        }
    }
}

/// Inputs to [ascii_spinner_set].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct AsciiSpinnerSetProps {
    /// kind.
    pub kind: AsciiSpinnerKind,
    /// speed.
    pub speed: f32,
    /// paused.
    pub paused: bool,
    /// still.
    pub still: bool,
    /// label.
    pub label: String,
    /// pending.
    pub pending: bool,
    /// delay ms.
    pub delay_ms: u16,
    /// offscreen.
    pub offscreen: bool,
}

impl Default for AsciiSpinnerSetProps {
    fn default() -> Self {
        Self {
            kind: Default::default(),
            speed: 1.0,
            paused: Default::default(),
            still: Default::default(),
            label: "Loading".into(),
            pending: true,
            delay_ms: Default::default(),
            offscreen: Default::default(),
        }
    }
}

impl AsciiSpinnerSetProps {
    /// Set kind.
    #[must_use]
    pub fn kind(mut self, value: AsciiSpinnerKind) -> Self {
        self.kind = value;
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

/// Run terminal spinners in fixed-width character cells.
pub fn ascii_spinner_set<M>(props: impl IntoValue<AsciiSpinnerSetProps, M>) -> Element {
    let props: Value<AsciiSpinnerSetProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let shown = delayed(move || data.with(|p| p.pending), move || data.with(|p| p.delay_ms));
        let still = move || data.with(|p| p.still) || crate::motion::reduced();
        let time = elapsed(
            move || {
                shown.get()
                    && visible()
                    && !still()
                    && data.with(|p| !p.paused && !p.offscreen && p.speed.is_finite() && p.speed > 0.0)
            },
            32,
        );
        let def = move || data.with(|p| p.kind.definition());
        let frame = Computed::new(move || {
            let def = def();
            let step = if still() {
                def.frames.len() / 2
            } else {
                usize::try_from(pixel_count(
                    time() * data.with(|p| p.speed) * 1_000.0 / f32::from(def.interval_ms),
                ))
                .unwrap_or(0)
            };
            def.frames
                .get(step.checked_rem(def.frames.len()).unwrap_or(0))
                .copied()
                .unwrap_or(" ")
        });
        let width = move || {
            super::line_draw_reveal::count_length(def().frames.iter().map(|s| s.chars().count()).max().unwrap_or(1))
                * 9.5
        };
        div().named("ascii-spinner-set").width(width).height(18.0).child(show(
            move || shown.get(),
            move || {
                picture("ascii-spinner-set-frame", move || data.with(|p| p.label.clone()))
                    .width(width)
                    .height(18.0)
                    .child(
                        text_bound(move || frame.get().to_owned())
                            .text_size(15.0)
                            .font_family(move || c.mono())
                            .aria_hidden(true),
                    )
            },
        ))
    })
    .into_element()
}
