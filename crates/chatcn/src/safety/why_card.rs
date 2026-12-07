//! Why the agent did something: the instruction, the evidence and the rule, a click from the action.
//!
//! The reasons read as a chain that ends in the action (you asked, it found, the rule says, so it did this), each
//! step with its own mark on the rail (a tick, a ring, a square, a solid dot for the conclusion) so the steps stay
//! distinct in grayscale. A missing instruction or missing evidence says so plainly. The chain is an ordered list.
//! The trigger names what it explains; the count of reasons is hidden from readers. The popover variant grows from
//! the trigger (Escape closes and returns focus); the inline variant pushes content down, with `aria-expanded`, and
//! slides in unless it was opened from the keyboard.

use gui::component::{dynamic_view, each, once, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, HasPopup, Icon, NamedKey, Role, Signal, div, text_bound};
use shadcn::ShimmerExt;

use super::parts::{Latest, col, glyph, row};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// What the person asked, quoted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct WhyInstruction {
    /// Their words.
    pub text: String,
    /// Where and when (`You, Monday 09:12`).
    pub source: Option<String>,
}

impl WhyInstruction {
    /// The words `text`, from `source`.
    #[must_use]
    pub fn new(text: impl Into<String>, source: Option<String>) -> Self {
        Self {
            text: text.into(),
            source,
        }
    }
}

/// Something the agent looked at.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct WhyEvidence {
    /// What it is (`Email from Halden Lettings`).
    pub label: String,
    /// What it says.
    pub detail: Option<String>,
    /// Where it came from (`Mail`).
    pub source: Option<String>,
    /// A link to it, opened through `on_open_link`.
    pub href: Option<String>,
}

impl WhyEvidence {
    /// Evidence `label` from `source`.
    #[must_use]
    pub fn new(label: impl Into<String>, source: Option<String>) -> Self {
        Self {
            label: label.into(),
            source,
            ..Self::default()
        }
    }

    setters!(detail: Option<String>, href: Option<String>);
}

/// The rule that applied.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct WhyRule {
    /// What it says.
    pub text: String,
    /// Whose rule (`Workspace rule`); the step's title.
    pub source: Option<String>,
    /// Its id, shown in mono (`mail.send.external`).
    pub id: Option<String>,
}

impl WhyRule {
    /// The rule `text`, with its `id`.
    #[must_use]
    pub fn new(text: impl Into<String>, id: Option<String>) -> Self {
        Self {
            text: text.into(),
            id,
            source: None,
        }
    }

    setters!(source: Option<String>);
}

/// A popover from the trigger, or a panel that pushes content down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WhyVariant {
    /// A popover.
    #[default]
    Popover,
    /// In the flow, open in place.
    Inline,
}

/// The trigger's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WhySize {
    /// Small.
    Sm,
    /// The default.
    #[default]
    Md,
}

/// The trigger's word and the steps' titles, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct WhyLabels {
    /// The trigger (`Why`).
    pub trigger: String,
    /// The instruction step.
    pub asked: String,
    /// The evidence step.
    pub found: String,
    /// The rule step, when the rule names no source.
    pub rule: String,
    /// The conclusion.
    pub so: String,
    /// No instruction.
    pub no_instruction: String,
    /// No evidence.
    pub nothing_found: String,
    /// Still reading.
    pub loading: String,
    /// The trace link.
    pub open_trace: String,
}

impl Default for WhyLabels {
    fn default() -> Self {
        Self {
            trigger: "Why".to_owned(),
            asked: "You asked".to_owned(),
            found: "It found".to_owned(),
            rule: "Rule".to_owned(),
            so: "So it".to_owned(),
            no_instruction: "No instruction. The agent acted on its own plan.".to_owned(),
            nothing_found: "Nothing recorded. The trace for this step is empty.".to_owned(),
            loading: "Reading the trace".to_owned(),
            open_trace: "Open the trace".to_owned(),
        }
    }
}

/// What a why card shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct WhyCardProps {
    /// What the agent did: the end of the chain.
    pub action: String,
    /// What the person asked.
    pub instruction: Option<WhyInstruction>,
    /// What it looked at.
    pub evidence: Vec<WhyEvidence>,
    /// The rule that applied.
    pub rule: Option<WhyRule>,
    /// A popover or inline.
    pub variant: WhyVariant,
    /// The trigger's size.
    pub size: WhySize,
    /// The reasons are still being read from the trace.
    pub loading: bool,
    /// Adds an Open the trace link.
    pub trace_href: Option<String>,
    /// The words.
    pub labels: WhyLabels,
    /// Opens a link (the trace, a piece of evidence): gets its address.
    pub on_open_link: Option<Callback<String>>,
}

