//! Risk for an agent's action in three levels, each with the shape road signs taught everyone (a circle for low, a
//! triangle for medium, an octagon for high), so the level reads without colour: a badge, a meter with the factors,
//! and a gate where high risk takes a press and hold.
//!
//! The badge with a reason or factors is a button that opens them in a popover (Enter or Space, Escape closes). The
//! meter is an image named with the level and its factors. The gate approves on one click below high; at high it
//! asks for a hold, by pointer or by a held Enter or Space (gui reports no key release, so a held key is known by its
//! auto-repeat: a tap never confirms, a repeat never toggles). Approve and Deny are one answer per status.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{dynamic_view, each, once::component, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, DragPhase, Easing, Element, Icon, NamedKey, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{Latest, OnePress, Timer, announcer, col, glyph, row};
use crate::computer_use::{HOLD_MS, KEY_ALIVE_MS, KEY_REPEAT_MS};
use crate::theme::{ChatcnHandle, ChatcnTokens, StatusTone, use_chatcn};
use crate::{motion, read};

/// How risky an action is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RiskLevel {
    /// Reads or changes little, and can be undone.
    #[default]
    Low,
    /// Changes things that can be put back.
    Medium,
    /// Spends money or cannot be undone.
    High,
}

impl RiskLevel {
    /// Its shape: a circle, a triangle, an octagon.
    #[must_use]
    pub fn glyph(self) -> Icon {
        match self {
            Self::Low => Icon::CircleDot,
            Self::Medium => Icon::TriangleAlert,
            Self::High => glyphs::octagon_minus(),
        }
    }

    /// The level's word (`Low`).
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    /// The badge's words (`High risk`).
    #[must_use]
    pub fn label(self) -> String {
        format!("{} risk", self.word())
    }

    /// Its zone on the meter, as a share of the scale: low the first third, high the last.
    #[must_use]
    pub const fn zone(self) -> (f32, f32) {
        match self {
            Self::Low => (0.0, 1.0 / 3.0),
            Self::Medium => (1.0 / 3.0, 2.0 / 3.0),
            Self::High => (2.0 / 3.0, 1.0),
        }
    }

    /// The tint of the level: green, amber, red. A tint only; the shape and the word carry the level.
    #[must_use]
    pub const fn tone(self, t: &ChatcnTokens) -> StatusTone {
        match self {
            Self::Low => t.status.green,
            Self::Medium => t.status.amber,
            Self::High => t.status.red,
        }
    }
}

/// Where the meter's marker stands for `level` and `score`: the score clamped into the level's zone, so the marker
/// never says another level than the word; the zone's middle when there is no score or it is not a number.
#[must_use]
pub fn marker_at(level: RiskLevel, score: Option<f32>) -> f32 {
    let (lo, hi) = level.zone();
    match score {
        Some(s) if s.is_finite() => s.clamp(lo, hi),
        _ => f32::midpoint(lo, hi),
    }
}

/// One thing that makes an action risky, with how much it weighs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct RiskFactor {
    /// What it is (`Spends money`).
    pub label: String,
    /// Its weight, shown as `+3`.
    pub weight: Option<u32>,
}

impl RiskFactor {
    /// A factor weighing `weight`.
    #[must_use]
    pub fn new(label: impl Into<String>, weight: Option<u32>) -> Self {
        Self {
            label: label.into(),
            weight,
        }
    }
}

impl From<&str> for RiskFactor {
    fn from(label: &str) -> Self {
        Self::new(label, None)
    }
}

impl From<String> for RiskFactor {
    fn from(label: String) -> Self {
        Self::new(label, None)
    }
}

