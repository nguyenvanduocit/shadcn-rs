//! Reasoning: the model's reasoning behind one quiet line. While it streams the line says Thinking (the kit's one
//! shimmer) with a live timer and a summary of where the thought is (the latest `**Heading**`, or the first
//! sentence of the latest paragraph); once done, Thought for 12 s. Collapsed by default and never closed on a
//! timer: opened while the model thinks, it stays open, its body scrolling in a capped box that follows the
//! bottom until the reader scrolls up.
//!
//! Reasoning the provider encrypted keeps its duration and says why there is nothing to read. The header is a
//! disclosure button; the timer is not announced each second, but when thinking ends a polite live region says
//! "Thought for 12 seconds" once.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Icon, Model, Role, ScrollHandle, Signal, div, icon, text, text_bound,
};
use shadcn::{CollapsibleOptions, ShimmerExt, collapsible};

use crate::agents::glyphs;
use crate::agents::parts::{announcer, format_step_duration, live_seconds, use_step_clock};
use crate::contract::{ChatcnPart, TextState};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Whether the reasoning is still arriving.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReasoningState {
    /// More is coming: Thinking.
    Streaming,
    /// Complete: Thought for 12 s.
    #[default]
    Done,
}

/// Inline on a trace rail, a card on its own, or minimal inside prose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReasoningVariant {
    /// On a trace rail: a glyph, the line, and the body behind a rule.
    #[default]
    Inline,
    /// A bordered card.
    Card,
    /// Words and a small chevron, for prose.
    Minimal,
}

/// What a reasoning block shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ReasoningProps {
    /// The reasoning so far; `**Heading**` lines become headings.
    pub text: String,
    /// Streaming or done.
    pub state: ReasoningState,
    /// When it started on `gui::clock`; when it started streaming here when `None`.
    pub started_at: Option<Duration>,
    /// How long it took; measured when `None`.
    pub duration: Option<Duration>,
    /// The line beside Thinking; read from the text when `None`.
    pub summary: Option<String>,
    /// No line beside Thinking.
    pub hide_summary: bool,
    /// The provider hid the reasoning.
    pub redacted: bool,
    /// Inline, card or minimal.
    pub variant: ReasoningVariant,
}

impl ReasoningProps {
    setters!(
        text: String,
        state: ReasoningState,
        started_at: Option<Duration>,
        duration: Option<Duration>,
        summary: Option<String>,
        hide_summary: bool,
        redacted: bool,
        variant: ReasoningVariant,
    );

    /// Reasoning `text` in `state`.
    #[must_use]
    pub fn new(text: impl Into<String>, state: ReasoningState) -> Self {
        Self {
            text: text.into(),
            state,
            ..Self::default()
        }
    }

    /// The props of a reasoning part: its text and whether it still streams. Another part gives the default.
    #[must_use]
    pub fn from_part(part: &ChatcnPart) -> Self {
        match part {
            ChatcnPart::Reasoning { text, state } => Self::new(
                text.clone(),
                if *state == TextState::Streaming {
                    ReasoningState::Streaming
                } else {
                    ReasoningState::Done
                },
            ),
            _ => Self::default(),
        }
    }

    /// The line beside Thinking: [`Self::summary`], else the latest `**Heading**`, else the first sentence of the
    /// latest paragraph; nothing when hidden.
    #[must_use]
    pub fn shown_summary(&self) -> Option<String> {
        if self.hide_summary {
            return None;
        }
        self.summary.clone().or_else(|| summarize(&self.text))
    }
}

/// One block of the body.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Block {
    heading: bool,
    text: String,
}

