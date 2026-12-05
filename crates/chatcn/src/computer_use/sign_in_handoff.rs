//! The pause where the human signs in and hands the browser back to the agent, with a relay line showing who
//! holds it: the agent, you, then the agent again.

use std::time::{Duration, SystemTime};

use gui::clock::{self, TimerId};
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{AriaCurrent, Callback, Computed, Element, Icon, Role, Scope, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{address, announcer, clock_text, col, glyph, row, site_letter};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// Where the handoff stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HandoffState {
    /// The agent needs you to sign in.
    #[default]
    Needed,
    /// You are signing in.
    User,
    /// The agent checks you are signed in.
    Checking,
    /// Signed in; the agent goes on.
    Done,
    /// Still not signed in.
    Failed,
    /// You skipped it.
    Skipped,
}

/// The handoff's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SignInHandoffProps {
    /// Where it stands.
    pub state: HandoffState,
    /// The site to sign in to.
    pub site: String,
    /// The sign-in page.
    pub url: Option<String>,
    /// Why the agent needs it.
    pub reason: Option<String>,
    /// Since when the agent has waited.
    pub waiting_since: Option<SystemTime>,
    /// The account signed in, shown once done.
    pub account: Option<String>,
    /// What the agent does next.
    pub next_step: Option<String>,
    /// Take the browser to sign in.
    pub on_take_over: Option<Callback<()>>,
    /// Hand it back, signed in.
    pub on_hand_back: Option<Callback<()>>,
    /// Go on without signing in.
    pub on_skip: Option<Callback<()>>,
}

impl Default for SignInHandoffProps {
    fn default() -> Self {
        Self {
            state: HandoffState::Needed,
            site: String::new(),
            url: None,
            reason: None,
            waiting_since: None,
            account: None,
            next_step: None,
            on_take_over: None,
            on_hand_back: None,
            on_skip: None,
        }
    }
}

macro_rules! unit_handlers {
    ($($name:ident),+) => {
        $(
            #[doc = concat!("Set [`", stringify!($name), "`](Self::", stringify!($name), ").")]
            #[must_use]
            pub fn $name(mut self, f: impl Fn() + 'static) -> Self {
                self.$name = Some(Callback::new(move |()| f()));
                self
            }
        )+
    };
}

impl SignInHandoffProps {
    setters!(
        state: HandoffState,
        site: String,
        url: Option<String>,
        reason: Option<String>,
        waiting_since: Option<SystemTime>,
        account: Option<String>,
        next_step: Option<String>
    );

    unit_handlers!(on_take_over, on_hand_back, on_skip);
}

/// The relay segment's fill, milliseconds.
pub const RELAY_MS: f32 = 280.0;

/// One holder on the relay line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leg {
    /// Held and passed on.
    Done,
    /// Holding now.
    Current,
    /// Not reached.
    Upcoming,
    /// Passed over.
    Skipped,
    /// Could not take it back.
    Failed,
}

/// The three legs (agent, you, agent) and the two segments' fill for `state`.
#[must_use]
pub fn relay(state: HandoffState) -> ([Leg; 3], [f32; 2]) {
    use Leg::{Current, Done, Failed, Skipped, Upcoming};
    match state {
        HandoffState::Needed => ([Current, Upcoming, Upcoming], [0.5, 0.0]),
        HandoffState::User => ([Done, Current, Upcoming], [1.0, 0.0]),
        HandoffState::Checking => ([Done, Done, Current], [1.0, 0.5]),
        HandoffState::Done => ([Done, Done, Done], [1.0, 1.0]),
        HandoffState::Failed => ([Done, Current, Failed], [1.0, 0.0]),
        HandoffState::Skipped => ([Done, Skipped, Current], [0.0, 1.0]),
    }
}

/// A builder for the handoff.
#[must_use]
pub struct SignInHandoff {
    props: Value<SignInHandoffProps>,
}

/// The sign-in pause.
pub fn sign_in_handoff<M>(props: impl IntoValue<SignInHandoffProps, M>) -> SignInHandoff {
    SignInHandoff {
        props: props.into_value(),
    }
}