/// The factors in words, for a reader (`Spends money, Cannot be undone`).
fn factors_text(factors: &[RiskFactor]) -> String {
    factors
        .iter()
        .map(|f| match f.weight {
            Some(w) => format!("{} (weight {w})", f.label),
            None => f.label.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The badge's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RiskSize {
    /// Dense lists and sentences.
    Sm,
    /// The default.
    #[default]
    Md,
    /// Headers.
    Lg,
}

impl RiskSize {
    const fn height(self) -> f32 {
        match self {
            Self::Sm => 20.0,
            Self::Md => 24.0,
            Self::Lg => 28.0,
        }
    }

    const fn text(self) -> f32 {
        match self {
            Self::Sm => 11.0,
            Self::Md => 12.0,
            Self::Lg => 13.0,
        }
    }

    const fn glyph(self) -> f32 {
        match self {
            Self::Sm => 11.0,
            Self::Md => 13.0,
            Self::Lg => 15.0,
        }
    }
}

/// A badge with its word, or the shape alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RiskBadgeVariant {
    /// Shape and word.
    #[default]
    Badge,
    /// The shape alone, labelled for readers.
    Glyph,
}

/// What a risk badge shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct RiskBadgeProps {
    /// The level.
    pub level: RiskLevel,
    /// Its size.
    pub size: RiskSize,
    /// Badge or glyph.
    pub variant: RiskBadgeVariant,
    /// Why it is rated so; with factors, the badge opens them in a popover.
    pub reason: Option<String>,
    /// What makes it risky.
    pub factors: Vec<RiskFactor>,
    /// The words in place of `High risk`, for translation.
    pub label: Option<String>,
}

impl RiskBadgeProps {
    /// A badge for `level`.
    #[must_use]
    pub fn new(level: RiskLevel) -> Self {
        Self {
            level,
            ..Self::default()
        }
    }

    setters!(
        level: RiskLevel,
        size: RiskSize,
        variant: RiskBadgeVariant,
        reason: Option<String>,
        factors: Vec<RiskFactor>,
        label: Option<String>
    );

    fn word(&self) -> String {
        self.label.clone().unwrap_or_else(|| self.level.label())
    }

    fn explains(&self) -> bool {
        self.reason.is_some() || !self.factors.is_empty()
    }
}

/// A risk badge being built.
#[must_use]
pub struct RiskBadge {
    props: Value<RiskBadgeProps>,
}

/// A badge for a level: `risk_badge(RiskBadgeProps::new(RiskLevel::High))`. Put it in a sentence as a paragraph's
/// inline child.
pub fn risk_badge<M>(props: impl IntoValue<RiskBadgeProps, M>) -> RiskBadge {
    RiskBadge {
        props: props.into_value(),
    }
}

impl IntoElement for RiskBadge {
    fn into_element(self) -> Element {
        let props = self.props;
        component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || read(&props));
            let level = Computed::new(move || data.with(|p| p.level));
            let size = Computed::new(move || data.with(|p| p.size));
            let glyph_only = Computed::new(move || data.with(|p| p.variant) == RiskBadgeVariant::Glyph);
            // The look is the same with or without a reason; the reason makes it a button that opens a popover.
            dynamic_view(
                move || data.with(RiskBadgeProps::explains),
                move |&explains| {
                    let face =
                        face(c, level, size, glyph_only).aria_label(move || Some(data.with(RiskBadgeProps::word)));
                    if !explains {
                        return face
                            .role(move || if glyph_only.get() { Role::Image } else { Role::Group })
                            .into_element();
                    }
                    let i = Interaction::new();
                    let trigger = face
                        .named("risk-badge-trigger")
                        .role(Role::Button)
                        .focusable()
                        .interaction(i)
                        .cursor(Cursor::Pointer)
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)));
                    crate::primitives::popover::popover(trigger, move |p| {
                        p.padding(12.0).child(reasons(c, data).max_width(280.0))
                    })
                    .into_element()
                },
            )
        })
        .into_element()
    }
}

