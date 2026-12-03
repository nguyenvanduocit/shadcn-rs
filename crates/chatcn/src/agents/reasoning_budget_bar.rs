//! Reasoning budget bar: the reasoning tokens a model has spent against what its effort allows.
//!
//! - [`reasoning_budget_bar`]: a meter that fills with the accent while the model thinks and goes gray once it is
//!   done; spent, it says the model is answering. `marks` tick where lower efforts would have stopped.
//! - [`reasoning_budget_ring`]: the same meter as a ring for tight headers, the count in compact form inside.
//! - [`reasoning_effort_picker`]: a radio group of efforts, each with rising bars and its token budget, and a thumb
//!   that slides to the choice in 180 ms (at once under reduced motion). Arrows move, Home and End jump, and only
//!   the chosen effort is in the tab order.
//!
//! The bar and the ring are named meters whose value is read as words ("5,243 of 8,192 tokens"), never a colour.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Bind, Calc, Callback, ComponentElement, Computed, Element, FocusHandle, Model, NamedKey, Role, Signal, Toggled,
    div, figures, text_bound,
};

use crate::agents::parts::{arc, format_count, format_tokens_compact};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Thinking or done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReasoningBudgetStatus {
    /// The model is still thinking: the accent fill.
    #[default]
    Streaming,
    /// It is done: a gray fill.
    Done,
}

/// What a budget bar or ring shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReasoningBudgetProps {
    /// Reasoning tokens so far.
    pub used: u64,
    /// What the effort allows.
    pub budget: u64,
    /// Thinking or done.
    pub status: ReasoningBudgetStatus,
    /// The effort's name: "High" (bar only).
    pub effort: Option<String>,
    /// Token counts to tick (bar only).
    pub marks: Vec<u64>,
    /// Hides the text row (bar only).
    pub bare: bool,
    /// The ring's diameter in px. 56 by default.
    pub size: u16,
}

impl Default for ReasoningBudgetProps {
    fn default() -> Self {
        Self {
            used: 0,
            budget: 8_192,
            status: ReasoningBudgetStatus::Streaming,
            effort: None,
            marks: Vec::new(),
            bare: false,
            size: 56,
        }
    }
}

impl ReasoningBudgetProps {
    setters!(
        used: u64,
        budget: u64,
        status: ReasoningBudgetStatus,
        effort: Option<String>,
        marks: Vec<u64>,
        bare: bool,
        size: u16,
    );

    /// `used` of `budget` tokens.
    #[must_use]
    pub fn new(used: u64, budget: u64) -> Self {
        Self {
            used,
            budget,
            ..Self::default()
        }
    }

    /// The share spent, 0 to 1.
    #[must_use]
    pub fn share(&self) -> f32 {
        share_of(self.used, self.budget)
    }

    /// Whether the budget is spent while it still streams: the model is answering.
    #[must_use]
    pub fn spent(&self) -> bool {
        self.status == ReasoningBudgetStatus::Streaming && self.budget > 0 && self.used >= self.budget
    }

    /// The meter's value in words: "5,243 of 8,192 tokens", or "Budget used, answering now".
    #[must_use]
    pub fn words(&self) -> String {
        if self.spent() {
            "Budget used, answering now".to_owned()
        } else {
            format!("{} of {} tokens", format_count(self.used), format_count(self.budget))
        }
    }
}

/// `a / b` as a share, 0 to 1 (0 for no budget).
fn share_of(a: u64, b: u64) -> f32 {
    if b == 0 {
        return 0.0;
    }
    // Per mille, exact in a u16.
    let permille = a.saturating_mul(1_000).checked_div(b).unwrap_or(0).min(1_000);
    f32::from(u16::try_from(permille).unwrap_or(1_000)) / 1_000.0
}

/// The fill colour: the accent while thinking, gray when done.
fn fill(c: ChatcnHandle, status: ReasoningBudgetStatus) -> gui::Color {
    match status {
        ReasoningBudgetStatus::Streaming => c.get().accent,
        ReasoningBudgetStatus::Done => c.get().fg_subtle,
    }
}

