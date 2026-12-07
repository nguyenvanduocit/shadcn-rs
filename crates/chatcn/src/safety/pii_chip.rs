//! Detected personal data inline, each with Redact and Keep, and a summary with Redact all.
//!
//! A detected value stays readable inside an amber hairline with its kind's glyph, because it needs a decision. A
//! redacted value becomes a solid ink bar the width of the value, labelled with the kind in mono, so the sentence never
//! reflows; the value itself is neither painted nor read. A kept value gets a faint underline and stays clickable.
//! [`pii_provider`] shares decisions, so Redact all flips every chip and each chip updates the count. A decision is
//! keyed by the item it decided (id, kind and value), so a changed value needs a decision again.
//!
//! Each chip is a button named by its kind and value, or Redacted and its kind; Enter or Space opens Redact and Keep,
//! Escape closes without deciding. The summary is a status region, so Redact all and Undo are announced.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Element, Icon, Live, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{col, glyph, row};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// What kind of personal data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PiiKind {
    /// An email address.
    #[default]
    Email,
    /// A phone number.
    Phone,
    /// A payment card.
    Card,
    /// A home address.
    Address,
    /// An id number (passport, licence).
    Id,
    /// A person's name.
    Name,
    /// A bank account.
    Iban,
    /// A birth date.
    Birthdate,
}

impl PiiKind {
    /// Its glyph.
    #[must_use]
    pub fn glyph(self) -> Icon {
        match self {
            Self::Email => crate::composer::glyphs::at_sign(),
            Self::Phone => crate::generative_ui::glyphs::phone(),
            Self::Card => Icon::CreditCard,
            Self::Address => crate::generative_ui::glyphs::map_pin(),
            Self::Id => glyphs::id_card(),
            Self::Name => Icon::User,
            Self::Iban => glyphs::landmark(),
            Self::Birthdate => glyphs::cake(),
        }
    }

    /// Its name, one and many (`phone number`, `phone numbers`).
    #[must_use]
    pub const fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Email => ("email address", "email addresses"),
            Self::Phone => ("phone number", "phone numbers"),
            Self::Card => ("card number", "card numbers"),
            Self::Address => ("home address", "home addresses"),
            Self::Id => ("id number", "id numbers"),
            Self::Name => ("name", "names"),
            Self::Iban => ("bank account", "bank accounts"),
            Self::Birthdate => ("birth date", "birth dates"),
        }
    }

    /// The word on a redacted bar, in mono (`phone`).
    #[must_use]
    pub const fn placeholder(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Phone => "phone",
            Self::Card => "card",
            Self::Address => "address",
            Self::Id => "id",
            Self::Name => "name",
            Self::Iban => "iban",
            Self::Birthdate => "birthdate",
        }
    }
}

/// A chip's decision.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PiiStatus {
    /// Found; waiting for a decision.
    #[default]
    Detected,
    /// Replaced by a bar.
    Redacted,
    /// Kept as written.
    Kept,
}

/// One piece of personal data found.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct PiiItem {
    /// Links a chip to it.
    pub id: String,
    /// Its kind.
    pub kind: PiiKind,
    /// The text found.
    pub value: String,
}

impl PiiItem {
    /// The item `id`: `value`, of `kind`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: PiiKind, value: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            value: value.into(),
        }
    }
}

/// A decision and the item, as it was, that it decided.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct PiiDecision {
    /// The item decided.
    pub item: PiiItem,
    /// The decision.
    pub status: PiiStatus,
}

impl PiiDecision {
    /// `item` decided `status`.
    #[must_use]
    pub const fn new(item: PiiItem, status: PiiStatus) -> Self {
        Self { item, status }
    }
}

/// The status `decisions` give `item`: detected unless that very item was decided.
#[must_use]
pub fn status_of(decisions: &[PiiDecision], item: &PiiItem) -> PiiStatus {
    decisions
        .iter()
        .find(|d| d.item == *item)
        .map_or(PiiStatus::Detected, |d| d.status)
}