impl WhyCardProps {
    /// Why the agent did `action`.
    #[must_use]
    pub fn new(action: impl Into<String>) -> Self {
        Self {
            action: action.into(),
            ..Self::default()
        }
    }

    setters!(
        action: String,
        instruction: Option<WhyInstruction>,
        evidence: Vec<WhyEvidence>,
        rule: Option<WhyRule>,
        variant: WhyVariant,
        size: WhySize,
        loading: bool,
        trace_href: Option<String>,
        labels: WhyLabels
    );

    /// Set [`on_open_link`](Self::on_open_link).
    #[must_use]
    pub fn on_open_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_link = Some(Callback::new(f));
        self
    }

    /// How many reasons there are: the instruction, each piece of evidence, the rule.
    #[must_use]
    pub fn reasons(&self) -> usize {
        self.evidence
            .len()
            .saturating_add(usize::from(self.instruction.is_some()))
            .saturating_add(usize::from(self.rule.is_some()))
    }
}

/// A why card being built: open is the caller's (`open`) or its own (`default_open`).
#[must_use]
pub struct WhyCard {
    props: Value<WhyCardProps>,
    open: Bind<bool>,
}

/// Why the agent did something.
pub fn why_card<M>(props: impl IntoValue<WhyCardProps, M>) -> WhyCard {
    WhyCard {
        props: props.into_value(),
        open: Bind::default(),
    }
}

impl WhyCard {
    bind_setters!(open: bool, open, open_value, default_open, on_open_change);
}

impl IntoElement for WhyCard {
    fn into_element(self) -> Element {
        let Self { props, open } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || read(&props));
            let open = once::use_model(open);
            let shown = Signal::new(open.get_untracked().unwrap_or(false));
            let _from_model = gui::watch(move || open.get(), move |v, _| shown.set(v.unwrap_or(false)));
            // Opened by a key: the inline panel appears without motion.
            let by_key = Signal::new(false);
            let set = move |v: bool| {
                open.set(v);
                // A controlled value the owner did not change stays as the owner has it.
                shown.set(open.get_untracked().unwrap_or(v));
            };
            let link = move |href: String| {
                if let Some(f) = latest.now(|p| p.on_open_link.clone()) {
                    f.call(href);
                }
            };
            dynamic_view(
                move || data.with(|p| p.variant),
                move |&variant| {
                    let trigger = trigger(c, data, shown, variant == WhyVariant::Inline);
                    match variant {
                        WhyVariant::Popover => {
                            crate::primitives::popover::popover(trigger.aria_has_popup(HasPopup::Dialog), move |p| {
                                p.padding(16.0).child(chain(c, data, link).width(380.0))
                            })
                            .open(shown)
                            .on_open_change(move |v: bool| set(v))
                            .into_element()
                        }
                        WhyVariant::Inline => col(8.0)
                            .named("why-card")
                            .child(
                                trigger
                                    .on_click(move |_| {
                                        by_key.set(false);
                                        set(!shown.get_untracked());
                                    })
                                    .on_key_down(move |e| {
                                        if e.is(NamedKey::Enter) || e.is(NamedKey::Space) {
                                            by_key.set(true);
                                            set(!shown.get_untracked());
                                            return true;
                                        }
                                        false
                                    }),
                            )
                            .child(show(
                                move || shown.get(),
                                move || {
                                    let panel = chain(c, data, link).named("why-card-panel").padding_left(10.0);
                                    if by_key.get_untracked() {
                                        panel
                                    } else {
                                        panel.animation(slide_in())
                                    }
                                },
                            ))
                            .into_element(),
                    }
                },
            )
        })
        .into_element()
    }
}

/// The inline panel's way in: 4 px down and a fade over 180 ms; only the fade under reduced motion.
fn slide_in() -> gui::Animation {
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.translate_y(Some(gui::Calc::px(-4.0)))
    };
    gui::Animation::new(vec![Keyframe::new(0.0, from)], motion::POPOVER, motion::EASE_OUT)
}

