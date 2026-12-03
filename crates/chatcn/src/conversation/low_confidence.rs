//! Low confidence (Pro): the parts of an answer the model is unsure about, marked quietly. A marked part has a soft
//! dotted rule under it in a faint gray (no colour, no icon); pointing at it or focusing it opens a small card with
//! the reason and, when given, a way to check. The summary line under the answer counts the marked parts ("2 parts
//! may need checking"); pointing at it lights every part at once, and Review steps focus through them in reading
//! order, opening each reason in turn. With the markings off the answer is plain text, and a button turns them on.
//!
//! Each marked part is a Tab stop described by its reason, so a reader hears the reason on focus, not inline.
//! Escape closes the card. The card grows from the text in 150 ms and closes in 100 ms; opened from the keyboard it
//! appears without motion. The rule and the highlight change colour only.

use std::time::Duration;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Color, Div, Element, Icon, Interaction, Model, Path, Role, Side, SideAlign, Signal, div, figures,
    icon, text, text_bound,
};
use primitives::hover_card::{HoverCard, HoverCardOptions};
use primitives::popper::Popper;
use primitives::presence::Presence;
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::conversation::parts::call;
use crate::conversation::streaming_caret::{CaretStatus, StreamingCaretProps, streaming_caret};
use crate::motion;
use crate::primitives::popup_surface;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How long a pointer rests on a marked part before its reason opens.
const OPEN_DELAY: Duration = Duration::from_millis(200);
/// How long the reason stays after the pointer leaves.
const CLOSE_DELAY: Duration = Duration::from_millis(150);
/// The reason card's enter and exit, seconds.
const CARD_IN: f32 = 0.15;
const CARD_OUT: f32 = 0.1;

/// A way to check an unsure part, under its reason.
#[derive(Clone)]
pub struct UnsureAction {
    /// What the button says, as "Open page 1".
    pub label: String,
    on_press: Callback<()>,
}

impl UnsureAction {
    /// A button saying `label` that calls `f`.
    pub fn new(label: impl Into<String>, f: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            on_press: Callback::new(move |()| f()),
        }
    }
}

impl PartialEq for UnsureAction {
    fn eq(&self, other: &Self) -> bool {
        self.label == other.label
    }
}

impl Eq for UnsureAction {}

impl std::fmt::Debug for UnsureAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnsureAction").field("label", &self.label).finish()
    }
}

/// A part the model is unsure about: its words, why, a title and a way to check.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Unsure {
    /// The words in the answer.
    pub text: String,
    /// Why: what conflicts or what could not be checked.
    pub reason: String,
    /// The card's title; the labels' `title` when `None`.
    pub title: Option<String>,
    /// A way to check, under the reason.
    pub action: Option<UnsureAction>,
}

impl Unsure {
    /// `text`, unsure because of `reason`.
    pub fn new(text: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            reason: reason.into(),
            title: None,
            action: None,
        }
    }

    setters!(title: Option<String>, action: Option<UnsureAction>);
}

/// A run of an answer: plain words or an unsure part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LowConfidencePart {
    /// Words the model stands by.
    Text(String),
    /// Words it is unsure about.
    Unsure(Unsure),
}

impl LowConfidencePart {
    /// Plain words.
    pub fn text(words: impl Into<String>) -> Self {
        Self::Text(words.into())
    }

    /// An unsure part.
    #[must_use]
    pub fn unsure(part: Unsure) -> Self {
        Self::Unsure(part)
    }
}

/// How many parts of `parts` are unsure.
#[must_use]
pub fn unsure_count(parts: &[LowConfidencePart]) -> usize {
    parts
        .iter()
        .filter(|p| matches!(p, LowConfidencePart::Unsure(_)))
        .count()
}

/// Every string the element says; `{n}` stands for the count.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LowConfidenceLabels {
    /// The card's title when a part has none: "Not sure about this".
    pub title: String,
    /// "{n} part may need checking".
    pub count_one: String,
    /// "{n} parts may need checking".
    pub count_other: String,
    /// "Review".
    pub review: String,
    /// "Next", once Review has started.
    pub next: String,
    /// "Show markings", with the markings off.
    pub show_markings: String,
}

