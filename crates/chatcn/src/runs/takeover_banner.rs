//! Takeover banner: who controls the browser. While the agent drives, the banner inverts (ink on paper is the
//! loudest thing a monochrome surface has) and offers Pause, Stop and Take over; paused, it offers Stop, Take over
//! and Resume; while you drive, it says so and offers Hand back. `Floating` is the same as a pill for the top of a
//! live view.
//!
//! It is a `region` named Browser control; its main line is a polite live region, so a change of control is heard.
//! The surface changes colour over 200 ms and the glyph crossfades over 150 ms; nothing moves.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, ComponentElement, Computed, Div, Icon, Live, Role, Signal, div, icon, text, text_bound};

use crate::motion;
use crate::planning::Latest;
use crate::runs::glyphs;
use crate::runs::parts::{Tone, act};
use crate::theme::use_chatcn;

/// Who drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TakeoverMode {
    /// The agent controls the browser.
    #[default]
    Agent,
    /// The agent waits until you resume or take over.
    Paused,
    /// You control the browser.
    User,
}

/// A full bar or a pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TakeoverVariant {
    /// A bar across its container, with the description.
    #[default]
    Bar,
    /// A pill for the top of a live view: the main line and the actions.
    Floating,
}

/// What a takeover banner shows. Each `on_*` shows its button in the modes it belongs to.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TakeoverBannerProps {
    /// Who drives.
    pub mode: TakeoverMode,
    /// Who the agent is: "The agent" by default.
    pub agent_name: String,
    /// The site under control, set in mono after the main line.
    pub target: Option<String>,
    /// Replaces the main line.
    pub title: Option<String>,
    /// Replaces the line under it.
    pub description: Option<String>,
    /// Bar or pill.
    pub variant: TakeoverVariant,
    /// Take over (agent or paused).
    pub on_take_over: Option<Callback<()>>,
    /// Pause (agent).
    pub on_pause: Option<Callback<()>>,
    /// Resume (paused).
    pub on_resume: Option<Callback<()>>,
    /// Stop (agent or paused).
    pub on_stop: Option<Callback<()>>,
    /// Hand back (user).
    pub on_hand_back: Option<Callback<()>>,
}

impl Default for TakeoverBannerProps {
    fn default() -> Self {
        Self {
            mode: TakeoverMode::Agent,
            agent_name: "The agent".to_owned(),
            target: None,
            title: None,
            description: None,
            variant: TakeoverVariant::Bar,
            on_take_over: None,
            on_pause: None,
            on_resume: None,
            on_stop: None,
            on_hand_back: None,
        }
    }
}

macro_rules! handler {
    ($($name:ident),*) => {
        $(
            #[doc = concat!("Set [`", stringify!($name), "`](Self::", stringify!($name), ").")]
            #[must_use]
            pub fn $name(mut self, f: impl Fn() + 'static) -> Self {
                self.$name = Some(Callback::new(move |()| f()));
                self
            }
        )*
    };
}

impl TakeoverBannerProps {
    setters!(
        mode: TakeoverMode,
        agent_name: String,
        target: Option<String>,
        title: Option<String>,
        description: Option<String>,
        variant: TakeoverVariant,
    );
    handler!(on_take_over, on_pause, on_resume, on_stop, on_hand_back);

    /// A banner in `mode`.
    #[must_use]
    pub fn new(mode: TakeoverMode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    /// The main line: "The agent is controlling the browser".
    #[must_use]
    pub fn headline(&self) -> String {
        if let Some(t) = &self.title {
            return t.clone();
        }
        match (self.mode, self.variant) {
            (TakeoverMode::Agent, TakeoverVariant::Bar) => format!("{} is controlling the browser", self.agent_name),
            (TakeoverMode::Agent, TakeoverVariant::Floating) => format!("{} is controlling\u{2026}", self.agent_name),
            (TakeoverMode::Paused, _) => format!("{} is paused", self.agent_name),
            (TakeoverMode::User, _) => "You are in control".to_owned(),
        }
    }

    /// The line under it.
    #[must_use]
    pub fn detail(&self) -> String {
        if let Some(d) = &self.description {
            return d.clone();
        }
        match self.mode {
            TakeoverMode::Agent => "Take over at any time. Your input stops the agent.",
            TakeoverMode::Paused => "Nothing happens until you resume or take over.",
            TakeoverMode::User => "Screenshots are paused while you drive. Hand back when you are done.",
        }
        .to_owned()
    }
}

/// Which button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Pause,
    Stop,
    TakeOver,
    Resume,
    HandBack,
}