/// The badge's face: the shape and the word on the level's tint, or the shape alone.
fn face(c: ChatcnHandle, level: Computed<RiskLevel>, size: Computed<RiskSize>, glyph_only: Computed<bool>) -> gui::Div {
    let tone = move || level.get().tone(&c.get());
    row(4.0)
        .named("risk-badge")
        .inline(true)
        .flex_shrink(0.0)
        .height(move || {
            if glyph_only.get() {
                size.get().glyph() + 4.0
            } else {
                size.get().height()
            }
        })
        .padding_x(move || {
            if glyph_only.get() {
                0.0
            } else {
                size.get().height() / 4.0
            }
        })
        .radius(move || c.get().radius.sm)
        .border(move || if glyph_only.get() { 0.0 } else { 1.0 })
        .border_color(move || tone().border)
        .background(move || (!glyph_only.get()).then(|| tone().bg))
        .text_size(move || size.get().text())
        .font_weight(600)
        .text_color(move || c.get().fg)
        .child(div().text_color(move || tone().fg).child(dynamic_view(
            move || (level.get(), size.get()),
            |&(l, s)| glyph(l.glyph(), if s == RiskSize::Lg { 15.0 } else { s.glyph() }),
        )))
        .child(show(
            move || !glyph_only.get(),
            move || text_bound(move || level.get().label()).aria_hidden(true).nowrap(true),
        ))
}

/// The reason and the factors, for the badge's popover.
fn reasons(c: ChatcnHandle, data: Computed<RiskBadgeProps>) -> gui::Div {
    col(8.0)
        .named("risk-badge-reasons")
        .child(
            text_bound(move || data.with(RiskBadgeProps::word))
                .font_weight(600)
                .text_size(13.0),
        )
        .child(show(
            move || data.with(|p| p.reason.is_some()),
            move || {
                text_bound(move || data.with(|p| p.reason.clone()).unwrap_or_default())
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(factor_chips(c, Computed::new(move || data.with(|p| p.factors.clone()))))
}

/// The factors as chips, with their weight.
fn factor_chips(c: ChatcnHandle, factors: Computed<Vec<RiskFactor>>) -> gui::Div {
    row(6.0).named("risk-factors").flex_wrap(true).child(each(
        move || factors.get(),
        |f: &RiskFactor| f.label.clone(),
        move |item| {
            row(6.0)
                .named("risk-factor")
                .height(24.0)
                .padding_x(8.0)
                .radius(move || c.get().radius.sm)
                .background(move || c.get().fill)
                .text_size(11.0)
                .child(text_bound(move || item.with_item(|f| f.label.clone())))
                .child(show(
                    move || item.with_item(|f| f.weight.is_some()),
                    move || {
                        text_bound(move || item.with_item(|f| f.weight.map(|w| format!("+{w}")).unwrap_or_default()))
                            .text_color(move || c.get().fg_subtle)
                    },
                ))
        },
    ))
}

/// What a risk meter shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct RiskMeterProps {
    /// The level.
    pub level: RiskLevel,
    /// What makes it risky.
    pub factors: Vec<RiskFactor>,
    /// Where the marker stands, 0 to 1; kept inside the level's zone.
    pub score: Option<f32>,
}

impl RiskMeterProps {
    /// A meter at `level`.
    #[must_use]
    pub fn new(level: RiskLevel) -> Self {
        Self {
            level,
            ..Self::default()
        }
    }

    setters!(level: RiskLevel, factors: Vec<RiskFactor>, score: Option<f32>);
}

/// The meter's reader name: the level and its factors.
fn meter_name(level: RiskLevel, factors: &[RiskFactor]) -> String {
    if factors.is_empty() {
        level.label()
    } else {
        format!("{}: {}", level.label(), factors_text(factors))
    }
}

/// The level on a three zone scale with its factors.
pub fn risk_meter<M>(props: impl IntoValue<RiskMeterProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || read(&props));
        let level = Computed::new(move || data.with(|p| p.level));
        let at = Computed::new(move || data.with(|p| marker_at(p.level, p.score)));
        meter(c, level, at, Computed::new(move || data.with(|p| p.factors.clone())))
    })
    .into_element()
}