/// The text as headings (`**Heading**` lines) and paragraphs (runs of other lines).
fn blocks(text: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut para = String::new();
    let flush = |para: &mut String, out: &mut Vec<Block>| {
        let t = para.trim();
        if !t.is_empty() {
            out.push(Block {
                heading: false,
                text: t.to_owned(),
            });
        }
        para.clear();
    };
    for line in text.lines() {
        let l = line.trim();
        if let Some(h) = heading(l) {
            flush(&mut para, &mut out);
            out.push(Block {
                heading: true,
                text: h.to_owned(),
            });
        } else if l.is_empty() {
            flush(&mut para, &mut out);
        } else {
            if !para.is_empty() {
                para.push(' ');
            }
            para.push_str(l);
        }
    }
    flush(&mut para, &mut out);
    out
}

/// `**Heading**` alone on a line.
fn heading(line: &str) -> Option<&str> {
    let inner = line.strip_prefix("**")?.strip_suffix("**")?;
    (!inner.is_empty() && !inner.contains("**")).then_some(inner.trim())
}

/// The latest heading, else the first sentence of the latest paragraph.
fn summarize(text: &str) -> Option<String> {
    let bs = blocks(text);
    if let Some(h) = bs.iter().rev().find(|b| b.heading) {
        return Some(h.text.clone());
    }
    let last = bs.last()?;
    let end = last
        .text
        .find(['.', '!', '?'])
        .map_or(last.text.len(), |i| i.saturating_add(1));
    last.text.get(..end).map(str::to_owned)
}

/// A reasoning block being built: collapsed by default; open is the caller's (`open`) or its own (`default_open`).
#[must_use]
pub struct Reasoning {
    props: Value<ReasoningProps>,
    open: Bind<bool>,
    body: Option<Rc<dyn Fn() -> Element>>,
}

/// A reasoning block showing `props` (a value, or a closure that reads the stream).
pub fn reasoning<M>(props: impl IntoValue<ReasoningProps, M>) -> Reasoning {
    Reasoning {
        props: props.into_value(),
        open: Bind::default(),
        body: None,
    }
}

impl Reasoning {
    /// Whether the body is open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// The body starts open (or not), kept by the block.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every change of the open state.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    /// A body of the caller's (markdown, say) in place of the text's headings and paragraphs.
    pub fn body<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.body = Some(Rc::new(move || f().into_element()));
        self
    }
}

/// The header's words once done: "Thought for 12 s", or "Thought" when no time is known.
fn thought(d: Option<Duration>) -> String {
    d.map_or_else(
        || "Thought".to_owned(),
        |d| format!("Thought for {}", format_step_duration(d, false)),
    )
}