/// `decisions` with `item` decided `status`, replacing any decision for its id.
#[must_use]
pub fn decide(decisions: &[PiiDecision], item: &PiiItem, status: PiiStatus) -> Vec<PiiDecision> {
    let mut out: Vec<PiiDecision> = decisions.iter().filter(|d| d.item.id != item.id).cloned().collect();
    if status != PiiStatus::Detected {
        out.push(PiiDecision::new(item.clone(), status));
    }
    out
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PiiLabels {
    /// Redact one.
    pub redact: String,
    /// Keep one.
    pub keep: String,
    /// Redact every detected one.
    pub redact_all: String,
    /// Keep every detected one.
    pub keep_all: String,
    /// Undo the last Redact all or Keep all.
    pub undo: String,
    /// A redacted chip's name, before its kind.
    pub redacted: String,
    /// One personal detail.
    pub detail: String,
    /// Several.
    pub details: String,
    /// Nothing was found.
    pub nothing_found: String,
    /// The settled line's end (`kept as written`).
    pub kept_as_written: String,
}

impl Default for PiiLabels {
    fn default() -> Self {
        Self {
            redact: "Redact".to_owned(),
            keep: "Keep".to_owned(),
            redact_all: "Redact all".to_owned(),
            keep_all: "Keep all".to_owned(),
            undo: "Undo".to_owned(),
            redacted: "Redacted".to_owned(),
            detail: "personal detail".to_owned(),
            details: "personal details".to_owned(),
            nothing_found: "No personal details found".to_owned(),
            kept_as_written: "kept as written".to_owned(),
        }
    }
}

/// What the provider shares with its chips and its summary.
#[derive(Clone, Copy)]
struct PiiShared {
    items: Computed<Vec<PiiItem>>,
    decisions: once::UseModel<Vec<PiiDecision>>,
    labels: Computed<PiiLabels>,
    /// The decisions before the last Redact all or Keep all, for Undo.
    before: Signal<Option<Vec<PiiDecision>>>,
}

impl PiiShared {
    fn now(self) -> Vec<PiiDecision> {
        self.decisions.get_untracked().unwrap_or_default()
    }

    fn status(self, item: &PiiItem) -> PiiStatus {
        self.decisions.with(|d| status_of(d, item)).unwrap_or_default()
    }

    /// One chip's decision: it ends what Undo would undo.
    fn decide(self, item: &PiiItem, status: PiiStatus) {
        self.before.set(None);
        self.decisions.set(decide(&self.now(), item, status));
    }

    /// Every item still detected decided `status`, undoable.
    fn all(self, status: PiiStatus) {
        let was = self.now();
        let next = self.items.with_untracked(|items| {
            items.iter().fold(was.clone(), |acc, i| {
                if status_of(&acc, i) == PiiStatus::Detected {
                    decide(&acc, i, status)
                } else {
                    acc
                }
            })
        });
        if next != was {
            self.before.set(Some(was));
            self.decisions.set(next);
        }
    }

    fn undo(self) {
        if let Some(was) = self.before.get_untracked() {
            self.before.set(None);
            self.decisions.set(was);
        }
    }
}

/// What a provider holds.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct PiiProviderProps {
    /// Everything found.
    pub items: Vec<PiiItem>,
    /// The words, for every chip and the summary inside.
    pub labels: PiiLabels,
}

impl PiiProviderProps {
    /// A provider over `items`.
    #[must_use]
    pub fn new(items: Vec<PiiItem>) -> Self {
        Self {
            items,
            labels: PiiLabels::default(),
        }
    }

    setters!(items: Vec<PiiItem>, labels: PiiLabels);
}

/// A provider being built: decisions are the caller's (`decisions`) or its own (`default_decisions`).
#[must_use]
pub struct PiiProvider {
    props: Value<PiiProviderProps>,
    decisions: Bind<Vec<PiiDecision>>,
    children: Vec<Element>,
}

/// Shares decisions between the chips and the summary inside it.
pub fn pii_provider<M>(props: impl IntoValue<PiiProviderProps, M>) -> PiiProvider {
    PiiProvider {
        props: props.into_value(),
        decisions: Bind::default(),
        children: Vec::new(),
    }
}

impl PiiProvider {
    bind_setters!(decisions: Vec<PiiDecision>, decisions, decisions_value, default_decisions, on_decisions_change);