fn meter(
    c: ChatcnHandle,
    level: Computed<RiskLevel>,
    at: Computed<f32>,
    factors: Computed<Vec<RiskFactor>>,
) -> gui::Div {
    let zone = move |l: RiskLevel| {
        div()
            .flex_grow(1.0)
            .flex_basis(0.0)
            .height(6.0)
            .radius(3.0)
            .background(move || {
                let t = l.tone(&c.get());
                Some(if level.get() == l { t.border } else { t.bg })
            })
            .transition(Properties::BACKGROUND)
            .duration_ms(motion::PANEL * 1000.0)
    };
    let word = move |l: RiskLevel| {
        text(l.word())
            .flex_grow(1.0)
            .flex_basis(0.0)
            .text_align(TextAlign::Center)
            .text_size(11.0)
            .font_weight(move || if level.get() == l { 600 } else { 400 })
            .text_color(move || {
                if level.get() == l {
                    c.get().fg
                } else {
                    c.get().fg_subtle
                }
            })
    };
    col(8.0)
        .named("risk-meter")
        .role(Role::Image)
        .aria_label(move || Some(factors.with(|f| meter_name(level.get(), f))))
        .child(
            div()
                .aria_hidden(true)
                .position(Position::Relative)
                .padding_top(12.0)
                .child(
                    row(2.0)
                        .child(zone(RiskLevel::Low))
                        .child(zone(RiskLevel::Medium))
                        .child(zone(RiskLevel::High)),
                )
                .child(
                    col(0.0)
                        .named("risk-meter-marker")
                        .position(Position::Absolute)
                        .top(Length::Px(0.0))
                        .left(move || pct(at.get() * 100.0))
                        .margin_left(-3.0)
                        .align_items(Align::Center)
                        .transition(Properties::INSET)
                        .duration_ms(motion::PANEL * 1000.0)
                        .ease(motion::EASE_OUT)
                        .text_color(move || level.get().tone(&c.get()).fg)
                        .child(
                            div()
                                .size(6.0)
                                .radius(3.0)
                                .background(move || Some(level.get().tone(&c.get()).fg)),
                        )
                        .child(
                            div()
                                .width(2.0)
                                .height(12.0)
                                .background(move || Some(level.get().tone(&c.get()).fg)),
                        ),
                ),
        )
        .child(
            row(2.0)
                .aria_hidden(true)
                .child(word(RiskLevel::Low))
                .child(word(RiskLevel::Medium))
                .child(word(RiskLevel::High)),
        )
        .child(show(
            move || factors.with(|f| !f.is_empty()),
            move || factor_chips(c, factors).aria_hidden(true),
        ))
}

/// Where a gate stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RiskGateStatus {
    /// Waiting for a person.
    #[default]
    Pending,
    /// Approved.
    Approved,
    /// Denied.
    Denied,
}

/// The gate's words, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RiskGateLabels {
    /// The one-click approve.
    pub approve: String,
    /// The hold to approve.
    pub hold: String,
    /// Deny.
    pub deny: String,
    /// The approved line.
    pub approved: String,
    /// The denied line.
    pub denied: String,
}

impl Default for RiskGateLabels {
    fn default() -> Self {
        Self {
            approve: "Approve".to_owned(),
            hold: "Hold to approve".to_owned(),
            deny: "Deny".to_owned(),
            approved: "Approved".to_owned(),
            denied: "Denied".to_owned(),
        }
    }
}