fn tick(scope: Scope, timer: Signal<Option<TimerId>>, now: Signal<SystemTime>, on: Computed<bool>) {
    if let Some(t) = timer.get_untracked() {
        clock::cancel(t);
    }
    timer.set(None);
    if gui::untrack(|| on.get()) && scope.is_alive() {
        let t = scope.run(|| {
            clock::after(Duration::from_secs(1), move || {
                now.set(clock::wall_time());
                tick(scope, timer, now, on);
            })
        });
        timer.set(Some(t));
    }
}

impl IntoElement for SignInHandoff {
    fn into_element(self) -> Element {
        let props = self.props;
        component(move || {
            let c = use_chatcn();
            let live = props.clone();
            let data = Computed::new(move || read(&props));
            let state = Computed::new(move || data.with(|p| p.state));
            let answered = Signal::new(false);
            let _reset = gui::watch(move || state.get(), move |_, _| answered.set(false));
            let scope = Scope::new();
            let now = Signal::new(clock::wall_time());
            let timer = Signal::new(None::<TimerId>);
            let waiting = Computed::new(move || {
                data.with(|p| p.waiting_since.is_some())
                    && matches!(state.get(), HandoffState::Needed | HandoffState::User | HandoffState::Failed)
            });
            let _tick = gui::watch(
                move || waiting.get(),
                move |_, _| {
                    now.set(clock::wall_time());
                    tick(scope, timer, now, waiting);
                },
            );
            tick(scope, timer, now, waiting);
            let answer = move |pick: fn(&SignInHandoffProps) -> Option<Callback<()>>| {
                if answered.get_untracked() {
                    return;
                }
                let f = gui::untrack(|| pick(&read(&live)));
                if let Some(f) = f {
                    answered.set(true);
                    f.call(());
                }
            };
            let site = move || data.with(|p| p.site.clone());
            col(0.0)
                .named("sign-in-handoff")
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || Some(c.get().border))
                .background(move || Some(c.get().card))
                .text_color(move || c.get().fg)
                .text_size(13.0)
                .overflow(Overflow::Hidden)
                .child(announcer("sign-in-handoff-status", move || match state.get() {
                    HandoffState::Needed => format!("Sign in to {} to continue", site()),
                    HandoffState::User => "You are driving".to_owned(),
                    HandoffState::Checking => "Checking you are signed in".to_owned(),
                    HandoffState::Done => "Signed in".to_owned(),
                    HandoffState::Failed => "Still not signed in".to_owned(),
                    HandoffState::Skipped => "Sign-in skipped".to_owned(),
                }))
                .child(relay_line(c, state))
                .child(
                    row(12.0)
                        .align_items(Align::Start)
                        .padding_x(16.0)
                        .padding_bottom(14.0)
                        .child(div().padding_top(2.0).child(dynamic_view(
                            move || state.get(),
                            move |s| {
                                let (g, tone): (Icon, fn(&crate::theme::ChatcnTokens) -> gui::Color) = match s {
                                    HandoffState::Needed => (glyphs::key_round(), |t| t.fg_muted),
                                    HandoffState::User => (Icon::EyeOff, |t| t.fg_muted),
                                    HandoffState::Checking => (Icon::LoaderCircle, |t| t.fg_muted),
                                    HandoffState::Done => (Icon::CircleCheck, |t| t.status.green.fg),
                                    HandoffState::Failed => (Icon::CircleX, |t| t.status.red.fg),
                                    HandoffState::Skipped => (Icon::CircleX, |t| t.fg_subtle),
                                };
                                div().text_color(move || tone(&c.get())).child(glyph(g, 15.0))
                            },
                        )))
                        .child(
                            col(6.0)
                                .flex_grow(1.0)
                                .child(
                                    text_bound(move || {
                                        data.with(|p| match p.state {
                                            HandoffState::Needed => format!("Sign in to {} to continue", p.site),
                                            HandoffState::User => format!("You are signing in to {}", p.site),
                                            HandoffState::Checking => "Checking you are signed in…".to_owned(),
                                            HandoffState::Done => match &p.account {
                                                Some(a) => format!("Signed in as {a}"),
                                                None => format!("Signed in to {}", p.site),
                                            },
                                            HandoffState::Failed => format!("Still on the {} sign-in page", p.site),
                                            HandoffState::Skipped => format!("Skipped signing in to {}", p.site),
                                        })
                                    })
                                    .named("sign-in-handoff-title")
                                    .font_weight(600),
                                )
                                .child(
                                    text_bound(move || {
                                        data.with(|p| match p.state {
                                            HandoffState::Needed => p.reason.clone().unwrap_or_else(|| {
                                                "The agent stopped at the sign-in page. It never sees or types your password."
                                                    .to_owned()
                                            }),
                                            HandoffState::User => {
                                                "The agent cannot see this tab. Its screenshots stay paused until you hand back."
                                                    .to_owned()
                                            }
                                            HandoffState::Checking => "The agent is looking for your account on the page.".to_owned(),
                                            HandoffState::Done => match &p.next_step {
                                                Some(n) => format!("The agent picked up where it stopped: {n}"),
                                                None => "The agent picked up where it stopped.".to_owned(),
                                            },
                                            HandoffState::Failed => {
                                                "Finish signing in, including any code sent to you, then hand back again.".to_owned()
                                            }
                                            HandoffState::Skipped => {
                                                "The agent goes on without it and will list what it could not do.".to_owned()
                                            }
                                        })
                                    })
                                    .named("sign-in-handoff-detail")
                                    .text_color(move || c.get().fg_muted),
                                )
                                .child(show(
                                    move || data.with(|p| p.url.is_some()) && waiting_state(state.get()),
                                    move || {
                                        col(6.0)
                                            .named("sign-in-handoff-page")
                                            .margin_top(Length::Px(6.0))
                                            .padding(10.0)
                                            .radius(move || c.get().radius.lg)
                                            .background(move || Some(c.get().inset))
                                            .child(
                                                row(8.0)
                                                    .child(site_letter(c, site))
                                                    .child(
                                                        div()
                                                            .flex_grow(1.0)
                                                            .min_width(0.0)
                                                            .child(address(c, move || data.with(|p| p.url.clone()).unwrap_or_default())),
                                                    )
                                                    .child(show(
                                                        move || data.with(|p| p.waiting_since.is_some()),
                                                        move || {
                                                            text_bound(move || {
                                                                let since = data.with(|p| p.waiting_since).unwrap_or(SystemTime::UNIX_EPOCH);
                                                                let ms = now.get().duration_since(since).map(|d| d.as_millis()).unwrap_or(0);
                                                                format!("Waiting {}", clock_text(u64::try_from(ms).unwrap_or(u64::MAX)))
                                                            })
                                                            .named("sign-in-handoff-waiting")
                                                            .text_size(12.0)
                                                            .tabular_nums(true)
                                                            .nowrap(true)
                                                            .text_color(move || c.get().fg_subtle)
                                                        },
                                                    )),
                                            )
                                            .child(show(
                                                move || data.with(|p| p.next_step.is_some()),
                                                move || {
                                                    row(6.0)
                                                        .child(text("Then").text_color(move || c.get().fg_subtle))
                                                        .child(text_bound(move || data.with(|p| p.next_step.clone()).unwrap_or_default()))
                                                },
                                            ))
                                    },
                                )),
                        ),
                )
                .child(show(
                    move || waiting_state(state.get()),
                    move || {
                        let answer_skip = answer.clone();
                        let answer_main = answer.clone();
                        row(8.0)
                            .justify_content(Justify::Between)
                            .padding(12.0)
                            .border_top(1.0)
                            .border_color(move || Some(c.get().border))
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::Sm)
                                    .child(text("Skip this step"))
                                    .into_div()
                                    .named("sign-in-handoff-skip")
                                    .on_click(move |_| answer_skip(|p| p.on_skip.clone())),
                            )
                            .child(
                                button(ButtonVariant::Default, ButtonSize::Sm)
                                    .child(dynamic_view(
                                        move || state.get() == HandoffState::User,
                                        |user| glyph(if *user { glyphs::monitor_play() } else { crate::icons::hand() }, 14.0),
                                    ))
                                    .child(text_bound(move || match state.get() {
                                        HandoffState::User => "I'm signed in, hand back".to_owned(),
                                        HandoffState::Failed => "Take over again".to_owned(),
                                        _ => "Take over to sign in".to_owned(),
                                    }))
                                    .into_div()
                                    .named("sign-in-handoff-primary")
                                    .on_click(move |_| {
                                        if gui::untrack(|| state.get()) == HandoffState::User {
                                            answer_main(|p| p.on_hand_back.clone());
                                        } else {
                                            answer_main(|p| p.on_take_over.clone());
                                        }
                                    }),
                            )
                    },
                ))
        })
        .into_element()
    }
}

