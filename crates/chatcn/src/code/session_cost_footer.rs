//! Session cost footer: the status bar under a coding session. The model with a dot for what it is doing, tokens
//! in and out, the cost and the session clock, all live, and a hairline along the top edge that fills toward the
//! budget (amber from 80%, red from 95%). Hovering or focusing the numbers opens the breakdown, a table of what
//! each part cost with a bar for its share; Enter pins it, Escape closes it.
//!
//! The bar is a labelled group, not a live region, so the ticking clock is never read out. gui has no wall clock,
//! so the clock counts on from `elapsed_ms` (the time so far when these props were made) while running. Costs are
//! in cents.

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, FocusHandle, Icon, NamedKey, Role, Signal, div, icon, text, text_bound};

use crate::code::glyphs;
use crate::code::parts::{bar, format_cents, format_clock, format_tokens, outline, rolling, share};
use crate::hooks::use_elapsed;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What the session is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SessionStatus {
    /// Working: a blue dot and a running clock.
    Running,
    /// Done or waiting for the next prompt: a gray dot.
    #[default]
    Idle,
    /// Stopped at the budget: an amber dot.
    Paused,
}

impl SessionStatus {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Running => "Working",
            Self::Idle => "Idle",
            Self::Paused => "Paused",
        }
    }
}

/// One line of the breakdown: cached input, input, output, sandbox time.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SessionCostLine {
    /// What it is.
    pub label: String,
    /// Its tokens, when it is counted in tokens.
    pub tokens: Option<u64>,
    /// What it cost, in cents.
    pub cents: u64,
    /// A note beside it (`90% cache hits`, `14 min`).
    pub detail: Option<String>,
}

impl SessionCostLine {
    setters!(label: String, tokens: Option<u64>, cents: u64, detail: Option<String>);

    /// `label` costing `cents`.
    #[must_use]
    pub fn new(label: impl Into<String>, cents: u64) -> Self {
        Self {
            label: label.into(),
            cents,
            ..Self::default()
        }
    }
}

/// Where the cost stands against the budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BudgetLevel {
    /// Under 80%.
    Fine,
    /// From 80%.
    Near,
    /// From 95%.
    At,
}

/// What the footer shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SessionCostFooterProps {
    /// The model at work.
    pub model: String,
    /// Input tokens so far.
    pub input_tokens: u64,
    /// Output tokens so far.
    pub output_tokens: u64,
    /// The cost so far, in cents.
    pub cents: u64,
    /// What the cost is made of, for the breakdown.
    pub breakdown: Vec<SessionCostLine>,
    /// Working, idle or paused.
    pub status: SessionStatus,
    /// The session's time so far when these props were made (the final time once idle).
    pub elapsed_ms: u64,
    /// The budget in cents: the hairline fills toward it.
    pub budget_cents: Option<u64>,
    /// Usage has not arrived: a skeleton in the bar's shape.
    pub loading: bool,
    /// Why there are no numbers and how to fix it.
    pub error: Option<String>,
}

impl SessionCostFooterProps {
    setters!(
        model: String,
        input_tokens: u64,
        output_tokens: u64,
        cents: u64,
        breakdown: Vec<SessionCostLine>,
        status: SessionStatus,
        elapsed_ms: u64,
        budget_cents: Option<u64>,
        loading: bool,
        error: Option<String>,
    );

    /// `model` at `status`.
    #[must_use]
    pub fn new(model: impl Into<String>, status: SessionStatus) -> Self {
        Self {
            model: model.into(),
            status,
            ..Self::default()
        }
    }

    /// The cost's share of the budget, 0 to 1 (none without a budget).
    #[must_use]
    pub fn used(&self) -> Option<f32> {
        self.budget_cents.map(|b| share(self.cents, b))
    }

    /// Where the cost stands against the budget.
    #[must_use]
    pub fn level(&self) -> Option<BudgetLevel> {
        self.budget_cents.map(|b| {
            let per_cent = self.cents.saturating_mul(100).checked_div(b).unwrap_or(100);
            if per_cent >= 95 {
                BudgetLevel::At
            } else if per_cent >= 80 {
                BudgetLevel::Near
            } else {
                BudgetLevel::Fine
            }
        })
    }

    /// The budget note: `86% of budget`, `Paused at budget`, or nothing while under 80%.
    #[must_use]
    pub fn note(&self) -> Option<String> {
        if self.status == SessionStatus::Paused {
            return Some("Paused at budget".to_owned());
        }
        let b = self.budget_cents?;
        let per_cent = self.cents.saturating_mul(100).checked_div(b).unwrap_or(100);
        (per_cent >= 80).then(|| format!("{per_cent}% of budget"))
    }
}