/// What a risk gate shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct RiskGateProps {
    /// The level.
    pub level: RiskLevel,
    /// What the agent wants to do.
    pub action: String,
    /// What it means, under the action.
    pub reason: Option<String>,
    /// What makes it risky.
    pub factors: Vec<RiskFactor>,
    /// The meter's marker, 0 to 1.
    pub score: Option<f32>,
    /// How long to hold, milliseconds; none takes 1200 at high and a click (0) below.
    pub hold_ms: Option<u64>,
    /// The status, when the caller keeps it; none: the gate keeps it.
    pub status: Option<RiskGateStatus>,
    /// The words.
    pub labels: RiskGateLabels,
    /// Approved.
    pub on_approve: Option<Callback<()>>,
    /// Denied.
    pub on_deny: Option<Callback<()>>,
}

impl RiskGateProps {
    /// A gate for `action` at `level`.
    #[must_use]
    pub fn new(level: RiskLevel, action: impl Into<String>) -> Self {
        Self {
            level,
            action: action.into(),
            ..Self::default()
        }
    }

    setters!(
        level: RiskLevel,
        action: String,
        reason: Option<String>,
        factors: Vec<RiskFactor>,
        score: Option<f32>,
        hold_ms: Option<u64>,
        status: Option<RiskGateStatus>,
        labels: RiskGateLabels
    );

