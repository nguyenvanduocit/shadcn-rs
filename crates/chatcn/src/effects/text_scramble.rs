//! Decode a heading into its final letters.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::visible;
use gui::{Interaction, Role, Signal, clock, div, text_bound};
use std::time::Duration;

/// Which event runs the decode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrambleTrigger {
    /// Run on mount and value changes.
    #[default]
    Mount,
    /// Run when a pointer enters or focus arrives.
    Hover,
    /// Run when the play key changes.
    Manual,
}
/// The temporary glyph alphabet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ScrambleGlyphs {
    /// Letters and digits.
    #[default]
    Alnum,
    /// Programming punctuation.
    Code,
    /// Block drawing characters.
    Blocks,
    /// Caller-provided alphabet.
    Custom(String),
}
impl ScrambleGlyphs {
    fn alphabet(&self) -> &str {
        match self {
            Self::Alnum => "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
            Self::Code => "<>{}[]=+-_*#/\\",
            Self::Blocks => "░▒▓█▌▐▖▗",
            Self::Custom(custom) => custom,
        }
    }
}
/// Semantic kind of the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrambleElement {
    /// Inline text.
    #[default]
    Span,
    /// Level-one heading.
    H1,
    /// Level-two heading.
    H2,
    /// Level-three heading.
    H3,
    /// Paragraph.
    Paragraph,
    /// Code.
    Code,
}

fn step_scramble(
    data: Computed<TextScrambleProps>,
    remaining: Signal<u16>,
    display: Signal<String>,
    timer: Signal<Option<clock::TimerId>>,
) {
    let p = data.get_untracked();
    let left = remaining.get_untracked();
    if left == 0 || !gui::untrack(visible) || gui::untrack(crate::motion::reduced) {
        display.set(p.text);
        timer.set(None);
        return;
    }
    let total = usize::from(p.ticks.max(1));
    let chars = p.text.chars().count();
    let known = chars
        .saturating_mul(total.saturating_sub(usize::from(left)))
        .checked_div(total)
        .unwrap_or(chars);
    let alphabet = p.glyphs.alphabet().chars().collect::<Vec<_>>();
    let count = u64::try_from(alphabet.len()).unwrap_or(u64::MAX);
    let text = p
        .text
        .chars()
        .enumerate()
        .map(|(n, ch)| {
            if n < known || ch.is_whitespace() || count == 0 {
                ch
            } else {
                usize::try_from(gui::random::below(count))
                    .ok()
                    .and_then(|i| alphabet.get(i))
                    .copied()
                    .unwrap_or(ch)
            }
        })
        .collect();
    display.set(text);
    remaining.set(left.saturating_sub(1));
    timer.set(Some(clock::after(
        Duration::from_millis(u64::from(p.tick_ms.max(1))),
        move || {
            step_scramble(data, remaining, display, timer);
        },
    )));
}

/// Inputs to [text_scramble].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TextScrambleProps {
    /// text.
    pub text: String,
    /// trigger.
    pub trigger: ScrambleTrigger,
    /// play key.
    pub play_key: u64,
    /// glyphs.
    pub glyphs: ScrambleGlyphs,
    /// tick ms.
    pub tick_ms: u16,
    /// ticks.
    pub ticks: u16,
    /// element.
    pub element: ScrambleElement,
}

impl Default for TextScrambleProps {
    fn default() -> Self {
        Self {
            text: Default::default(),
            trigger: Default::default(),
            play_key: Default::default(),
            glyphs: Default::default(),
            tick_ms: 40,
            ticks: 18,
            element: Default::default(),
        }
    }
}

impl TextScrambleProps {
    /// Set text.
    #[must_use]
    pub fn text(mut self, value: String) -> Self {
        self.text = value;
        self
    }

    /// Set trigger.
    #[must_use]
    pub fn trigger(mut self, value: ScrambleTrigger) -> Self {
        self.trigger = value;
        self
    }

    /// Set play key.
    #[must_use]
    pub fn play_key(mut self, value: u64) -> Self {
        self.play_key = value;
        self
    }

    /// Set glyphs.
    #[must_use]
    pub fn glyphs(mut self, value: ScrambleGlyphs) -> Self {
        self.glyphs = value;
        self
    }

    /// Set tick ms.
    #[must_use]
    pub fn tick_ms(mut self, value: u16) -> Self {
        self.tick_ms = value;
        self
    }

    /// Set ticks.
    #[must_use]
    pub fn ticks(mut self, value: u16) -> Self {
        self.ticks = value;
        self
    }

    /// Set element.
    #[must_use]
    pub fn element(mut self, value: ScrambleElement) -> Self {
        self.element = value;
        self
    }
}

/// Decode a heading into its final letters.
pub fn text_scramble<M>(props: impl IntoValue<TextScrambleProps, M>) -> Element {
    let props: Value<TextScrambleProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = crate::theme::use_chatcn();
        let interaction = Interaction::new();
        let remaining = Signal::new(0_u16);
        let display = Signal::new(String::new());
        let timer = Signal::new(None::<clock::TimerId>);
        let restart = move || {
            if let Some(old) = timer.get_untracked() {
                clock::cancel(old);
            }
            remaining.set(data.with_untracked(|p| p.ticks));
            step_scramble(data, remaining, display, timer);
        };
        gui::component::on_mounted(move || {
            if data.with_untracked(|p| p.trigger == ScrambleTrigger::Mount) {
                restart();
            }
        });
        gui::watch(
            move || data.with(|p| (p.text.clone(), p.play_key, p.trigger)),
            move |now, old| {
                if now.2 == ScrambleTrigger::Mount || now.2 == ScrambleTrigger::Manual && now.1 != old.1 {
                    restart();
                } else if now.0 != old.0 {
                    if let Some(old) = timer.get_untracked() {
                        clock::cancel(old);
                    }
                    timer.set(None);
                    display.set(now.0.clone());
                }
            },
        );
        gui::watch(
            move || interaction.hovered() || interaction.focused(),
            move |inside, _| {
                if *inside && data.with_untracked(|p| p.trigger == ScrambleTrigger::Hover) {
                    restart();
                }
            },
        );
        gui::watch(
            move || crate::motion::reduced() || !visible(),
            move |still, _| {
                if *still {
                    if let Some(old) = timer.get_untracked() {
                        clock::cancel(old);
                    }
                    timer.set(None);
                }
            },
        );
        let running = move || timer.with(Option::is_some) && !crate::motion::reduced();
        div()
            .named("text-scramble")
            .position(Position::Relative)
            .interaction(interaction)
            .focusable()
            .tab_stop(move || data.with(|p| p.trigger == ScrambleTrigger::Hover))
            .role(move || {
                data.with(|p| match p.element {
                    ScrambleElement::H1 | ScrambleElement::H2 | ScrambleElement::H3 => Role::Heading,
                    ScrambleElement::Paragraph => Role::Paragraph,
                    _ => Role::GenericContainer,
                })
            })
            .aria_level(move || {
                data.with(|p| match p.element {
                    ScrambleElement::H2 => 2,
                    ScrambleElement::H3 => 3,
                    _ => 1,
                })
            })
            .font_family(move || c.mono())
            .overflow(Overflow::Hidden)
            .child(
                text_bound(move || data.with(|p| p.text.clone()))
                    .text_color(move || if running() { gui::Color::TRANSPARENT } else { c.get().fg }),
            )
            .child(
                text_bound(move || if running() { display.get() } else { String::new() })
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .left(0.0)
                    .right(0.0)
                    .top(0.0),
            )
    })
    .into_element()
}