    /// Add what holds the summary and the chips.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }
}

impl IntoElement for PiiProvider {
    fn into_element(self) -> Element {
        let Self {
            props,
            decisions,
            children,
        } = self;
        once::component(move || {
            let data = Computed::new(move || read(&props));
            gui::provide(PiiShared {
                items: Computed::new(move || data.with(|p| p.items.clone())),
                decisions: once::use_model(decisions),
                labels: Computed::new(move || data.with(|p| p.labels.clone())),
                before: Signal::new(None),
            });
            col(12.0).named("pii-provider").children(children)
        })
        .into_element()
    }
}

/// What a summary says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PiiSummaryProps {
    /// Where the details are (`in this message`).
    pub place: String,
}

impl Default for PiiSummaryProps {
    fn default() -> Self {
        Self {
            place: "in this message".to_owned(),
        }
    }
}

impl PiiSummaryProps {
    setters!(place: String);
}

/// The counts by kind, in the order first found (`1 home address, 2 phone numbers`).
#[must_use]
pub fn kinds_line(items: &[PiiItem]) -> String {
    let mut seen: Vec<(PiiKind, usize)> = Vec::new();
    for i in items {
        match seen.iter_mut().find(|(k, _)| *k == i.kind) {
            Some((_, n)) => *n = n.saturating_add(1),
            None => seen.push((i.kind, 1)),
        }
    }
    seen.iter()
        .map(|(k, n)| {
            let (one, many) = k.names();
            format!("{n} {}", if *n == 1 { one } else { many })
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The summary: what was found and Redact all, or how it settled and Undo. Inside a [`pii_provider`].
pub fn pii_summary<M>(props: impl IntoValue<PiiSummaryProps, M>) -> Element {
    let props: Value<PiiSummaryProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || read(&props));
        let Some(shared) = gui::use_context::<PiiShared>() else {
            return div().named("pii-summary").into_element();
        };
        let labels = shared.labels;
        let detected = Computed::new(move || {
            shared.items.with(|items| {
                items
                    .iter()
                    .filter(|i| shared.status(i) == PiiStatus::Detected)
                    .cloned()
                    .collect::<Vec<_>>()
            })
        });
        let counts = Computed::new(move || {
            shared.items.with(|items| {
                let red = items.iter().filter(|i| shared.status(i) == PiiStatus::Redacted).count();
                let kept = items.iter().filter(|i| shared.status(i) == PiiStatus::Kept).count();
                (items.len(), red, kept)
            })
        });
        let words = move || {
            let (all, red, kept) = counts.get();
            let l = labels.get();
            let place = data.with(|p| p.place.clone());
            if all == 0 {
                (String::new(), format!("{} {place}.", l.nothing_found))
            } else if detected.with(|d| !d.is_empty()) {
                let n = detected.with(Vec::len);
                (
                    format!("{n} {}", if n == 1 { &l.detail } else { &l.details }),
                    format!(" {place}: {}", detected.with(|d| kinds_line(d))),
                )
            } else {
                (
                    format!("{red} of {all}"),
                    format!(" redacted, {kept} {}.", l.kept_as_written),
                )
            }
        };
        row(12.0)
            .named("pii-summary")
            .role(Role::Status)
            .aria_live(Live::Polite)
            .align_items(Align::Start)
            .text_size(12.0)
            .child(
                div()
                    .margin_top(5.0)
                    .size(6.0)
                    .radius(3.0)
                    .flex_shrink(0.0)
                    .background(move || {
                        Some(if detected.with(|d| !d.is_empty()) {
                            c.get().status.amber.fg
                        } else {
                            c.get().fg_subtle
                        })
                    }),
            )
            .child(
                row(0.0)
                    .flex_grow(1.0)
                    .flex_basis(0.0)
                    .flex_wrap(true)
                    .text_color(move || c.get().fg_muted)
                    .child(
                        text_bound(move || words().0)
                            .named("pii-summary-count")
                            .font_weight(600)
                            .text_color(move || c.get().fg),
                    )
                    .child(text_bound(move || words().1).named("pii-summary-line")),
            )
            .child(show(
                move || detected.with(|d| !d.is_empty()),
                move || {
                    row(6.0)
                        .child(
                            button(ButtonVariant::Ghost, ButtonSize::Xs)
                                .child(text_bound(move || labels.with(|l| l.keep_all.clone())))
                                .into_div()
                                .named("pii-summary-keep-all")
                                .on_click(move |_| shared.all(PiiStatus::Kept)),
                        )
                        .child(
                            button(ButtonVariant::Outline, ButtonSize::Xs)
                                .child(text_bound(move || labels.with(|l| l.redact_all.clone())))
                                .into_div()
                                .named("pii-summary-redact-all")
                                .on_click(move |_| shared.all(PiiStatus::Redacted)),
                        )
                },
            ))
            .child(show(
                move || detected.with(Vec::is_empty) && shared.before.get().is_some(),
                move || {
                    button(ButtonVariant::Ghost, ButtonSize::Xs)
                        .child(text_bound(move || labels.with(|l| l.undo.clone())))
                        .into_div()
                        .named("pii-summary-undo")
                        .on_click(move |_| shared.undo())
                },
            ))
            .into_element()
    })
    .into_element()
}