/// The bar showing `props` (a value, or a closure that reads the reasoning).
#[must_use]
pub fn reasoning_budget_bar<M>(props: impl IntoValue<ReasoningBudgetProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let marks = move || {
            data.with(|p| {
                p.marks
                    .iter()
                    .filter(|m| **m > 0 && **m < p.budget)
                    .map(|m| (*m, share_of(*m, p.budget).to_bits()))
                    .collect::<Vec<_>>()
            })
        };
        div()
            .named("reasoning-budget-bar")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .text_size(12.0)
            .child(show(
                move || !data.with(|p| p.bare),
                move || {
                    div()
                        .aria_hidden(true)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .child(gui::text("Reasoning").text_color(move || c.get().fg_muted))
                        .child(
                            text_bound(move || data.with(|p| p.effort.clone().unwrap_or_default()))
                                .named("reasoning-budget-effort")
                                .font_weight(500)
                                .text_color(move || c.get().fg),
                        )
                        .child(div().flex_grow(1.0))
                        .child(
                            text_bound(move || data.with(ReasoningBudgetProps::words))
                                .named("reasoning-budget-words")
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                        )
                },
            ))
            .child(
                div()
                    .named("reasoning-budget-meter")
                    .role(Role::Meter)
                    .aria_label("Reasoning tokens".to_owned())
                    .aria_value(move || data.with(ReasoningBudgetProps::words))
                    .position(Position::Relative)
                    .height(4.0)
                    .radius(999.0)
                    .overflow(Overflow::Hidden)
                    .background(move || c.get().fill)
                    .child(
                        div()
                            .named("reasoning-budget-fill")
                            .aria_hidden(true)
                            .position(Position::Absolute)
                            .inset(0.0)
                            .radius(999.0)
                            .background(move || fill(c, data.with(|p| p.status)))
                            .translate_x(move || Calc::fraction(data.with(ReasoningBudgetProps::share) - 1.0))
                            .transition(Properties::TRANSFORM | Properties::COLORS)
                            .duration_ms(move || if motion::reduced() { 0.0 } else { 300.0 })
                            .ease(motion::EASE_OUT),
                    )
                    .child(each(
                        marks,
                        |(m, _)| *m,
                        move |row| {
                            div()
                                .named("reasoning-budget-mark")
                                .aria_hidden(true)
                                .position(Position::Absolute)
                                .top(0.0)
                                .bottom(0.0)
                                .width(1.5)
                                .left(move || Length::Fraction(row.with_item(|(_, bits)| f32::from_bits(*bits))))
                                .background(move || c.get().card)
                        },
                    )),
            )
    })
}

/// The ring showing `props` (a value, or a closure that reads the reasoning).
#[must_use]
pub fn reasoning_budget_ring<M>(props: impl IntoValue<ReasoningBudgetProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let d = Computed::new(move || f32::from(data.with(|p| p.size.max(16))));
        div()
            .named("reasoning-budget-ring")
            .role(Role::Meter)
            .aria_label("Reasoning tokens".to_owned())
            .aria_value(move || data.with(ReasoningBudgetProps::words))
            .position(Position::Relative)
            .flex_shrink(0.0)
            .size(move || d.get())
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            // The figures are drawn once per whole percent, colour and size.
            .child(dynamic_view(
                move || {
                    let status = data.with(|p| p.status);
                    let pct = (data.with(ReasoningBudgetProps::share) * 100.0).round().to_bits();
                    (
                        pct,
                        status,
                        fill(c, status).to_rgba8(),
                        c.get().fill.to_rgba8(),
                        d.get().to_bits(),
                    )
                },
                move |(pct, status, _, _, bits): &(u32, ReasoningBudgetStatus, [u8; 4], [u8; 4], u32)| {
                    let size = f32::from_bits(*bits);
                    let share = f32::from_bits(*pct) / 100.0;
                    let (ink, track) = gui::untrack(|| (fill(c, *status), c.get().fill));
                    let w = 3.0;
                    let r = (size - w) / 2.0;
                    let mut drawn = vec![gui::Path::circle(size / 2.0, size / 2.0, r).stroke(track, w)];
                    if share > 0.0 {
                        drawn.push(arc(size / 2.0, size / 2.0, r, 0.0, share).stroke(ink, w));
                    }
                    div()
                        .named("reasoning-budget-ring-arc")
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .inset(0.0)
                        .child(figures(drawn).size(size))
                        .into_element()
                },
            ))
            .child(
                text_bound(move || data.with(|p| format_tokens_compact(p.used)))
                    .named("reasoning-budget-ring-count")
                    .aria_hidden(true)
                    .tabular_nums(true)
                    .font_weight(500)
                    .text_size(move || if d.get() < 48.0 { 11.0 } else { 12.0 })
                    .text_color(move || c.get().fg),
            )
    })
}