/// `? Why 4`, with a chevron when inline.
fn trigger(c: ChatcnHandle, data: Computed<WhyCardProps>, shown: Signal<bool>, inline: bool) -> gui::Div {
    let sm = move || data.with(|p| p.size) == WhySize::Sm;
    let i = Interaction::new();
    row(5.0)
        .named("why-card-trigger")
        .role(Role::Button)
        .focusable()
        .interaction(i)
        .aria_label(move || Some(data.with(|p| format!("{}: {}", p.labels.trigger, p.action))))
        .aria_expanded(move || Some(shown.get()))
        .inline(true)
        .flex_shrink(0.0)
        .height(move || if sm() { 22.0 } else { 28.0 })
        .padding_x(move || if sm() { 6.0 } else { 8.0 })
        .radius(move || c.get().radius.md)
        .text_size(move || if sm() { 12.0 } else { 13.0 })
        .font_weight(500)
        .cursor(Cursor::Pointer)
        .text_color(move || {
            if i.hovered() || shown.get() {
                c.get().fg
            } else {
                c.get().fg_muted
            }
        })
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .child(dynamic_view(sm, |&s| {
            glyph(Icon::CircleHelp, if s { 12.0 } else { 14.0 })
        }))
        .child(text_bound(move || data.with(|p| p.labels.trigger.clone())))
        .child(show(
            move || data.with(|p| !p.loading && p.reasons() > 0),
            move || {
                text_bound(move || data.with(|p| p.reasons().to_string()))
                    .named("why-card-count")
                    .aria_hidden(true)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(show(
            move || inline,
            move || {
                div()
                    .rotate(move || if shown.get() { 180.0 } else { 0.0 })
                    .transition(Properties::TRANSFORM)
                    .duration_ms(motion::POPOVER * 1000.0)
                    .child(glyph(Icon::ChevronDown, 13.0))
            },
        ))
}

/// A step's mark on the rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Tick,
    Ring,
    Square,
    Dot,
}

fn mark(c: ChatcnHandle, m: Mark) -> gui::Div {
    let shape = match m {
        Mark::Tick => div()
            .width(2.0)
            .height(10.0)
            .radius(1.0)
            .background(move || Some(c.get().fg_muted)),
        Mark::Ring => div()
            .size(8.0)
            .radius(4.0)
            .border(1.5)
            .border_color(move || c.get().fg_muted),
        Mark::Square => div().size(7.0).border(1.5).border_color(move || c.get().fg_muted),
        Mark::Dot => div().size(8.0).radius(4.0).background(move || Some(c.get().fg)),
    };
    div()
        .aria_hidden(true)
        .display(Display::Flex)
        .justify_content(Justify::Center)
        .align_items(Align::Center)
        .width(10.0)
        .height(14.0)
        .flex_shrink(0.0)
        .child(shape)
}

/// One step: its mark and the rail down to the next, its title and its body.
fn step(
    c: ChatcnHandle,
    name: &'static str,
    m: Mark,
    title: impl Fn() -> String + 'static,
    body: gui::Div,
) -> gui::Div {
    let last = m == Mark::Dot;
    row(14.0)
        .named(name)
        .role(Role::ListItem)
        .align_items(Align::Stretch)
        .child(col(0.0).align_items(Align::Center).child(mark(c, m)).child(show(
            move || !last,
            move || {
                div()
                    .width(1.0)
                    .flex_grow(1.0)
                    .margin_top(4.0)
                    .background(move || Some(c.get().border))
            },
        )))
        .child(
            col(4.0)
                .flex_grow(1.0)
                .flex_basis(0.0)
                .padding_bottom(if last { 0.0 } else { 14.0 })
                .child(text_bound(title).text_size(11.0).text_color(move || c.get().fg_subtle))
                .child(body),
        )
}

/// The chain, or the line that says it is still being read.
fn chain(c: ChatcnHandle, data: Computed<WhyCardProps>, link: impl Fn(String) + Copy + 'static) -> gui::Div {
    col(0.0).child(dynamic_view(
        move || data.with(|p| p.loading),
        move |&loading| {
            if loading {
                return row(8.0)
                    .named("why-card-loading")
                    .role(Role::Status)
                    .height(64.0)
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
                    .child(text_bound(move || data.with(|p| p.labels.loading.clone())).shimmer(motion::shimmer()))
                    .into_element();
            }
            steps(c, data, link).into_element()
        },
    ))
}

fn steps(c: ChatcnHandle, data: Computed<WhyCardProps>, link: impl Fn(String) + Copy + 'static) -> gui::Div {
    let body = move || text_size_body(c);
    col(0.0)
        .named("why-card-chain")
        .role(Role::List)
        .child(step(
            c,
            "why-card-asked",
            Mark::Tick,
            move || data.with(|p| p.labels.asked.clone()),
            body()
                .child(text_bound(move || {
                    data.with(|p| match &p.instruction {
                        Some(i) => i.text.clone(),
                        None => p.labels.no_instruction.clone(),
                    })
                }))
                .child(show(
                    move || data.with(|p| p.instruction.as_ref().is_some_and(|i| i.source.is_some())),
                    move || {
                        text_bound(move || {
                            data.with(|p| {
                                p.instruction
                                    .as_ref()
                                    .and_then(|i| i.source.clone())
                                    .unwrap_or_default()
                            })
                        })
                        .text_size(11.0)
                        .text_color(move || c.get().fg_subtle)
                    },
                )),
        ))
        .child(step(
            c,
            "why-card-found",
            Mark::Ring,
            move || data.with(|p| p.labels.found.clone()),
            body()
                .gap(10.0)
                .child(show(
                    move || data.with(|p| p.evidence.is_empty()),
                    move || {
                        text_bound(move || data.with(|p| p.labels.nothing_found.clone()))
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(each(
                    move || data.with(|p| p.evidence.clone()),
                    |e: &WhyEvidence| format!("{}\u{1f}{}", e.label, e.source.clone().unwrap_or_default()),
                    move |item| {
                        let href = move || item.with_item(|e| e.href.clone());
                        col(2.0)
                            .named("why-card-evidence")
                            .child(
                                row(8.0)
                                    .justify_content(Justify::Between)
                                    .child(
                                        text_bound(move || item.with_item(|e| e.label.clone()))
                                            .font_weight(600)
                                            .role(move || if href().is_some() { Role::Link } else { Role::Label })
                                            .underline(move || href().is_some())
                                            .cursor(move || href().map(|_| Cursor::Pointer))
                                            .on_click(move |_| {
                                                if let Some(h) = gui::untrack(href) {
                                                    link(h);
                                                }
                                            }),
                                    )
                                    .child(
                                        text_bound(move || item.with_item(|e| e.source.clone()).unwrap_or_default())
                                            .flex_shrink(0.0)
                                            .text_size(11.0)
                                            .text_color(move || c.get().fg_subtle),
                                    ),
                            )
                            .child(show(
                                move || item.with_item(|e| e.detail.is_some()),
                                move || {
                                    text_bound(move || item.with_item(|e| e.detail.clone()).unwrap_or_default())
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_muted)
                                },
                            ))
                    },
                )),
        ))
        .child(show(
            move || data.with(|p| p.rule.is_some()),
            move || {
                step(
                    c,
                    "why-card-rule",
                    Mark::Square,
                    move || {
                        data.with(|p| {
                            p.rule
                                .as_ref()
                                .and_then(|r| r.source.clone())
                                .unwrap_or_else(|| p.labels.rule.clone())
                        })
                    },
                    body()
                        .child(text_bound(move || {
                            data.with(|p| p.rule.as_ref().map(|r| r.text.clone()))
                                .unwrap_or_default()
                        }))
                        .child(show(
                            move || data.with(|p| p.rule.as_ref().is_some_and(|r| r.id.is_some())),
                            move || {
                                text_bound(move || {
                                    data.with(|p| p.rule.as_ref().and_then(|r| r.id.clone()).unwrap_or_default())
                                })
                                .named("why-card-rule-id")
                                .font_family(c.mono())
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted)
                            },
                        )),
                )
            },
        ))
        .child(step(
            c,
            "why-card-so",
            Mark::Dot,
            move || data.with(|p| p.labels.so.clone()),
            body().child(
                text_bound(move || data.with(|p| p.action.clone()))
                    .named("why-card-action")
                    .font_weight(600),
            ),
        ))
        .child(show(
            move || data.with(|p| p.trace_href.is_some()),
            move || {
                text_bound(move || data.with(|p| p.labels.open_trace.clone()))
                    .named("why-card-trace")
                    .role(Role::Link)
                    .focusable()
                    .margin_top(12.0)
                    .text_size(12.0)
                    .underline(true)
                    .cursor(Cursor::Pointer)
                    .text_color(move || c.get().fg_muted)
                    .on_click(move |_| {
                        if let Some(h) = data.with_untracked(|p| p.trace_href.clone()) {
                            link(h);
                        }
                    })
            },
        ))
}

/// A step's body: 13 px text in ink.
fn text_size_body(c: ChatcnHandle) -> gui::Div {
    col(2.0).text_size(13.0).text_color(move || c.get().fg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_is_the_instruction_the_evidence_and_the_rule() {
        let p = WhyCardProps::new("Drafted")
            .instruction(Some(WhyInstruction::new("Check first", None)))
            .evidence(vec![
                WhyEvidence::new("Email", None),
                WhyEvidence::new("Calendar", None),
            ])
            .rule(Some(WhyRule::new("Ask first", None)));
        assert_eq!(p.reasons(), 4);
        assert_eq!(WhyCardProps::new("Archived").reasons(), 0);
    }
}