/// What a chip shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct PiiChipProps {
    /// Links the chip to a provider's item.
    pub id: String,
    /// Its kind.
    pub kind: PiiKind,
    /// The text found.
    pub value: String,
    /// The words, when the chip has no provider (a provider's apply inside it).
    pub labels: Option<PiiLabels>,
}

impl PiiChipProps {
    /// A chip for `value`, of `kind`, linked to item `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: PiiKind, value: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            value: value.into(),
            labels: None,
        }
    }

    setters!(labels: Option<PiiLabels>);

    fn item(&self) -> PiiItem {
        PiiItem::new(self.id.clone(), self.kind, self.value.clone())
    }
}

/// A chip being built: inside a [`pii_provider`] its status is the provider's; alone it is the caller's (`status`)
/// or its own (`default_status`).
#[must_use]
pub struct PiiChip {
    props: Value<PiiChipProps>,
    status: Bind<PiiStatus>,
}

/// A detected value in a sentence: `text("Reach me on ").child(pii_chip(..)).span(".")`.
pub fn pii_chip<M>(props: impl IntoValue<PiiChipProps, M>) -> PiiChip {
    PiiChip {
        props: props.into_value(),
        status: Bind::default(),
    }
}

impl PiiChip {
    bind_setters!(status: PiiStatus, status, status_value, default_status, on_status_change);
}

impl IntoElement for PiiChip {
    fn into_element(self) -> Element {
        let Self { props, status } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || read(&props));
            let item = Computed::new(move || data.with(PiiChipProps::item));
            let shared = gui::use_context::<PiiShared>();
            let own = once::use_model(status);
            let labels = Computed::new(move || match shared {
                Some(s) => s.labels.get(),
                None => data.with(|p| p.labels.clone()).unwrap_or_default(),
            });
            let now = Computed::new(move || match shared {
                Some(s) => item.with(|i| s.status(i)),
                None => own.get().unwrap_or_default(),
            });
            let open = Signal::new(false);
            let set = move |to: PiiStatus| {
                open.set(false);
                match shared {
                    Some(s) => s.decide(&item.get_untracked(), to),
                    None => own.set(to),
                }
            };
            let i = Interaction::new();
            let trigger = div()
                .named("pii-chip")
                .role(Role::Button)
                .focusable()
                .interaction(i)
                .aria_label(move || {
                    let (one, _) = item.with(|i| i.kind.names());
                    Some(match now.get() {
                        PiiStatus::Redacted => format!("{} {one}", labels.with(|l| l.redacted.clone())),
                        _ => format!("{one}: {}", item.with(|i| i.value.clone())),
                    })
                })
                .inline(true)
                .position(Position::Relative)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .height(22.0)
                .padding_x(4.0)
                .radius(move || c.get().radius.xs)
                .border(1.0)
                .border_color(move || {
                    if now.get() == PiiStatus::Detected {
                        c.get().status.amber.border
                    } else {
                        gui::Color::TRANSPARENT
                    }
                })
                .background(move || (now.get() == PiiStatus::Detected).then(|| c.get().status.amber.bg))
                .cursor(Cursor::Pointer)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .child(dynamic_view(
                    move || (now.get(), item.with(|i| i.kind)),
                    move |&(s, kind)| chip_face(c, item, s, kind),
                ));
            crate::primitives::popover::popover(trigger, move |p| {
                p.padding(10.0).child(
                    col(8.0)
                        .named("pii-chip-menu")
                        .child(
                            text_bound(move || {
                                let (one, _) = item.with(|i| i.kind.names());
                                let mut w = one.to_owned();
                                if let Some(first) = w.get_mut(..1) {
                                    first.make_ascii_uppercase();
                                }
                                w
                            })
                            .text_size(12.0)
                            .font_weight(600),
                        )
                        .child(
                            row(6.0)
                                .child(
                                    button(ButtonVariant::Default, ButtonSize::Xs)
                                        .child(text_bound(move || labels.with(|l| l.redact.clone())))
                                        .into_div()
                                        .named("pii-chip-redact")
                                        .on_click(move |_| set(PiiStatus::Redacted)),
                                )
                                .child(
                                    button(ButtonVariant::Ghost, ButtonSize::Xs)
                                        .child(text_bound(move || labels.with(|l| l.keep.clone())))
                                        .into_div()
                                        .named("pii-chip-keep")
                                        .on_click(move |_| set(PiiStatus::Kept)),
                                ),
                        ),
                )
            })
            .open(open)
            .into_element()
        })
        .into_element()
    }
}