    /// Set [`on_approve`](Self::on_approve).
    #[must_use]
    pub fn on_approve(mut self, f: impl Fn() + 'static) -> Self {
        self.on_approve = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_deny`](Self::on_deny).
    #[must_use]
    pub fn on_deny(mut self, f: impl Fn() + 'static) -> Self {
        self.on_deny = Some(Callback::new(move |()| f()));
        self
    }

    /// The hold this gate asks for, milliseconds; 0 is a click.
    #[must_use]
    pub fn hold(&self) -> u64 {
        self.hold_ms
            .unwrap_or(if self.level == RiskLevel::High { HOLD_MS } else { 0 })
    }
}

/// The fill's way back when a hold is let go, milliseconds.
pub const DRAIN_MS: f32 = 150.0;

/// An action waiting for a person: one click below high, a press and hold at high.
pub fn risk_gate<M>(props: impl IntoValue<RiskGateProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let local = Signal::new(RiskGateStatus::Pending);
        let status = Computed::new(move || data.with(|p| p.status).unwrap_or_else(|| local.get()));
        let level = Computed::new(move || data.with(|p| p.level));
        let at = Computed::new(move || data.with(|p| marker_at(p.level, p.score)));
        let held = Computed::new(move || data.with(RiskGateProps::hold) > 0);
        let once = OnePress::new(move || status.get());
        let holding = Signal::new(false);
        let by_key = Signal::new(false);
        let repeats = Signal::new(0_u32);
        let hold = Timer::scoped();
        let alive = Timer::scoped();
        let release = {
            let (hold, alive) = (hold.clone(), alive.clone());
            Rc::new(move || {
                hold.stop();
                alive.stop();
                if holding.get_untracked() {
                    holding.set(false);
                }
                by_key.set(false);
                repeats.set(0);
            })
        };
        // A status change from anywhere ends a hold.
        let _status = {
            let release = release.clone();
            gui::watch(move || status.get(), move |_, _| release())
        };
        let answer = move |to: RiskGateStatus| {
            if status.get_untracked() != RiskGateStatus::Pending || !once.take() {
                return;
            }
            local.set(to);
            let f = latest.now(|p| match to {
                RiskGateStatus::Approved => p.on_approve.clone(),
                _ => p.on_deny.clone(),
            });
            if let Some(f) = f {
                f.call(());
            }
        };
        let start = {
            let (release, alive) = (release.clone(), alive.clone());
            Rc::new(move |key: bool| {
                if status.get_untracked() != RiskGateStatus::Pending || holding.get_untracked() {
                    return;
                }
                holding.set(true);
                by_key.set(key);
                repeats.set(0);
                let done = release.clone();
                hold.start(
                    Duration::from_millis(data.with_untracked(RiskGateProps::hold).max(1)),
                    move || {
                        // A key never seen to repeat was tapped, not held.
                        let tapped = by_key.get_untracked() && repeats.get_untracked() == 0;
                        done();
                        if !tapped {
                            answer(RiskGateStatus::Approved);
                        }
                    },
                );
                if key {
                    let release = release.clone();
                    alive.start(Duration::from_millis(KEY_ALIVE_MS), move || release());
                }
            })
        };
        let key_press = {
            let (start, release) = (start.clone(), release.clone());
            Rc::new(move || {
                if !holding.get_untracked() {
                    start(true);
                } else if by_key.get_untracked() {
                    repeats.update(|r| *r = r.saturating_add(1));
                    let release = release.clone();
                    alive.start(Duration::from_millis(KEY_REPEAT_MS), move || release());
                }
            })
        };
        let says = move || match status.get() {
            RiskGateStatus::Pending => format!("{} needs your approval", level.get().label()),
            RiskGateStatus::Approved => data.with(|p| p.labels.approved.clone()),
            RiskGateStatus::Denied => data.with(|p| p.labels.denied.clone()),
        };
        col(12.0)
            .named("risk-gate")
            .role(Role::Group)
            .aria_label(move || Some(data.with(|p| p.action.clone())))
            .text_color(move || c.get().fg)
            .child(announcer("risk-gate-status", says))
            .child(
                row(10.0)
                    .align_items(Align::Start)
                    .child(
                        div()
                            .padding_top(1.0)
                            .text_color(move || level.get().tone(&c.get()).fg)
                            .child(dynamic_view(move || level.get(), |l| glyph(l.glyph(), 16.0))),
                    )
                    .child(
                        col(4.0)
                            .flex_grow(1.0)
                            .child(
                                text_bound(move || data.with(|p| p.action.clone()))
                                    .named("risk-gate-action")
                                    .text_size(14.0)
                                    .font_weight(600),
                            )
                            .child(show(
                                move || data.with(|p| p.reason.is_some()),
                                move || {
                                    text_bound(move || data.with(|p| p.reason.clone()).unwrap_or_default())
                                        .text_size(13.0)
                                        .text_color(move || c.get().fg_muted)
                                },
                            )),
                    ),
            )
            .child(meter(
                c,
                level,
                at,
                Computed::new(move || data.with(|p| p.factors.clone())),
            ))
            .child(show(
                move || status.get() == RiskGateStatus::Pending,
                move || {
                    let (start, key_press, release) = (start.clone(), key_press.clone(), release.clone());
                    row(8.0)
                        .justify_content(Justify::End)
                        .child(
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .child(text_bound(move || data.with(|p| p.labels.deny.clone())))
                                .into_div()
                                .named("risk-gate-deny")
                                .on_click(move |_| answer(RiskGateStatus::Denied)),
                        )
                        .child(dynamic_view(
                            move || held.get(),
                            move |&is_held| {
                                if is_held {
                                    hold_button(c, data, holding, start.clone(), key_press.clone(), release.clone())
                                        .into_element()
                                } else {
                                    button(ButtonVariant::Default, ButtonSize::Sm)
                                        .child(text_bound(move || data.with(|p| p.labels.approve.clone())))
                                        .into_div()
                                        .named("risk-gate-approve")
                                        .on_click(move |_| answer(RiskGateStatus::Approved))
                                        .into_element()
                                }
                            },
                        ))
                },
            ))
            .child(show(
                move || status.get() != RiskGateStatus::Pending,
                move || {
                    row(0.0).justify_content(Justify::End).child(
                        text_bound(move || match status.get() {
                            RiskGateStatus::Approved => data.with(|p| p.labels.approved.clone()),
                            _ => data.with(|p| p.labels.denied.clone()),
                        })
                        .named("risk-gate-result")
                        .text_size(13.0)
                        .font_weight(500)
                        .text_color(move || {
                            if status.get() == RiskGateStatus::Approved {
                                c.get().fg
                            } else {
                                c.get().fg_muted
                            }
                        })
                        .animation(motion::fade_in(motion::POPOVER)),
                    )
                },
            ))
    })
    .into_element()
}

/// The hold to approve: a fill grows linearly for the hold time and drains when let go.
fn hold_button(
    c: ChatcnHandle,
    data: Computed<RiskGateProps>,
    holding: Signal<bool>,
    start: Rc<dyn Fn(bool)>,
    key_press: Rc<dyn Fn()>,
    release: Rc<dyn Fn()>,
) -> gui::Div {
    let ms = move || data.with(RiskGateProps::hold);
    let release_key = release.clone();
    let i = Interaction::new();
    div()
        .named("risk-gate-hold")
        .role(Role::Button)
        .focusable()
        .interaction(i)
        .aria_label(move || Some(data.with(|p| p.labels.hold.clone())))
        .aria_description(move || {
            format!(
                "Press and hold for {:.1} seconds, with the pointer or with Enter or Space",
                Duration::from_millis(ms()).as_secs_f32()
            )
        })
        .position(Position::Relative)
        .display(Display::Flex)
        .align_items(Align::Center)
        .height(32.0)
        .padding_x(14.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().status.red.border)
        .overflow(Overflow::Hidden)
        .text_size(13.0)
        .font_weight(600)
        .cursor(Cursor::Pointer)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_drag(move |e| match e.phase {
            DragPhase::Start => start(false),
            DragPhase::End | DragPhase::Cancel => release(),
            DragPhase::Move => {}
        })
        .on_key_down(move |e| {
            if e.is(NamedKey::Enter) || e.is(NamedKey::Space) || e.text.as_deref() == Some(" ") {
                key_press();
                return true;
            }
            if e.is(NamedKey::Escape) && holding.get_untracked() {
                release_key();
                return true;
            }
            false
        })
        .child(
            div()
                .named("risk-gate-fill")
                .aria_hidden(true)
                .position(Position::Absolute)
                .left(Length::Px(0.0))
                .top(Length::Px(0.0))
                .bottom(Length::Px(0.0))
                .width(move || pct(if holding.get() { 100.0 } else { 0.0 }))
                .background(move || Some(c.get().status.red.bg))
                .transition(Properties::WIDTH)
                .duration_ms(move || {
                    if holding.get() {
                        f32::from(u16::try_from(ms()).unwrap_or(u16::MAX))
                    } else {
                        DRAIN_MS
                    }
                })
                .ease(move || {
                    if holding.get() {
                        Easing::Linear
                    } else {
                        motion::EASE_OUT
                    }
                }),
        )
        .child(text_bound(move || data.with(|p| p.labels.hold.clone())).position(Position::Relative))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_stays_in_the_levels_zone_and_an_unknown_score_is_its_middle() {
        assert!((marker_at(RiskLevel::Medium, None) - 0.5).abs() < 1e-6);
        assert!((marker_at(RiskLevel::Low, Some(0.9)) - 1.0 / 3.0).abs() < 1e-6);
        assert!((marker_at(RiskLevel::High, Some(0.95)) - 0.95).abs() < 1e-6);
        assert!((marker_at(RiskLevel::High, Some(f32::NAN)) - 5.0 / 6.0).abs() < 1e-6);
        assert!((marker_at(RiskLevel::Low, Some(-3.0))).abs() < 1e-6);
    }

    #[test]
    fn high_risk_holds_and_lower_risk_clicks_unless_told() {
        assert_eq!(RiskGateProps::new(RiskLevel::High, "Pay").hold(), HOLD_MS);
        assert_eq!(RiskGateProps::new(RiskLevel::Medium, "Archive").hold(), 0);
        assert_eq!(
            RiskGateProps::new(RiskLevel::Medium, "Archive")
                .hold_ms(Some(800))
                .hold(),
            800
        );
    }
}