impl IntoElement for Reasoning {
    fn into_element(self) -> Element {
        let Self { props, open, body } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let streaming = Computed::new(move || data.with(|p| p.state) == ReasoningState::Streaming);
            let variant = Computed::new(move || data.with(|p| p.variant));
            let clock = use_step_clock(move || streaming.get(), move || data.with(|p| p.started_at));
            let took = Computed::new(move || data.with(|p| p.duration).or_else(|| clock.took()));
            // Said once, when thinking ends here: a block that mounts done says nothing.
            let ended = Signal::new(false);
            let _end = gui::watch(move || streaming.get(), move |on, _| ended.set(!*on));
            let open = once::use_model(open);
            let is_open = move || open.get().unwrap_or(false);
            let i = Interaction::new();
            let minimal = move || variant.get() == ReasoningVariant::Minimal;
            let header = div()
                .named("reasoning-header")
                .interaction(i)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .height(move || match variant.get() {
                    ReasoningVariant::Card => 40.0,
                    ReasoningVariant::Inline => 32.0,
                    ReasoningVariant::Minimal => 24.0,
                })
                .padding_x(move || {
                    if variant.get() == ReasoningVariant::Card {
                        12.0
                    } else {
                        0.0
                    }
                })
                .radius(move || c.get().radius.sm)
                .cursor(Cursor::Pointer)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .text_size(move || if minimal() { 13.0 } else { 14.0 })
                .child(
                    icon(glyphs::reasoning())
                        .named("reasoning-glyph")
                        .size(14.0)
                        .flex_shrink(0.0)
                        .margin_left(move || {
                            if variant.get() == ReasoningVariant::Inline {
                                1.0
                            } else {
                                0.0
                            }
                        })
                        .display(move || if minimal() { Display::None } else { Display::Flex })
                        .text_color(move || c.get().fg_subtle),
                )
                .child(
                    show(
                        move || streaming.get(),
                        move || {
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .min_width(0.0)
                                .child(
                                    text("Thinking")
                                        .named("reasoning-thinking")
                                        .font_weight(500)
                                        .nowrap(true)
                                        .text_color(move || c.get().fg_muted)
                                        .shimmer(motion::shimmer()),
                                )
                                .child(
                                    text_bound(move || {
                                        let s = clock.seconds();
                                        if s == 0 { String::new() } else { live_seconds(s) }
                                    })
                                    .named("reasoning-timer")
                                    .role(Role::Timer)
                                    .text_size(12.0)
                                    .tabular_nums(true)
                                    .nowrap(true)
                                    .text_color(move || c.get().fg_subtle),
                                )
                                .child(
                                    text_bound(move || data.with(ReasoningProps::shown_summary).unwrap_or_default())
                                        .named("reasoning-summary")
                                        .text_size(13.0)
                                        .text_color(move || c.get().fg_subtle)
                                        .truncate(true)
                                        .min_width(0.0),
                                )
                        },
                    )
                    .or_else(move || {
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(
                                text_bound(move || thought(took.get()))
                                    .named("reasoning-thought")
                                    .font_weight(move || if minimal() { 400 } else { 500 })
                                    .tabular_nums(true)
                                    .nowrap(true)
                                    .text_color(move || c.get().fg_muted),
                            )
                            .child(show(
                                move || data.with(|p| p.redacted),
                                move || {
                                    div()
                                        .named("reasoning-redacted")
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .gap(4.0)
                                        .text_size(11.0)
                                        .icon_size(12.0)
                                        .text_color(move || c.get().fg_subtle)
                                        .child(icon(Icon::EyeOff))
                                        .child(text("Hidden by the provider"))
                                },
                            ))
                    }),
                )
                .child(div().flex_grow(move || if minimal() { 0.0 } else { 1.0 }))
                .child(
                    icon(Icon::ChevronDown)
                        .named("reasoning-chevron")
                        .size(14.0)
                        .flex_shrink(0.0)
                        .text_color(move || c.get().fg_subtle)
                        .rotate(move || match (minimal(), is_open()) {
                            (true, false) => -90.0,
                            (_, true) => 180.0,
                            (false, false) => 0.0,
                        })
                        .transition(Properties::TRANSFORM)
                        .duration_ms(motion::DISCLOSE * 1000.0)
                        .ease(motion::EASE_OUT),
                );
            let content = div()
                .named("reasoning-body")
                .animation(motion::fade_in(motion::DISCLOSE))
                .margin_left(move || {
                    if variant.get() == ReasoningVariant::Inline {
                        7.5
                    } else {
                        0.0
                    }
                })
                .padding_left(move || match variant.get() {
                    ReasoningVariant::Inline => 17.5,
                    ReasoningVariant::Card => 12.0,
                    ReasoningVariant::Minimal => 0.0,
                })
                .padding_right(move || {
                    if variant.get() == ReasoningVariant::Card {
                        12.0
                    } else {
                        0.0
                    }
                })
                .padding_bottom(move || {
                    if variant.get() == ReasoningVariant::Card {
                        12.0
                    } else {
                        4.0
                    }
                })
                .border_left(move || {
                    if variant.get() == ReasoningVariant::Inline {
                        1.0
                    } else {
                        0.0
                    }
                })
                .border_color(move || c.get().border)
                .child(match body {
                    Some(f) => once::component(move || f()).into_element(),
                    None => text_body(c, data, streaming).into_element(),
                });
            let shown = Bind::value(move || open.get().unwrap_or(false)).on_change(move |v| open.set(v));
            let block = collapsible(shown, CollapsibleOptions::default(), move |cx| {
                cx.column([cx.trigger(header), cx.content(content)])
            });
            div()
                .named("reasoning")
                .position(Position::Relative)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .border(move || {
                    if variant.get() == ReasoningVariant::Card {
                        1.0
                    } else {
                        0.0
                    }
                })
                .border_color(move || c.get().border)
                .radius(move || {
                    if variant.get() == ReasoningVariant::Card {
                        c.get().radius.lg
                    } else {
                        0.0
                    }
                })
                .background(move || (variant.get() == ReasoningVariant::Card).then(|| c.get().card))
                .child(block)
                .child(announcer("reasoning-done", move || {
                    (ended.get() && !streaming.get())
                        .then(|| format!("Thought for {} seconds", took.get().map_or(0, |d| d.as_secs())))
                }))
        })
        .into_element()
    }
}