impl Default for LowConfidenceLabels {
    fn default() -> Self {
        Self {
            title: "Not sure about this".to_owned(),
            count_one: "{n} part may need checking".to_owned(),
            count_other: "{n} parts may need checking".to_owned(),
            review: "Review".to_owned(),
            next: "Next".to_owned(),
            show_markings: "Show markings".to_owned(),
        }
    }
}

impl LowConfidenceLabels {
    setters!(
        title: String,
        count_one: String,
        count_other: String,
        review: String,
        next: String,
        show_markings: String,
    );

    /// The summary for `n` parts, with a no-break space after the number.
    #[must_use]
    pub fn count(&self, n: usize) -> String {
        let words = if n == 1 { &self.count_one } else { &self.count_other };
        words
            .replace("{n} ", &format!("{n}\u{a0}"))
            .replace("{n}", &n.to_string())
    }
}

/// An answer with its unsure parts marked.
#[must_use = "a low confidence answer does nothing until it is placed"]
pub struct LowConfidence {
    parts: Value<Vec<LowConfidencePart>>,
    marked: Bind<bool>,
    streaming: Value<bool>,
    summary: Value<bool>,
    labels: LowConfidenceLabels,
}

/// The answer `parts`, its unsure parts marked.
pub fn low_confidence<M>(parts: impl IntoValue<Vec<LowConfidencePart>, M>) -> LowConfidence {
    LowConfidence {
        parts: parts.into_value(),
        marked: Bind::default_value(true),
        streaming: Value::Fixed(false),
        summary: Value::Fixed(true),
        labels: LowConfidenceLabels::default(),
    }
}

impl LowConfidence {
    /// Whether the markings show is the caller's, both ways.
    pub fn marked(mut self, marked: impl Into<Model<bool>>) -> Self {
        self.marked = self.marked.with_model(marked);
        self
    }

    /// Whether the markings show at first, kept by the reader (default true).
    pub fn default_marked(mut self, marked: bool) -> Self {
        self.marked = self.marked.with_default(marked);
        self
    }