/// A session cost footer being built.
#[must_use]
pub struct SessionCostFooter {
    props: Value<SessionCostFooterProps>,
    on_raise_budget: Option<Callback<()>>,
}

/// A session cost footer showing `props` (a value, or a closure that reads the running totals).
pub fn session_cost_footer<M>(props: impl IntoValue<SessionCostFooterProps, M>) -> SessionCostFooter {
    SessionCostFooter {
        props: props.into_value(),
        on_raise_budget: None,
    }
}

impl SessionCostFooter {
    /// Shows Raise budget while paused at the budget.
    pub fn on_raise_budget(mut self, f: impl Fn() + 'static) -> Self {
        self.on_raise_budget = Some(Callback::new(move |()| f()));
        self
    }
}

fn level_ink(c: ChatcnHandle, l: Option<BudgetLevel>) -> gui::Color {
    let t = c.get();
    match l {
        Some(BudgetLevel::At) => t.status.red.fg,
        Some(BudgetLevel::Near) => t.status.amber.fg,
        _ => t.fg,
    }
}

fn divider(c: ChatcnHandle) -> Div {
    div()
        .aria_hidden(true)
        .width(1.0)
        .height(14.0)
        .flex_shrink(0.0)
        .background(move || c.get().border)
}

/// A quiet label and its number, heard as `heard`.
fn figure(c: ChatcnHandle, label: &'static str, heard: &'static str, value: impl Fn() -> String + 'static) -> Div {
    let said = Computed::new(value);
    div()
        .role(Role::Group)
        .aria_label(move || Some(format!("{heard}: {}", said.get())))
        .display(Display::Flex)
        .align_items(Align::Baseline)
        .gap(6.0)
        .flex_shrink(0.0)
        .child(text(label).aria_hidden(true).text_color(move || c.get().fg_subtle))
        .child(
            text_bound(move || said.get())
                .aria_hidden(true)
                .tabular_nums(true)
                .font_weight(500),
        )
}

