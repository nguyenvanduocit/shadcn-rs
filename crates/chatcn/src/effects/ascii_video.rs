//! Turn each decoded frame into a selectable character grid.

use super::line_draw_reveal::{count_length, pixel_count};
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::dither_video::{VideoEffectInput, video_view};
use super::line_draw_reveal::{picture, size, unit};
use super::pixel_image::corrected;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Bind, Color, text_bound};

/// A long character ramp ordered by ink density.
pub const ASCII_FINE_RAMP: &str = " .'`^\",:;Il!i~+_-?][}{1)(|\\/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$";

/// Provide glyph handling for this component.
pub(super) fn glyph(ramp: &[char], value: f32) -> char {
    let last = ramp.len().saturating_sub(1);
    let index = pixel_count(unit(value) * count_length(last));
    usize::try_from(index)
        .ok()
        .and_then(|i| ramp.get(i))
        .copied()
        .unwrap_or(' ')
}

/// Provide text grid handling for this component.
pub(super) fn text_grid(cols: u16, rows: u16, mut at: impl FnMut(u16, u16) -> char) -> String {
    let mut text = String::new();
    for y in 0..rows {
        if y > 0 {
            text.push('\n');
        }
        for x in 0..cols {
            text.push(at(x, y));
        }
    }
    text
}

/// Inputs to [ascii_video].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct AsciiVideoProps {
    /// video.
    pub video: VideoEffectInput,
    /// paused.
    pub paused: Bind<bool>,
    /// pause control.
    pub pause_control: bool,
    /// label.
    pub label: String,
    /// mirror.
    pub mirror: Option<bool>,
    /// aspect ratio.
    pub aspect_ratio: f32,
    /// width.
    pub width: f32,
    /// columns.
    pub columns: u16,
    /// ramp.
    pub ramp: String,
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
    /// contrast.
    pub contrast: f32,
    /// brightness.
    pub brightness: f32,
    /// invert.
    pub invert: bool,
    /// auto levels.
    pub auto_levels: bool,
    /// selectable.
    pub selectable: bool,
    /// fps.
    pub fps: u8,
}

impl Default for AsciiVideoProps {
    fn default() -> Self {
        Self {
            video: Default::default(),
            paused: Default::default(),
            pause_control: true,
            label: Default::default(),
            mirror: Default::default(),
            aspect_ratio: 1.7777778,
            width: 360.0,
            columns: 80,
            ramp: " .:-=+*#%@".into(),
            ink: Default::default(),
            paper: Default::default(),
            contrast: 1.2,
            brightness: Default::default(),
            invert: Default::default(),
            auto_levels: true,
            selectable: true,
            fps: 20,
        }
    }
}

impl AsciiVideoProps {
    /// Set video.
    #[must_use]
    pub fn video(mut self, value: VideoEffectInput) -> Self {
        self.video = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: Bind<bool>) -> Self {
        self.paused = value;
        self
    }