/// What the chip shows for its status: the glyph and the value, the bar, or the value underlined.
fn chip_face(c: ChatcnHandle, item: Computed<PiiItem>, status: PiiStatus, kind: PiiKind) -> Element {
    let value = move || item.with(|i| i.value.clone());
    match status {
        PiiStatus::Detected => row(4.0)
            .aria_hidden(true)
            .child(
                div()
                    .text_color(move || c.get().status.amber.fg)
                    .child(glyph(kind.glyph(), 12.0)),
            )
            .child(
                text_bound(value)
                    .text_size(13.0)
                    .nowrap(true)
                    .text_color(move || c.get().fg),
            )
            .into_element(),
        // The value keeps the bar's width but is not painted or read: the bar is all that shows.
        PiiStatus::Redacted => div()
            .aria_hidden(true)
            .position(Position::Relative)
            .child(
                text_bound(value)
                    .named("pii-chip-hidden-width")
                    .invisible(true)
                    .text_size(13.0)
                    .nowrap(true),
            )
            .child(
                div()
                    .named("pii-chip-bar")
                    .position(Position::Absolute)
                    .inset(0.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .radius(move || c.get().radius.xs)
                    .background(move || Some(c.get().fg))
                    .text_color(move || c.get().bg)
                    .font_family(c.mono())
                    .text_size(10.0)
                    .child(text(kind.placeholder())),
            )
            .into_element(),
        PiiStatus::Kept => text_bound(value)
            .named("pii-chip-kept")
            .aria_hidden(true)
            .text_size(13.0)
            .nowrap(true)
            .underline(true)
            .underline_offset(3.0)
            .text_color(move || c.get().fg)
            .into_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decision_holds_for_the_value_it_decided_only() {
        let phone = PiiItem::new("p", PiiKind::Phone, "+44 7700 900412");
        let d = decide(&[], &phone, PiiStatus::Redacted);
        assert_eq!(status_of(&d, &phone), PiiStatus::Redacted);
        let changed = PiiItem::new("p", PiiKind::Phone, "+44 7700 900999");
        assert_eq!(status_of(&d, &changed), PiiStatus::Detected);
        assert_eq!(decide(&d, &changed, PiiStatus::Kept).len(), 1);
    }

    #[test]
    fn kinds_count_in_the_order_found() {
        let items = vec![
            PiiItem::new("a", PiiKind::Address, "14 Ashgrove Road"),
            PiiItem::new("p", PiiKind::Phone, "1"),
            PiiItem::new("q", PiiKind::Phone, "2"),
        ];
        assert_eq!(kinds_line(&items), "1 home address, 2 phone numbers");
    }
}