impl IntoElement for SessionCostFooter {
    fn into_element(self) -> Element {
        let Self { props, on_raise_budget } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let status = Computed::new(move || data.with(|p| p.status));
            let level = Computed::new(move || data.with(SessionCostFooterProps::level));
            let up = use_elapsed(move || status.get() == SessionStatus::Running);
            let seconds = move || {
                let base = data.with(|p| p.elapsed_ms) / 1_000;
                if status.get() == SessionStatus::Running {
                    base.saturating_add(up.seconds())
                } else {
                    base
                }
            };
            // The breakdown: open while the numbers are hovered or focused, pinned by Enter, closed by Escape
            // until the pointer and focus have both left. Hover and focus are held as signals (an `Interaction`
            // read in a `show` condition before its node mounts is not tracked).
            let i = Interaction::new();
            let focus = FocusHandle::new();
            let hovered = Signal::new(false);
            let pinned = Signal::new(false);
            let dismissed = Signal::new(false);
            let _away = gui::watch(
                move || hovered.get() || focus.is_focused(),
                move |near, _| {
                    if !*near {
                        dismissed.set(false);
                        pinned.set(false);
                    }
                },
            );
            let open = move || {
                data.with(|p| !p.breakdown.is_empty() && !p.loading && p.error.is_none())
                    && !dismissed.get()
                    && (pinned.get() || hovered.get() || focus.is_focused())
            };
            let numbers = move || {
                div()
                    .named("session-cost-numbers")
                    .interaction(i)
                    .track_focus(focus)
                    .on_hover(move |h| hovered.set(h))
                    .focusable()
                    .role(Role::Button)
                    .aria_label("Usage")
                    .aria_expanded(move || Some(open()))
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(12.0)
                    .min_width(0.0)
                    .height(28.0)
                    .padding_x(4.0)
                    .radius(move || c.get().radius.sm)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_key_down(move |ev| {
                        if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                            dismissed.set(false);
                            pinned.set(!pinned.get_untracked());
                            true
                        } else if ev.is(NamedKey::Escape) && open() {
                            dismissed.set(true);
                            pinned.set(false);
                            true
                        } else {
                            false
                        }
                    })
                    .child(figure(c, "in", "Input tokens", move || {
                        format_tokens(data.with(|p| p.input_tokens))
                    }))
                    .child(figure(c, "out", "Output tokens", move || {
                        format_tokens(data.with(|p| p.output_tokens))
                    }))
                    .child(divider(c))
                    .child(
                        div()
                            .named("session-cost-cost")
                            .role(Role::Group)
                            .aria_label(move || {
                                Some(data.with(|p| match p.budget_cents {
                                    Some(b) => format!("Cost: {} of {}", format_cents(p.cents), format_cents(b)),
                                    None => format!("Cost: {}", format_cents(p.cents)),
                                }))
                            })
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .flex_shrink(0.0)
                            .child(
                                icon(glyphs::coins())
                                    .size(13.0)
                                    .aria_hidden(true)
                                    .text_color(move || c.get().fg_subtle),
                            )
                            .child(
                                rolling(12.0, move || format_cents(data.with(|p| p.cents)))
                                    .aria_hidden(true)
                                    .font_weight(500)
                                    .text_color(move || level_ink(c, level.get())),
                            )
                            .child(show(
                                move || data.with(|p| p.budget_cents.is_some()),
                                move || {
                                    text_bound(move || {
                                        format!("of {}", format_cents(data.with(|p| p.budget_cents.unwrap_or(0))))
                                    })
                                    .aria_hidden(true)
                                    .tabular_nums(true)
                                    .text_color(move || c.get().fg_subtle)
                                },
                            )),
                    )
                    .child(divider(c))
                    .child(
                        div()
                            .named("session-cost-time")
                            .role(Role::Group)
                            .aria_label(move || Some(format!("Time: {}", format_clock(seconds()))))
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .flex_shrink(0.0)
                            .child(
                                icon(Icon::Clock)
                                    .size(13.0)
                                    .aria_hidden(true)
                                    .text_color(move || c.get().fg_subtle),
                            )
                            .child(
                                text_bound(move || format_clock(seconds()))
                                    .named("session-cost-clock")
                                    .aria_hidden(true)
                                    .tabular_nums(true)
                                    .font_weight(500),
                            ),
                    )
            };
            let has_raise = on_raise_budget.is_some();
            let raise = on_raise_budget;
            div()
                .named("session-cost-footer")
                .role(Role::Group)
                .aria_label("Session usage")
                .position(Position::Relative)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .text_size(12.0)
                .text_color(move || c.get().fg)
                .child(
                    div()
                        .named("session-cost-hairline")
                        .aria_hidden(true)
                        .height(1.0)
                        .background(move || c.get().border)
                        .child(
                            div()
                                .named("session-cost-fill")
                                .height(1.0)
                                .width(move || pct(data.with(|p| p.used()).unwrap_or(0.0).clamp(0.0, 1.0) * 100.0))
                                .background(move || {
                                    let t = c.get();
                                    match level.get() {
                                        Some(BudgetLevel::At) => t.status.red.fg,
                                        Some(BudgetLevel::Near) => t.status.amber.fg,
                                        _ => t.fg_muted,
                                    }
                                })
                                .transition(Properties::ALL)
                                .duration_ms(if motion::reduced() { 0.0 } else { 500.0 })
                                .ease(motion::EASE_OUT),
                        ),
                )
                .child(
                    div()
                        .named("session-cost-bar")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(10.0)
                        .height(36.0)
                        .padding_x(12.0)
                        .child(
                            show(
                                move || data.with(|p| p.loading),
                                move || {
                                    div()
                                        .named("session-cost-skeleton")
                                        .aria_label("Loading usage")
                                        .display(Display::Flex)
                                        .gap(12.0)
                                        .child(bar(c, 64.0))
                                        .child(bar(c, 96.0))
                                        .child(bar(c, 48.0))
                                },
                            )
                            .or_else(move || {
                                let raise = raise.clone();
                                show(
                                    move || data.with(|p| p.error.is_some()),
                                    move || {
                                        div()
                                            .named("session-cost-error")
                                            .role(Role::Alert)
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .gap(8.0)
                                            .min_width(0.0)
                                            .child(
                                                icon(Icon::CircleAlert)
                                                    .size(14.0)
                                                    .text_color(move || c.get().status.red.fg),
                                            )
                                            .child(
                                                text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                                                    .text_color(move || c.get().fg_muted)
                                                    .truncate(true)
                                                    .nowrap(true)
                                                    .min_width(0.0),
                                            )
                                    },
                                )
                                .or_else(move || {
                                    let raise = raise.clone();
                                    div()
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .gap(10.0)
                                        .flex_grow(1.0)
                                        .min_width(0.0)
                                        .child(
                                            div()
                                                .named("session-cost-model")
                                                .role(Role::Group)
                                                .aria_label(move || {
                                                    Some(format!(
                                                        "{}, {}",
                                                        data.with(|p| p.model.clone()),
                                                        status.get().word()
                                                    ))
                                                })
                                                .display(Display::Flex)
                                                .align_items(Align::Center)
                                                .gap(8.0)
                                                .min_width(0.0)
                                                .child(
                                                    div()
                                                        .named("session-cost-dot")
                                                        .aria_hidden(true)
                                                        .size(6.0)
                                                        .radius(999.0)
                                                        .flex_shrink(0.0)
                                                        .background(move || {
                                                            let t = c.get();
                                                            match status.get() {
                                                                SessionStatus::Running => t.status.blue.fg,
                                                                SessionStatus::Paused => t.status.amber.fg,
                                                                SessionStatus::Idle => t.fg_subtle,
                                                            }
                                                        }),
                                                )
                                                .child(
                                                    text_bound(move || data.with(|p| p.model.clone()))
                                                        .aria_hidden(true)
                                                        .font_weight(500)
                                                        .truncate(true)
                                                        .nowrap(true)
                                                        .min_width(0.0),
                                                ),
                                        )
                                        .child(divider(c))
                                        .child(numbers())
                                        .child(div().flex_grow(1.0))
                                        .child(show(
                                            move || data.with(|p| p.note().is_some()),
                                            move || {
                                                text_bound(move || data.with(|p| p.note().unwrap_or_default()))
                                                    .named("session-cost-note")
                                                    .nowrap(true)
                                                    .text_color(move || level_ink(c, Some(BudgetLevel::Near)))
                                            },
                                        ))
                                        .child(show(
                                            move || status.get() == SessionStatus::Paused && has_raise,
                                            move || {
                                                let raise = raise.clone();
                                                outline("session-cost-raise")
                                                    .aria_label("Raise budget")
                                                    .child(text("Raise budget"))
                                                    .on_click(move |_| {
                                                        if let Some(f) = &raise {
                                                            let _ = f.call(());
                                                        }
                                                    })
                                            },
                                        ))
                                })
                            }),
                        ),
                )
                .child(show(open, move || breakdown(c, data)))
        })
        .into_element()
    }
}