/// One effort the picker offers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ReasoningEffortChoice {
    /// The value it sets: `high`.
    pub value: String,
    /// Its name: "High".
    pub label: String,
    /// Its token budget.
    pub budget: u64,
}

impl ReasoningEffortChoice {
    /// An effort `value` named `label` allowing `budget` tokens.
    #[must_use]
    pub fn new(value: impl Into<String>, label: impl Into<String>, budget: u64) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            budget,
        }
    }

    /// Low, Medium, High and Max: 1,024, 4,096, 8,192 and 32,768 tokens.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::new("low", "Low", 1_024),
            Self::new("medium", "Medium", 4_096),
            Self::new("high", "High", 8_192),
            Self::new("max", "Max", 32_768),
        ]
    }
}

/// What the picker offers.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReasoningEffortPickerProps {
    /// The efforts, lowest first.
    pub efforts: Vec<ReasoningEffortChoice>,
    /// Turned off while a reply streams.
    pub disabled: bool,
    /// The group's name.
    pub label: String,
}

impl Default for ReasoningEffortPickerProps {
    fn default() -> Self {
        Self {
            efforts: ReasoningEffortChoice::defaults(),
            disabled: false,
            label: "Reasoning effort".to_owned(),
        }
    }
}

impl ReasoningEffortPickerProps {
    setters!(efforts: Vec<ReasoningEffortChoice>, disabled: bool, label: String);
}

/// An effort picker being built: the choice is the caller's (`value`, `model`) or its own (`default_value`).
#[must_use]
pub struct ReasoningEffortPicker {
    props: gui::value::Value<ReasoningEffortPickerProps>,
    value: Bind<String>,
}

/// An effort picker over `props` (a value, or a closure).
pub fn reasoning_effort_picker<M>(props: impl IntoValue<ReasoningEffortPickerProps, M>) -> ReasoningEffortPicker {
    ReasoningEffortPicker {
        props: props.into_value(),
        value: Bind::default(),
    }
}

impl ReasoningEffortPicker {
    /// The choice is the caller's, both ways.
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The choice is the caller's, read from `value`; changes go to [`Self::on_change`].
    pub fn value<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        let value = value.into_value();
        self.value = self.value.with_value(move || crate::read(&value));
        self
    }

    /// The choice starts at `value`, kept by the picker.
    pub fn default_value(mut self, value: impl Into<String>) -> Self {
        self.value = self.value.with_default(value.into());
        self
    }

    /// Hears every choice.
    pub fn on_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}

