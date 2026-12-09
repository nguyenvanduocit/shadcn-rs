//! Advance a progress bar one braille dot at a time.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::ascii_video::text_grid;
use super::line_draw_reveal::{elapsed, pixel_count, size, unit, visible};
use crate::observability::parts::row;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Role, div, text_bound};

/// Text and tone carried by a compact progress display.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProgressDisplayStatus {
    /// Waiting for its turn.
    Queued,
    /// Still running.
    #[default]
    Running,
    /// Paused at its current value.
    Paused,
    /// Completed successfully.
    Done,
    /// Stopped by a failure.
    Failed,
}
impl ProgressDisplayStatus {
    /// Provide word handling for progress display status.
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Paused => "Paused",
            Self::Done => "Done",
            Self::Failed => "Failed",
        }
    }
}
/// Appearance of the empty cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BrailleTrack {
    /// Braille dots along the bottom.
    #[default]
    Dots,
    /// Continuous rule.
    Line,
    /// Blank cells.
    None,
}

/// Convert a left-to-right dot fill into one Braille character.
#[must_use]
pub fn braille_cell(dots: u8) -> char {
    const FILL: [u8; 9] = [0, 1, 3, 7, 71, 79, 95, 127, 255];
    let bits = FILL.get(usize::from(dots.min(8))).copied().unwrap_or(0);
    char::from_u32(0x2800 + u32::from(bits)).unwrap_or(' ')
}

/// Inputs to [braille_progress].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct BrailleProgressProps {
    /// value.
    pub value: Option<f32>,
    /// max.
    pub max: f32,
    /// width.
    pub width: u16,
    /// status.
    pub status: Option<ProgressDisplayStatus>,
    /// label.
    pub label: String,
    /// show value.
    pub show_value: bool,
    /// track.
    pub track: BrailleTrack,
    /// offscreen.
    pub offscreen: bool,
}

impl Default for BrailleProgressProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            max: 100.0,
            width: 20,
            status: Default::default(),
            label: Default::default(),
            show_value: true,
            track: Default::default(),
            offscreen: Default::default(),
        }
    }
}

impl BrailleProgressProps {
    /// Set value.
    #[must_use]
    pub fn value(mut self, value: Option<f32>) -> Self {
        self.value = value;
        self
    }

    /// Set max.
    #[must_use]
    pub fn max(mut self, value: f32) -> Self {
        self.max = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: u16) -> Self {
        self.width = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: Option<ProgressDisplayStatus>) -> Self {
        self.status = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set show value.
    #[must_use]
    pub fn show_value(mut self, value: bool) -> Self {
        self.show_value = value;
        self
    }

    /// Set track.
    #[must_use]
    pub fn track(mut self, value: BrailleTrack) -> Self {
        self.track = value;
        self
    }

    /// Set offscreen.
    #[must_use]
    pub fn offscreen(mut self, value: bool) -> Self {
        self.offscreen = value;
        self
    }
}

/// Advance a progress bar one braille dot at a time.
pub fn braille_progress<M>(props: impl IntoValue<BrailleProgressProps, M>) -> Element {
    let props: Value<BrailleProgressProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let total = move || size(data.with(|p| p.max), 100.0);
        let value = move || data.with(|p| p.value.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, total())));
        let status = move || {
            data.with(|p| {
                p.status.unwrap_or_else(|| {
                    if value() == Some(total()) {
                        ProgressDisplayStatus::Done
                    } else {
                        ProgressDisplayStatus::Running
                    }
                })
            })
        };
        let cols = move || data.with(|p| p.width.clamp(1, 120));
        let tracks = move || cols().saturating_mul(8);
        let time = elapsed(
            move || {
                value().is_none()
                    && status() == ProgressDisplayStatus::Running
                    && visible()
                    && !crate::motion::reduced()
                    && !data.with(|p| p.offscreen)
            },
            60,
        );
        let filled = Computed::new(move || {
            value().map(|v| u16::try_from(pixel_count(unit(v / total()) * f32::from(tracks()))).unwrap_or(0))
        });
        let head = Computed::new(move || {
            let span = tracks().saturating_add(24);
            if crate::motion::reduced() {
                return tracks() / 2;
            }
            u16::try_from(pixel_count(time() * 16.0) % u32::from(span)).unwrap_or(0)
        });
        let art = Computed::new(move || {
            text_grid(cols(), 1, |x, _| {
                let offset = x.saturating_mul(8);
                let full = filled.get().map_or_else(
                    || {
                        let head = head.get();
                        let left = head.saturating_sub(24);
                        let a = offset.max(left);
                        let b = offset.saturating_add(8).min(head);
                        b.saturating_sub(a).min(8)
                    },
                    |n| n.saturating_sub(offset).min(8),
                );
                if full > 0 {
                    braille_cell(u8::try_from(full).unwrap_or(8))
                } else {
                    data.with(|p| match p.track {
                        BrailleTrack::Dots => '⣀',
                        BrailleTrack::Line => '─',
                        BrailleTrack::None => ' ',
                    })
                }
            })
        });
        let percent = move || value().map(|v| format!("{:.0}%", 100.0 * v / total()));
        let detail = move || {
            let mut words = percent().unwrap_or_default();
            if status() != ProgressDisplayStatus::Running {
                if !words.is_empty() {
                    words.push_str(", ");
                }
                words.push_str(status().word());
            }
            words
        };
        row(6.0)
            .named("braille-progress")
            .role(Role::ProgressIndicator)
            .aria_label(move || {
                Some(data.with(|p| {
                    if p.label.is_empty() {
                        "Progress".into()
                    } else {
                        p.label.clone()
                    }
                }))
            })
            .aria_value_range(move || {
                gui::ValueRange::default()
                    .min(0.0)
                    .max(f64::from(total()))
                    .now(value().map(f64::from))
                    .text(Some(detail()))
            })
            .child(text_bound(move || data.with(|p| p.label.clone())))
            .child(
                text_bound(move || art.get())
                    .aria_hidden(true)
                    .font_family(move || c.mono())
                    .text_color(move || match status() {
                        ProgressDisplayStatus::Failed => c.get().status.red.fg,
                        ProgressDisplayStatus::Done => c.get().status.green.fg,
                        _ => c.get().accent,
                    }),
            )
            .child(show(
                move || data.with(|p| p.show_value) || status() != ProgressDisplayStatus::Running,
                move || {
                    div().child(text_bound(move || {
                        if data.with(|p| p.show_value) {
                            detail()
                        } else {
                            status().word().into()
                        }
                    }))
                },
            ))
    })
    .into_element()
}