/// The breakdown: a table of each line, its tokens, its cost and a bar for its share, then the total.
fn breakdown(c: ChatcnHandle, data: Computed<SessionCostFooterProps>) -> Div {
    let total = move || data.with(|p| p.breakdown.iter().fold(0_u64, |t, l| t.saturating_add(l.cents)));
    let cell = |w: f32| div().width(w).flex_shrink(0.0).role(Role::Cell);
    div()
        .named("session-cost-breakdown")
        .role(Role::Table)
        .aria_label("Cost breakdown")
        .position(Position::Absolute)
        .bottom(pct(100.0))
        .left(12.0)
        .margin_bottom(6.0)
        .width(320.0)
        .padding(10.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().surface)
        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
        .animation(motion::enter(motion::POPOVER))
        .child(each(
            move || data.with(|p| p.breakdown.clone()),
            |l: &SessionCostLine| l.label.clone(),
            move |row: Row<SessionCostLine, String>| {
                let line_share = move || row.with_item(|l| share(l.cents, total()));
                div()
                    .named("session-cost-line")
                    .role(Role::Row)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .child(
                        cell(96.0).child(
                            text_bound(move || row.with_item(|l| l.label.clone()))
                                .text_color(move || c.get().fg_muted)
                                .truncate(true)
                                .nowrap(true),
                        ),
                    )
                    .child(
                        cell(48.0).child(
                            text_bound(move || row.with_item(|l| l.tokens.map(format_tokens).unwrap_or_default()))
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_subtle),
                        ),
                    )
                    .child(
                        div().flex_grow(1.0).aria_hidden(true).child(
                            div().height(4.0).radius(999.0).background(move || c.get().fill).child(
                                div()
                                    .height(4.0)
                                    .radius(999.0)
                                    .width(move || pct(line_share() * 100.0))
                                    .background(move || c.get().fg_muted),
                            ),
                        ),
                    )
                    .child(
                        cell(56.0).child(
                            text_bound(move || row.with_item(|l| format_cents(l.cents)))
                                .tabular_nums(true)
                                .font_weight(500),
                        ),
                    )
            },
        ))
        .child(
            div()
                .named("session-cost-total")
                .role(Role::Row)
                .display(Display::Flex)
                .justify_content(Justify::Between)
                .padding_top(6.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .child(div().role(Role::Cell).child(text("Total").font_weight(500)))
                .child(
                    div().role(Role::Cell).child(
                        text_bound(move || format_cents(total()))
                            .tabular_nums(true)
                            .font_weight(500),
                    ),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_budget_reads_in_words_from_eighty_percent() {
        let p = SessionCostFooterProps::new("m", SessionStatus::Running)
            .cents(861)
            .budget_cents(Some(1_000));
        assert_eq!(p.level(), Some(BudgetLevel::Near));
        assert_eq!(p.note().as_deref(), Some("86% of budget"));
        assert_eq!(p.clone().cents(500).note(), None);
        assert_eq!(p.clone().cents(960).level(), Some(BudgetLevel::At));
        assert_eq!(
            p.status(SessionStatus::Paused).note().as_deref(),
            Some("Paused at budget")
        );
    }
}