impl Action {
    fn shown(self, p: &TakeoverBannerProps) -> bool {
        let floating = p.variant == TakeoverVariant::Floating;
        match (self, p.mode) {
            (Self::Pause, TakeoverMode::Agent) => p.on_pause.is_some() && !floating,
            (Self::Stop, TakeoverMode::Agent | TakeoverMode::Paused) => p.on_stop.is_some(),
            (Self::TakeOver, TakeoverMode::Agent | TakeoverMode::Paused) => p.on_take_over.is_some(),
            (Self::Resume, TakeoverMode::Paused) => p.on_resume.is_some(),
            (Self::HandBack, TakeoverMode::User) => p.on_hand_back.is_some(),
            _ => false,
        }
    }

    fn handler(self, p: &TakeoverBannerProps) -> Option<Callback<()>> {
        match self {
            Self::Pause => p.on_pause.clone(),
            Self::Stop => p.on_stop.clone(),
            Self::TakeOver => p.on_take_over.clone(),
            Self::Resume => p.on_resume.clone(),
            Self::HandBack => p.on_hand_back.clone(),
        }
    }
}

/// A takeover banner showing `props` (a value, or a closure that reads who drives).
#[must_use]
pub fn takeover_banner<M>(props: impl IntoValue<TakeoverBannerProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let source = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let mode = Computed::new(move || data.with(|p| p.mode));
        let floating = Computed::new(move || data.with(|p| p.variant) == TakeoverVariant::Floating);
        let ink = move || mode.get() == TakeoverMode::Agent;
        let changed = Signal::new(false);
        let _seen = gui::watch(move || mode.get(), move |_, _| changed.set(true));
        let button = move |a: Action, name: &'static str, glyph: Icon, label: &'static str| {
            let tone = move || match (a, mode.get()) {
                (Action::TakeOver, TakeoverMode::Agent) | (Action::Resume | Action::HandBack, _) => Tone::Solid,
                (Action::TakeOver, _) => Tone::Outline,
                _ => Tone::Quiet,
            };
            show(
                move || data.with(|p| a.shown(p)),
                move || {
                    dynamic_view(tone, move |t: &Tone| {
                        act(c, name, *t, ink)
                            .aria_label(label)
                            .child(icon(glyph))
                            .child(text(label))
                            .on_click(move |_| {
                                if let Some(f) = source.now(|p| a.handler(p)) {
                                    let _ = f.call(());
                                }
                            })
                    })
                },
            )
        };
        let surface = move || {
            let t = c.get();
            if ink() { t.fg } else { t.card }
        };
        div()
            .named("takeover-banner")
            .role(Role::Region)
            .aria_label("Browser control")
            .display(Display::Flex)
            .flex_wrap(true)
            .align_items(Align::Center)
            .column_gap(12.0)
            .row_gap(4.0)
            .min_width(0.0)
            .padding_left(move || if floating.get() { 12.0 } else { 16.0 })
            .padding_right(move || if floating.get() { 6.0 } else { 14.0 })
            .padding_y(move || if floating.get() { 4.0 } else { 6.0 })
            .min_height(move || if floating.get() { 40.0 } else { 48.0 })
            .radius(move || if floating.get() { 999.0 } else { c.get().radius.lg })
            .border(1.0)
            .border_color(move || if ink() { c.get().fg } else { c.get().border })
            .background(surface)
            .text_color(move || if ink() { c.get().bg } else { c.get().fg })
            .shadow(move || {
                c.shadcn().shadow(if ink() {
                    shadcn::theme::ShadowStep::Md
                } else {
                    shadcn::theme::ShadowStep::None
                })
            })
            .transition(Properties::COLORS)
            .duration_ms(move || {
                if motion::reduced() {
                    0.0
                } else {
                    motion::DISCLOSE * 1000.0
                }
            })
            .ease(motion::EASE_OUT)
            .child(
                div()
                    .named("takeover-banner-glyph")
                    .aria_hidden(true)
                    .size(16.0)
                    .flex_shrink(0.0)
                    .position(Position::Relative)
                    .icon_size(16.0)
                    .child(dynamic_view(
                        move || mode.get(),
                        move |m: &TakeoverMode| {
                            let layer = div()
                                .position(Position::Absolute)
                                .inset(0.0)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center);
                            let layer = if gui::untrack(|| changed.get()) {
                                layer.animation(motion::swap_in(0.9))
                            } else {
                                layer
                            };
                            match m {
                                TakeoverMode::Agent => layer.child(icon(glyphs::monitor_play())),
                                TakeoverMode::Paused => layer.child(icon(glyphs::pause())),
                                TakeoverMode::User => layer.child(icon(glyphs::mouse_pointer())),
                            }
                        },
                    )),
            )
            .child(lines(c, data, ink, floating))
            .child(
                div()
                    .named("takeover-banner-actions")
                    .margin_left(Length::Auto)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .flex_shrink(0.0)
                    .child(button(Action::Pause, "takeover-pause", glyphs::pause(), "Pause"))
                    .child(button(Action::Stop, "takeover-stop", glyphs::circle_stop(), "Stop"))
                    .child(button(
                        Action::TakeOver,
                        "takeover-take-over",
                        crate::icons::hand(),
                        "Take over",
                    ))
                    .child(button(Action::Resume, "takeover-resume", glyphs::play(), "Resume"))
                    .child(button(
                        Action::HandBack,
                        "takeover-hand-back",
                        glyphs::monitor_play(),
                        "Hand back",
                    )),
            )
    })
}

