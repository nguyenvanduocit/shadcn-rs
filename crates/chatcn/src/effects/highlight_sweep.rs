//! Mark the boxes of a supported phrase in reading order.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{size, tween, unit};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::{Bind, Div, Interaction, PathBuilder, div, text_bound};

/// A line box measured relative to the phrase.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HighlightLine {
    /// Horizontal offset.
    pub x: f32,
    /// Vertical offset.
    pub y: f32,
    /// Line width in pixels.
    pub width: f32,
    /// Line height in pixels.
    pub height: f32,
}
/// Marker palette.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HighlightTone {
    /// Theme accent.
    #[default]
    Accent,
    /// Amber.
    Amber,
    /// Neutral ink.
    Neutral,
}
/// Placement with respect to the phrase.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HighlightVariant {
    /// Behind the full height of the line.
    #[default]
    Marker,
    /// Below the baseline.
    Underline,
}
/// Shared selected phrase for a set of triggers and highlights.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct HighlightSweepGroup(gui::component::once::UseModel<Option<String>>);
impl HighlightSweepGroup {
    /// Create one group in the owner's setup.
    pub fn new(binding: Bind<Option<String>>) -> Self {
        Self(once::use_model(binding))
    }
    /// Read the phrase name selected by a trigger.
    pub fn active(self) -> Option<String> {
        self.0.get().flatten()
    }
}

/// Attach pointer and focus activation to an existing citation or link.
pub fn highlight_sweep_trigger(div: Div, group: HighlightSweepGroup, id: impl Into<String>) -> Div {
    let id = id.into();
    let i = Interaction::new();
    gui::watch(
        move || i.hovered() || i.focused(),
        move |active, _| {
            if *active {
                group.0.set(Some(id.clone()));
            } else if group.0.get_untracked().flatten().as_ref() == Some(&id) {
                group.0.set(None);
            }
        },
    );
    div.interaction(i)
}

/// Inputs to [highlight_sweep].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct HighlightSweepProps {
    /// text.
    pub text: String,
    /// active.
    pub active: bool,
    /// id.
    pub id: String,
    /// group.
    pub group: Option<HighlightSweepGroup>,
    /// boxes.
    pub boxes: Vec<HighlightLine>,
    /// tone.
    pub tone: HighlightTone,
    /// variant.
    pub variant: HighlightVariant,
    /// speed.
    pub speed: f32,
    /// rtl.
    pub rtl: bool,
    /// reduced motion.
    pub reduced_motion: Option<bool>,
}

impl Default for HighlightSweepProps {
    fn default() -> Self {
        Self {
            text: Default::default(),
            active: Default::default(),
            id: Default::default(),
            group: Default::default(),
            boxes: Default::default(),
            tone: Default::default(),
            variant: Default::default(),
            speed: 900.0,
            rtl: Default::default(),
            reduced_motion: Default::default(),
        }
    }
}

impl HighlightSweepProps {
    /// Set text.
    #[must_use]
    pub fn text(mut self, value: String) -> Self {
        self.text = value;
        self
    }

    /// Set active.
    #[must_use]
    pub fn active(mut self, value: bool) -> Self {
        self.active = value;
        self
    }

    /// Set id.
    #[must_use]
    pub fn id(mut self, value: String) -> Self {
        self.id = value;
        self
    }

    /// Set group.
    #[must_use]
    pub fn group(mut self, value: Option<HighlightSweepGroup>) -> Self {
        self.group = value;
        self
    }

    /// Set boxes.
    #[must_use]
    pub fn boxes(mut self, value: Vec<HighlightLine>) -> Self {
        self.boxes = value;
        self
    }

    /// Set tone.
    #[must_use]
    pub fn tone(mut self, value: HighlightTone) -> Self {
        self.tone = value;
        self
    }

    /// Set variant.
    #[must_use]
    pub fn variant(mut self, value: HighlightVariant) -> Self {
        self.variant = value;
        self
    }

    /// Set speed.
    #[must_use]
    pub fn speed(mut self, value: f32) -> Self {
        self.speed = value;
        self
    }

    /// Set rtl.
    #[must_use]
    pub fn rtl(mut self, value: bool) -> Self {
        self.rtl = value;
        self
    }

    /// Set reduced motion.
    #[must_use]
    pub fn reduced_motion(mut self, value: Option<bool>) -> Self {
        self.reduced_motion = value;
        self
    }
}

/// Mark the boxes of a supported phrase in reading order.
pub fn highlight_sweep<M>(props: impl IntoValue<HighlightSweepProps, M>) -> Element {
    let props: Value<HighlightSweepProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let measured = gui::Signal::new(None::<HighlightLine>);
        let active =
            move || data.with(|p| p.active || p.group.and_then(HighlightSweepGroup::active).as_ref() == Some(&p.id));
        let lines = Computed::new(move || {
            data.with(|p| {
                if p.boxes.is_empty() {
                    measured.get().into_iter().collect()
                } else {
                    p.boxes.clone()
                }
            })
        });
        let reduced = move || data.with(|p| p.reduced_motion).unwrap_or_else(crate::motion::reduced);
        let line_time = move |width| (width / size(data.with(|p| p.speed), 900.0)).clamp(0.09, 0.42);
        let seconds = move || {
            if active() && !reduced() {
                lines.with(|l| {
                    l.iter()
                        .filter(|b| b.width.is_finite() && b.width > 0.0)
                        .map(|b| line_time(b.width))
                        .sum()
                })
            } else {
                crate::motion::FAST
            }
        };
        let phase = tween(active, seconds, true);
        div()
            .named("highlight-sweep")
            .position(Position::Relative)
            .child(
                canvas(move || {
                    let t = phase();
                    let active = active();
                    let reduced = reduced();
                    let alpha = if active { if reduced { t } else { 1.0 } } else { 1.0 - t };
                    if alpha <= 0.0 {
                        return Vec::new();
                    }
                    let mut walk = t * seconds();
                    lines.with(|lines| {
                        data.with(|p| {
                            let ink = match p.tone {
                                HighlightTone::Accent => c.get().accent,
                                HighlightTone::Amber => c.get().status.amber.fg,
                                HighlightTone::Neutral => c.get().fg_muted,
                            };
                            lines
                                .iter()
                                .filter_map(|b| {
                                    if !b.x.is_finite()
                                        || !b.y.is_finite()
                                        || !b.width.is_finite()
                                        || !b.height.is_finite()
                                        || b.width <= 0.0
                                        || b.height <= 0.0
                                    {
                                        return None;
                                    }
                                    let span = line_time(b.width);
                                    let width = b.width * if active && !reduced { unit(walk / span) } else { 1.0 };
                                    walk = (walk - span).max(0.0);
                                    let left = if p.rtl { b.x + b.width - width } else { b.x };
                                    let (top, height) = if p.variant == HighlightVariant::Underline {
                                        (b.y + b.height - 2.0, 2.0)
                                    } else {
                                        (b.y, b.height)
                                    };
                                    Some(PathBuilder::rect(left, top, width, height).fill(ink.opacity(alpha * 0.28)))
                                })
                                .collect()
                        })
                    })
                })
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .width(pct(100.0))
                .height(pct(100.0))
                .aria_hidden(true),
            )
            .child(
                div()
                    .on_measured(move |gui::Placed { bounds: b, .. }| {
                        measured.set(Some(HighlightLine {
                            x: 0.0,
                            y: 0.0,
                            width: b.width,
                            height: b.height,
                        }))
                    })
                    .child(text_bound(move || data.with(|p| p.text.clone()))),
            )
    })
    .into_element()
}
