//! Roll a changed label without remounting its reading layer.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::tween;
use gui::{Live, Signal, div, text_bound};

/// The exit direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextRollDirection {
    /// Out through the top, in from the bottom.
    #[default]
    Up,
    /// Out through the bottom, in from the top.
    Down,
}

/// Inputs to [text_roll].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TextRollProps {
    /// value.
    pub value: String,
    /// direction.
    pub direction: TextRollDirection,
    /// duration ms.
    pub duration_ms: u16,
    /// announce.
    pub announce: bool,
    /// instant.
    pub instant: bool,
}

impl Default for TextRollProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            direction: Default::default(),
            duration_ms: 150,
            announce: Default::default(),
            instant: Default::default(),
        }
    }
}

impl TextRollProps {
    /// Set value.
    #[must_use]
    pub fn value(mut self, value: String) -> Self {
        self.value = value;
        self
    }

    /// Set direction.
    #[must_use]
    pub fn direction(mut self, value: TextRollDirection) -> Self {
        self.direction = value;
        self
    }

    /// Set duration ms.
    #[must_use]
    pub fn duration_ms(mut self, value: u16) -> Self {
        self.duration_ms = value;
        self
    }

    /// Set announce.
    #[must_use]
    pub fn announce(mut self, value: bool) -> Self {
        self.announce = value;
        self
    }

    /// Set instant.
    #[must_use]
    pub fn instant(mut self, value: bool) -> Self {
        self.instant = value;
        self
    }
}

/// Roll a changed label without remounting its reading layer.
pub fn text_roll<M>(props: impl IntoValue<TextRollProps, M>) -> Element {
    let props: Value<TextRollProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let value = move || data.with(|p| p.value.clone());
        let outgoing = Signal::new(String::new());
        let seconds = move || {
            data.with(|p| {
                if p.instant {
                    0.0
                } else {
                    f32::from(p.duration_ms) / 1_000.0
                }
            })
        };
        let phase = tween(value, seconds, false);
        gui::watch(value, move |_, old| outgoing.set(old.clone()));
        let shifted = move || {
            if data.with(|p| p.direction == TextRollDirection::Up) {
                15.0
            } else {
                -15.0
            }
        };
        let ease = move || {
            let p = phase();
            1.0 - (1.0 - p).powi(3)
        };
        div()
            .named("text-roll")
            .position(Position::Relative)
            .overflow(Overflow::Hidden)
            .aria_live(move || {
                if data.with(|p| p.announce) {
                    Live::Polite
                } else {
                    Live::Off
                }
            })
            .child(
                text_bound(value)
                    .opacity(move || if crate::motion::reduced() { 1.0 } else { ease() })
                    .translate_y(move || {
                        Calc::px(if crate::motion::reduced() {
                            0.0
                        } else {
                            shifted() * (1.0 - ease())
                        })
                    }),
            )
            .child(
                text_bound(move || outgoing.get())
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .aria_hidden(true)
                    .opacity(move || {
                        if crate::motion::reduced() || seconds() <= 0.0 {
                            0.0
                        } else {
                            (1.0 - ease() / 0.75).max(0.0)
                        }
                    })
                    .translate_y(move || Calc::px(-shifted() * ease())),
            )
    })
    .into_element()
}