/// The text as headings and paragraphs (or the redaction note), in a capped box that follows the bottom while it
/// streams, until the reader scrolls up.
fn text_body(c: ChatcnHandle, data: Computed<ReasoningProps>, streaming: Computed<bool>) -> Div {
    let parts = Computed::new(move || data.with(|p| blocks(&p.text)));
    let scroll = ScrollHandle::new();
    follow(scroll, move || streaming.get());
    div()
        .named("reasoning-text")
        .track_scroll(&scroll)
        .max_height(Length::Px(320.0))
        .overflow(Overflow::Scroll)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding_top(4.0)
        .text_size(13.0)
        .line_height(LineHeight::Px(20.0))
        .child(show(
            move || data.with(|p| p.redacted),
            move || {
                text(
                    "The provider hid this reasoning. It stays encrypted and returns to the model with the next turn, \
                     so the answer still builds on it.",
                )
                .named("reasoning-redacted-note")
                .text_color(move || c.get().fg_muted)
            },
        ))
        .child(each(
            move || (0..parts.with(Vec::len)).collect::<Vec<usize>>(),
            |i| *i,
            move |row| {
                let at = row.key();
                let block = Computed::new(move || parts.with(|b| b.get(at).cloned()));
                let is_heading = move || block.with(|b| b.as_ref().is_some_and(|b| b.heading));
                text_bound(move || block.with(|b| b.as_ref().map(|b| b.text.clone()).unwrap_or_default()))
                    .named("reasoning-block")
                    .font_weight(move || if is_heading() { 500 } else { 400 })
                    .text_color(move || if is_heading() { c.get().fg } else { c.get().fg_muted })
            },
        ))
}

/// Follow the bottom while the reader is there: content that grows while it follows scrolls to the end; a scroll up
/// lets go, and coming back to the bottom follows again.
fn follow(scroll: ScrollHandle, streaming: impl Fn() -> bool + 'static) {
    let following = Signal::new(true);
    let last_max = Signal::new(0.0_f32);
    scroll.on_layout(move |l| {
        let max = l.max.1;
        let at_bottom = l.offset.1 >= max - 2.0;
        let grew = max > last_max.get_untracked() + 0.5;
        last_max.set(max);
        if !grew {
            following.set(at_bottom);
            return false;
        }
        if following.get_untracked() && gui::untrack(&streaming) && !at_bottom {
            scroll.scroll_to((0.0, f32::MAX));
            return true;
        }
        false
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_is_the_latest_heading_or_the_first_sentence_of_the_latest_paragraph() {
        assert_eq!(
            summarize("**Reading the layout**\nIt awaits."),
            Some("Reading the layout".to_owned())
        );
        assert_eq!(
            summarize("First idea. More.\n\nThe cache helps. It is cheap."),
            Some("The cache helps.".to_owned())
        );
        assert_eq!(summarize(""), None);
        let b = blocks("**A**\none\ntwo\n\nthree");
        assert_eq!(b.len(), 3);
        assert!(b.first().is_some_and(|b| b.heading));
        assert_eq!(b.get(1).map(|b| b.text.as_str()), Some("one two"));
    }
}