    /// Hears the markings turned on or off.
    pub fn on_marked_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.marked = self.marked.on_change(f);
        self
    }

    /// Whether the answer is still being written: a caret ends it and the summary waits.
    pub fn streaming<M>(mut self, streaming: impl IntoValue<bool, M>) -> Self {
        self.streaming = streaming.into_value();
        self
    }

    /// Whether the summary line shows (default true).
    pub fn summary<M>(mut self, summary: impl IntoValue<bool, M>) -> Self {
        self.summary = summary.into_value();
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: LowConfidenceLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// What the marked parts share: the summary's light, the Review step, and which part holds focus.
#[derive(Clone, Copy)]
struct Shared {
    lit_all: Signal<bool>,
    /// The last Review press and the part it stepped to.
    review: Signal<(u64, usize)>,
    /// The part that last had focus: Review goes on from it.
    focused: Signal<Option<usize>>,
}

/// A dotted rule `color` wide enough for any part (its holder clips it).
fn dotted(color: Color) -> Element {
    let mut rule = Path::builder()
        .move_to(0.0, 0.75)
        .line_to(2000.0, 0.75)
        .stroke(color, 1.5);
    rule.path = rule.path.dashed(&gui::Dash::default().array(vec![1.5, 1.5]));
    figures(vec![rule]).width(2000.0).height(1.5).into_element()
}

/// A layer of the rule in `color`, shown as `opacity` says.
fn rule_layer(color: impl Fn() -> Color + 'static, opacity: impl Fn() -> f32 + 'static) -> Div {
    div()
        .aria_hidden(true)
        .position(Position::Absolute)
        .left(0.0)
        .bottom(0.0)
        .height(1.5)
        .opacity(opacity)
        .transition(Properties::OPACITY)
        .duration_ms(motion::FAST * 1000.0)
        .child(dynamic_view(
            move || color().to_rgba().map(f32::to_bits),
            |bits: &[u32; 4]| {
                let [r, g, b, a] = bits.map(f32::from_bits);
                dotted(Color { r, g, b, a })
            },
        ))
}

/// One unsure part: the marked words, a Tab stop described by its reason, with its reason card.
fn unsure_part(c: ChatcnHandle, part: Unsure, index: usize, shared: Shared, title: String) -> Element {
    once::component(move || {
        let card = HoverCard::new(once::use_model(Bind::default()), || {
            HoverCardOptions::default()
                .open_delay(OPEN_DELAY)
                .close_delay(CLOSE_DELAY)
        });
        let i = Interaction::new();
        // Focus from the keyboard opens the reason at once, without motion.
        let by_key = Signal::new(false);
        let _key = gui::watch(
            move || i.focus_visible(),
            move |on, _| {
                if *on {
                    by_key.set(true);
                    card.set_open(true);
                }
            },
        );
        // A closed card forgets how it was opened.
        let _closed = gui::watch(
            move || card.is_open(),
            move |open, _| {
                if !*open {
                    by_key.set(false);
                }
            },
        );
        let _focus = gui::watch(
            move || i.focused(),
            move |on, _| {
                if *on {
                    shared.focused.set(Some(index));
                }
            },
        );
        let _review = gui::watch(
            move || shared.review.get(),
            move |(_, at), _| {
                if *at == index {
                    // After the press that asked has settled (the card it dismissed included).
                    gui::component::after_layout(move || {
                        by_key.set(true);
                        card.trigger_focus().focus();
                        card.set_open(true);
                    });
                }
            },
        );
        let open = move || card.is_open();
        let lit = move || shared.lit_all.get();
        let strong = move || i.hovered() || open() || lit();
        let trigger = div()
            .named("low-confidence-part")
            .interaction(i)
            .focusable()
            .aria_description(format!("{title}. {}", part.reason))
            .position(Position::Relative)
            .radius(3.0)
            .background(move || {
                if lit() {
                    Some(c.get().fill_active)
                } else if open() {
                    Some(c.get().fill)
                } else {
                    None
                }
            })
            .transition(Properties::COLORS)
            .duration_ms(motion::FAST * 1000.0)
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .child(text(part.text.clone()))
            .child(
                div()
                    .aria_hidden(true)
                    .pass_through()
                    .position(Position::Absolute)
                    .left(0.0)
                    .right(0.0)
                    .bottom(-1.0)
                    .height(1.5)
                    .overflow(Overflow::Hidden)
                    .child(rule_layer(move || c.get().fg_faint, || 1.0))
                    .child(rule_layer(
                        move || c.get().fg_subtle,
                        move || if strong() { 1.0 } else { 0.0 },
                    )),
            );
        // Above the words, so the summary and its Review stay in reach while a reason shows.
        let placement = Popper::DEFAULT.side(Side::Top).align(SideAlign::Start).side_offset(6.0);
        let reason = part.reason.clone();
        let heading = part.title.clone().unwrap_or_else(|| title.clone());
        let action = part.action.clone();
        div()
            .named("low-confidence-unsure")
            .display(Display::Flex)
            .inline(true)
            .child(card.trigger(trigger))
            .child(show(
                move || card.presence() == Presence::Open,
                move || {
                    let quiet = gui::untrack(|| by_key.get());
                    let panel = popup_surface(div())
                        .named("low-confidence-reason")
                        .width(280.0)
                        .padding(12.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .text_size(13.0)
                        .line_height(LineHeight::Px(20.0))
                        .child(text(heading.clone()).font_weight(500).text_color(move || c.get().fg))
                        .child(text(reason.clone()).text_color(move || c.get().fg_muted))
                        .children(action.clone().map(|a| {
                            let press = a.on_press.clone();
                            button(ButtonVariant::Outline, ButtonSize::Xs)
                                .named("low-confidence-action")
                                .margin_top(6.0)
                                .align_self(Align::Start)
                                .child(a.label)
                                .on_click(move |_| call(Some(&press), ()))
                        }));
                    let panel = if quiet {
                        panel
                    } else {
                        panel
                            .animation(motion::enter(CARD_IN))
                            .exit_animation(motion::exit(CARD_OUT))
                    };
                    card.floating(panel, &placement)
                },
            ))
    })
    .into_element()
}

impl IntoElement for LowConfidence {
    fn into_element(self) -> Element {
        let Self {
            parts,
            marked,
            streaming,
            summary,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let marked = once::use_model(marked.clone());
            let on = gui::Computed::new(move || marked.get() != Some(false));
            let p1 = parts.clone();
            let pieces = gui::Computed::new(move || crate::read(&p1));
            let n = gui::Computed::new(move || pieces.with(|p| unsure_count(p)));
            let s1 = streaming.clone();
            let writing = gui::Computed::new(move || crate::read(&s1));
            let shared = Shared {
                lit_all: Signal::new(false),
                review: Signal::new((0, 0)),
                focused: Signal::new(None),
            };
            // Review remembers a part by its place in reading order; once the parts change that place may hold
            // another part, so it is forgotten and Review starts again from the first.
            let _changed = gui::watch(move || pieces.get(), move |_, _| shared.focused.set(None));
            let title = labels.title.clone();
            let paragraph = dynamic_view(
                move || (pieces.get(), on.get(), writing.get()),
                move |(pieces, on, writing): &(Vec<LowConfidencePart>, bool, bool)| {
                    let mut t = text("")
                        .named("low-confidence-text")
                        .text_size(15.0)
                        .line_height(LineHeight::Px(24.0))
                        .text_color(move || c.get().fg);
                    let mut at = 0_usize;
                    for piece in pieces {
                        match piece {
                            LowConfidencePart::Text(s) => t = t.span(s.as_str()),
                            LowConfidencePart::Unsure(u) if *on => {
                                t = t.child(unsure_part(c, u.clone(), at, shared, title.clone()));
                                at = at.saturating_add(1);
                            }
                            LowConfidencePart::Unsure(u) => t = t.span(u.text.as_str()),
                        }
                    }
                    if *writing {
                        t = t.child(div().margin_left(2.0).child(streaming_caret(
                            StreamingCaretProps::default().status(CaretStatus::Streaming),
                        )));
                    }
                    t.into_element()
                },
            );
            let (l1, l2) = (labels.clone(), labels.clone());
            let review_label = move || {
                if shared.focused.get().is_some() {
                    l2.next.clone()
                } else {
                    l2.review.clone()
                }
            };
            let step = move || {
                let count = n.get_untracked();
                if count == 0 {
                    return;
                }
                let next = shared
                    .focused
                    .get_untracked()
                    .map_or(0, |i| i.saturating_add(1).checked_rem(count).unwrap_or(0));
                shared.review.update(|(press, at)| {
                    *press = press.wrapping_add(1);
                    *at = next;
                });
            };
            let s2 = summary.clone();
            let line = show(
                move || on.get() && n.get() > 0 && !writing.get() && crate::read(&s2),
                move || {
                    let l1 = l1.clone();
                    let review_label = review_label.clone();
                    div()
                        .named("low-confidence-summary")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .column_gap(6.0)
                        .min_height(28.0)
                        .text_size(13.0)
                        .icon_size(14.0)
                        .text_color(move || c.get().fg_subtle)
                        .child(
                            div()
                                .named("low-confidence-count")
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .column_gap(6.0)
                                .on_hover(move |inside| shared.lit_all.set(inside))
                                .child(icon(Icon::CircleHelp).aria_hidden(true).flex_shrink(0.0))
                                .child(text_bound(move || l1.count(n.get())).tabular_nums(true)),
                        )
                        .child(
                            button(ButtonVariant::Ghost, ButtonSize::Xs)
                                .named("low-confidence-review")
                                .on_hover(move |inside| shared.lit_all.set(inside))
                                .child(text_bound(review_label))
                                .on_click(move |_| step()),
                        )
                },
            );
            let show_label = labels.show_markings;
            let turn_on = show(
                move || !on.get() && n.get() > 0,
                move || {
                    button(ButtonVariant::Outline, ButtonSize::Xs)
                        .named("low-confidence-show")
                        .align_self(Align::Start)
                        .child(show_label.clone())
                        .on_click(move |_| marked.set(true))
                },
            );
            div()
                .named("low-confidence")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .min_width(0.0)
                .max_width(680.0)
                .role(Role::Group)
                .child(paragraph)
                .child(line)
                .child(turn_on)
        })
        .into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_counts_with_a_no_break_space() {
        let l = LowConfidenceLabels::default();
        assert_eq!(l.count(1), "1\u{a0}part may need checking");
        assert_eq!(l.count(3), "3\u{a0}parts may need checking");
    }
}