/// The main line (a polite live region) with the target, and the description under it on a bar.
fn lines(
    c: crate::theme::ChatcnHandle,
    data: Computed<TakeoverBannerProps>,
    ink: impl Fn() -> bool + Clone + 'static,
    floating: Computed<bool>,
) -> Div {
    let (ink2, ink3) = (ink.clone(), ink);
    let quiet = move |ink: bool| {
        let t = c.get();
        if ink { t.bg.opacity(0.65) } else { t.fg_muted }
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .justify_content(Justify::Center)
        .gap(1.0)
        .padding_y(4.0)
        .flex_grow(1.0)
        .flex_shrink(1.0)
        .flex_basis(move || if floating.get() { 0.0 } else { 192.0 })
        .min_width(0.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Baseline)
                .min_width(0.0)
                .child(
                    text_bound(move || data.with(TakeoverBannerProps::headline))
                        .named("takeover-banner-title")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || Some(data.with(TakeoverBannerProps::headline)))
                        .text_size(14.0)
                        .font_weight(500)
                        .nowrap(true)
                        .truncate(true)
                        .flex_shrink(0.0)
                        .max_width(Length::Fraction(0.7)),
                )
                .child(show(
                    move || data.with(|p| p.target.is_some()) && !floating.get(),
                    move || {
                        let ink = ink2.clone();
                        text_bound(move || data.with(|p| p.target.clone().unwrap_or_default()))
                            .named("takeover-banner-target")
                            .margin_left(8.0)
                            .min_width(0.0)
                            .text_size(12.0)
                            .font_family(move || c.mono())
                            .nowrap(true)
                            .truncate(true)
                            .text_color(move || quiet(ink()))
                    },
                )),
        )
        .child(show(
            // Read through `data`, not the deduped `floating`: its text reads `data` (CHATCN-B06's filed gui issue).
            move || data.with(|p| p.variant != TakeoverVariant::Floating),
            move || {
                let ink = ink3.clone();
                text_bound(move || data.with(TakeoverBannerProps::detail))
                    .named("takeover-banner-description")
                    .text_size(12.0)
                    .line_clamp(2)
                    .text_color(move || quiet(ink()))
            },
        ))
}