const fn waiting_state(s: HandoffState) -> bool {
    matches!(s, HandoffState::Needed | HandoffState::User | HandoffState::Failed)
}

fn relay_line(c: ChatcnHandle, state: Computed<HandoffState>) -> gui::Div {
    let legs = Computed::new(move || relay(state.get()));
    let leg = move |i: usize, who: &'static str| {
        let at = move || legs.with(|(l, _)| l.get(i).copied()).unwrap_or(Leg::Upcoming);
        row(6.0)
            .named("sign-in-handoff-leg")
            .role(Role::ListItem)
            .aria_current(move || (at() == Leg::Current).then_some(AriaCurrent::Step))
            .aria_label(move || {
                let word = match at() {
                    Leg::Done => "done",
                    Leg::Current => "holds the browser",
                    Leg::Upcoming => "next",
                    Leg::Skipped => "skipped",
                    Leg::Failed => "could not go on",
                };
                format!("{who}, {word}")
            })
            .flex_shrink(0.0)
            .text_size(12.0)
            .font_weight(move || if at() == Leg::Current { 600 } else { 400 })
            .text_color(move || {
                if at() == Leg::Current {
                    c.get().fg
                } else {
                    c.get().fg_subtle
                }
            })
            .child(dynamic_view(at, move |l| {
                let l = *l;
                div()
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .size(16.0)
                    .radius(8.0)
                    .border(if matches!(l, Leg::Upcoming | Leg::Skipped) {
                        1.5
                    } else {
                        0.0
                    })
                    .border_color(move || Some(c.get().fg_faint))
                    .icon_size(11.0)
                    .background(move || match l {
                        Leg::Current => Some(c.get().fg),
                        Leg::Done => Some(c.get().fill),
                        _ => None,
                    })
                    .text_color(move || {
                        if l == Leg::Failed {
                            c.get().status.red.fg
                        } else {
                            c.get().fg_muted
                        }
                    })
                    .when(l == Leg::Done, |d| d.child(gui::icon(Icon::Check)))
                    .when(l == Leg::Failed, |d| d.icon_size(16.0).child(gui::icon(Icon::CircleX)))
                    .when(l == Leg::Current, |d| {
                        d.child(div().size(6.0).radius(3.0).background(move || Some(c.get().bg)))
                    })
            }))
            .child(text(who))
    };
    let segment = move |i: usize| {
        div()
            .aria_hidden(true)
            .flex_grow(1.0)
            .height(1.0)
            .background(move || Some(c.get().border))
            .child(
                div()
                    .named("sign-in-handoff-segment")
                    .height(pct(100.0))
                    .width(move || pct(legs.with(|(_, s)| s.get(i).copied()).unwrap_or(0.0) * 100.0))
                    .background(move || Some(c.get().fg))
                    .transition(Properties::WIDTH)
                    .duration_ms(move || if motion::reduced() { 0.0 } else { RELAY_MS }),
            )
    };
    row(10.0)
        .named("sign-in-handoff-relay")
        .role(Role::List)
        .aria_label("Who holds the browser")
        .padding_x(16.0)
        .padding_y(14.0)
        .child(leg(0, "Agent"))
        .child(segment(0))
        .child(leg(1, "You"))
        .child(segment(1))
        .child(leg(2, "Agent"))
}