impl IntoElement for ReasoningEffortPicker {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let value = once::use_model(value);
            let disabled = Computed::new(move || data.with(|p| p.disabled));
            // A key moved the choice: the thumb snaps and focus follows.
            let by_key = Signal::new(false);
            let efforts = move || data.with(|p| p.efforts.clone());
            let count = move || data.with(|p| p.efforts.len().max(1));
            let at = move || {
                let v = value.get().unwrap_or_default();
                data.with(|p| p.efforts.iter().position(|e| e.value == v))
            };
            let choose = move |i: usize, key: bool| {
                if disabled.get_untracked() {
                    return;
                }
                if let Some(e) = data.with_untracked(|p| p.efforts.get(i).cloned()) {
                    by_key.set(key);
                    value.set(e.value);
                }
            };
            let fraction = move || 1.0 / f32::from(u16::try_from(count()).unwrap_or(u16::MAX));
            let thumb = div()
                .named("reasoning-effort-thumb")
                .aria_hidden(true)
                .position(Position::Absolute)
                .top(4.0)
                .bottom(4.0)
                .left(4.0)
                .width(move || Length::Calc {
                    fraction: fraction(),
                    px: -8.0 * fraction(),
                })
                .display(move || if at().is_some() { Display::Flex } else { Display::None })
                .radius(move || c.get().radius.md)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .translate_x(move || Calc::fraction(f32::from(u16::try_from(at().unwrap_or(0)).unwrap_or(0))))
                .transition(Properties::TRANSFORM)
                .duration_ms(move || if by_key.get() || motion::reduced() { 0.0 } else { 180.0 })
                .ease(motion::EASE_OUT);
            div()
                .named("reasoning-effort-picker")
                .role(Role::RadioGroup)
                .aria_label(move || Some(data.with(|p| p.label.clone())))
                .position(Position::Relative)
                .display(Display::Flex)
                .padding(4.0)
                .radius(move || c.get().radius.lg)
                .background(move || c.get().inset)
                .opacity(move || if disabled.get() { 0.5 } else { 1.0 })
                .on_hover(move |h| {
                    if h {
                        by_key.set(false);
                    }
                })
                .on_key_down(move |ev| {
                    let Some(last) = gui::untrack(count).checked_sub(1) else {
                        return false;
                    };
                    // With nothing chosen yet, keys start from the first choice: it holds the tab stop.
                    let i = gui::untrack(at).unwrap_or(0);
                    let to = if ev.is(NamedKey::ArrowRight) || ev.is(NamedKey::ArrowDown) {
                        if i >= last { 0 } else { i.saturating_add(1) }
                    } else if ev.is(NamedKey::ArrowLeft) || ev.is(NamedKey::ArrowUp) {
                        i.checked_sub(1).unwrap_or(last)
                    } else if ev.is(NamedKey::Home) {
                        0
                    } else if ev.is(NamedKey::End) {
                        last
                    } else {
                        return false;
                    };
                    choose(to, true);
                    true
                })
                .child(thumb)
                .child(each(
                    efforts,
                    |e| e.value.clone(),
                    move |row| {
                        let chosen = move || at() == Some(row.index());
                        let handle = FocusHandle::new();
                        // A key moved the choice here: focus follows it.
                        let _follow = gui::watch(chosen, move |on, _| {
                            if *on && by_key.get_untracked() {
                                handle.focus();
                            }
                        });
                        let i = Interaction::new();
                        let rank = move || row.index();
                        div()
                            .named("reasoning-effort-choice")
                            .role(Role::RadioButton)
                            .interaction(i)
                            .track_focus(handle)
                            .tab_stop(move || chosen() || (at().is_none() && rank() == 0))
                            .disabled(move || disabled.get())
                            .aria_label(move || Some(row.with_item(|e| e.label.clone())))
                            .aria_description(move || {
                                row.with_item(|e| format!("{} tokens", format_tokens_compact(e.budget)))
                            })
                            .aria_checked(move || Some(Toggled::from(chosen())))
                            .position(Position::Relative)
                            .flex_grow(1.0)
                            .flex_basis(0.0)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .padding_x(10.0)
                            .padding_y(8.0)
                            .radius(move || c.get().radius.md)
                            .cursor(move || {
                                if disabled.get() {
                                    Cursor::Default
                                } else {
                                    Cursor::Pointer
                                }
                            })
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| choose(row.index(), false))
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .child(
                                        text_bound(move || row.with_item(|e| e.label.clone()))
                                            .flex_grow(1.0)
                                            .font_weight(500)
                                            .text_size(13.0)
                                            .text_color(move || if chosen() { c.get().fg } else { c.get().fg_muted }),
                                    )
                                    .child(bars(c, move || rank().saturating_add(1), chosen)),
                            )
                            .child(
                                text_bound(move || {
                                    row.with_item(|e| format!("{} tokens", format_tokens_compact(e.budget)))
                                })
                                .text_size(11.0)
                                .text_color(move || c.get().fg_subtle),
                            )
                    },
                ))
        })
        .into_element()
    }
}

/// Four rising bars, the first `lit()` lit.
fn bars(
    c: ChatcnHandle,
    lit: impl Fn() -> usize + Copy + 'static,
    chosen: impl Fn() -> bool + Copy + 'static,
) -> gui::Div {
    div()
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::End)
        .gap(1.5)
        .height(10.0)
        .children((0..4_u8).map(move |k| {
            div()
                .width(2.0)
                .height(f32::from(k).mul_add(2.0, 4.0))
                .radius(0.5)
                .background(move || {
                    if usize::from(k) < lit() && chosen() {
                        c.get().fg
                    } else if usize::from(k) < lit() {
                        c.get().fg_muted
                    } else {
                        c.get().fill_active
                    }
                })
        }))
}