    /// Set pause control.
    #[must_use]
    pub fn pause_control(mut self, value: bool) -> Self {
        self.pause_control = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set mirror.
    #[must_use]
    pub fn mirror(mut self, value: Option<bool>) -> Self {
        self.mirror = value;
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

    /// Set columns.
    #[must_use]
    pub fn columns(mut self, value: u16) -> Self {
        self.columns = value;
        self
    }

    /// Set ramp.
    #[must_use]
    pub fn ramp(mut self, value: String) -> Self {
        self.ramp = value;
        self
    }

    /// Set ink.
    #[must_use]
    pub fn ink(mut self, value: Option<Color>) -> Self {
        self.ink = value;
        self
    }

    /// Set paper.
    #[must_use]
    pub fn paper(mut self, value: Option<Color>) -> Self {
        self.paper = value;
        self
    }

    /// Set contrast.
    #[must_use]
    pub fn contrast(mut self, value: f32) -> Self {
        self.contrast = value;
        self
    }

    /// Set brightness.
    #[must_use]
    pub fn brightness(mut self, value: f32) -> Self {
        self.brightness = value;
        self
    }

    /// Set invert.
    #[must_use]
    pub fn invert(mut self, value: bool) -> Self {
        self.invert = value;
        self
    }

    /// Set auto levels.
    #[must_use]
    pub fn auto_levels(mut self, value: bool) -> Self {
        self.auto_levels = value;
        self
    }

    /// Set selectable.
    #[must_use]
    pub fn selectable(mut self, value: bool) -> Self {
        self.selectable = value;
        self
    }

    /// Set fps.
    #[must_use]
    pub fn fps(mut self, value: u8) -> Self {
        self.fps = value;
        self
    }
}

/// Turn each decoded frame into a selectable character grid.
pub fn ascii_video<M>(props: impl IntoValue<AsciiVideoProps, M>) -> Element {
    let props: Value<AsciiVideoProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
        let view = video_view(
            move || data.with(|p| p.video.clone()),
            paused,
            move || data.with(|p| p.pause_control),
            move || data.with(|p| p.fps),
            "ascii-video-pause",
        );
        let width = move || size(data.with(|p| p.width), 360.0);
        let height = move || width() / size(data.with(|p| p.aspect_ratio), 16.0 / 9.0);
        let frame = view.frame;
        let cols = move || data.with(|p| p.columns.clamp(4, 240));
        let font = move || width() / f32::from(cols()) / 0.6;
        let samples = Computed::new(move || {
            frame.with(|frame| {
                let Some(frame) = frame else { return (0, 0, Vec::new()) };
                let cols = cols();
                let rows = u16::try_from(pixel_count((height() / font()).floor()))
                    .unwrap_or(1)
                    .clamp(1, 240);
                let values = (0..rows)
                    .flat_map(|y| (0..cols).map(move |x| frame.cell(x, y, cols, rows)))
                    .collect::<Vec<_>>();
                (cols, rows, values)
            })
        });
        let levels = gui::Signal::new((0.0_f32, 1.0_f32));
        gui::watch(
            move || {
                samples.with(|(_, _, v)| {
                    v.iter()
                        .fold((1.0_f32, 0.0_f32), |(min, max), v| (min.min(*v), max.max(*v)))
                })
            },
            move |(lo, hi), _| {
                let (a, b) = levels.get_untracked();
                if hi - lo > 0.05 {
                    levels.set(((lo - a).mul_add(0.2, a), (hi - b).mul_add(0.2, b)));
                }
            },
        );
        let rendered = Computed::new(move || {
            samples.with(|(cols, rows, values)| {
                data.with(|p| {
                    let ramp = if p.ramp.is_empty() { " .:-=+*#%@" } else { &p.ramp };
                    let ramp = ramp.chars().collect::<Vec<_>>();
                    let mirrored = p.mirror.unwrap_or(p.video.camera);
                    let (low, high) = if p.auto_levels { levels.get() } else { (0.0, 1.0) };
                    text_grid(*cols, *rows, |x, y| {
                        let x = if mirrored {
                            cols.saturating_sub(x).saturating_sub(1)
                        } else {
                            x
                        };
                        let index = usize::from(y)
                            .saturating_mul(usize::from(*cols))
                            .saturating_add(usize::from(x));
                        let raw = values.get(index).copied().unwrap_or(0.0);
                        let v = (raw - low) / (high - low).max(0.05);
                        glyph(&ramp, corrected(v, p.contrast, p.brightness, p.invert))
                    })
                })
            })
        });
        let playing = view.playing;
        picture("ascii-video", move || data.with(|p| p.label.clone()))
            .width(width)
            .height(height)
            .background(move || data.with(|p| p.paper.unwrap_or_else(|| c.get().bg)))
            .overflow(Overflow::Hidden)
            .child(show(
                move || frame.with(Option::is_some),
                move || {
                    text_bound(move || rendered.get())
                        .named("ascii-video-glyphs")
                        .font_family(move || c.mono())
                        .text_size(font)
                        .line_height(move || LineHeight::Px(font()))
                        .text_color(move || data.with(|p| p.ink.unwrap_or_else(|| c.get().fg)))
                        .aria_hidden(true)
                        .animation(crate::motion::fade_in(crate::motion::DISCLOSE))
                },
            ))
            .child(show(
                move || frame.with(Option::is_some) && !playing.get() && data.with(|p| p.selectable),
                move || {
                    let value = gui::Signal::new(String::new());
                    gui::reactive::Effect::new(move || {
                        let next = rendered.get();
                        gui::untrack(|| value.set(next));
                    });
                    shadcn::textarea()
                        .model(value)
                        .read_only(true)
                        .named("ascii-video-selectable")
                        .width(width)
                        .height(height())
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(0.0)
                        .font_family(move || c.mono())
                        .text_size(font)
                        .line_height(move || LineHeight::Px(font()))
                        .background(move || data.with(|p| p.paper.unwrap_or_else(|| c.get().bg)))
                        .map(|field| field.aria_hidden(true))
                },
            ))
            .child(view.controls)
    })
    .into_element()
}
