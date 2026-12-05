//! Confirm before the agent pays, sends, deletes or signs in, with the exact details, the site checked against
//! the task, and a press and hold for what cannot be undone.

use std::rc::Rc;
use std::time::{Duration, SystemTime};

use gui::clock::{self, TimerId};
use gui::component::{each, once::component, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, DragPhase, Easing, Element, Icon, NamedKey, Role, Scope, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{announcer, col, glyph, host_of, row, split_url};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// What the agent is about to do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GateKind {
    /// Pay.
    #[default]
    Pay,
    /// Send a message.
    Send,
    /// Delete something.
    Delete,
    /// Sign in.
    Login,
    /// Submit a form.
    Submit,
    /// Share something.
    Share,
}

impl GateKind {
    /// Its glyph.
    #[must_use]
    pub fn glyph(self) -> Icon {
        match self {
            Self::Pay => Icon::CreditCard,
            Self::Send => Icon::Send,
            Self::Delete => Icon::Trash2,
            Self::Login => glyphs::key_round(),
            Self::Submit => Icon::Check,
            Self::Share => Icon::Share,
        }
    }

    /// The confirm verb (`pay`, `send`).
    #[must_use]
    pub const fn verb(self) -> &'static str {
        match self {
            Self::Pay => "pay",
            Self::Send => "send",
            Self::Delete => "delete",
            Self::Login => "sign in",
            Self::Submit => "submit",
            Self::Share => "share",
        }
    }

    /// Whether it asks for a hold unless told otherwise: what cannot be undone.
    #[must_use]
    pub const fn holds(self) -> bool {
        matches!(self, Self::Pay | Self::Delete)
    }
}

/// How the action is confirmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmMode {
    /// A press held for the hold time.
    Hold,
    /// One click.
    Click,
}

/// Where the gate stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GateStatus {
    /// Waiting for you.
    #[default]
    Pending,
    /// Confirmed; the agent is doing it.
    Confirming,
    /// Done.
    Approved,
    /// You said no.
    Denied,
    /// The time ran out.
    Expired,
    /// It failed.
    Error,
}

/// The gate's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SensitiveActionGateProps {
    /// What kind of action.
    pub kind: GateKind,
    /// The action (`Pay $136.42`).
    pub title: String,
    /// Who it goes to (`to Northtrail`).
    pub target: Option<String>,
    /// Why the agent wants to.
    pub reason: Option<String>,
    /// The page it happens on.
    pub url: Option<String>,
    /// The site from the task; the page is checked against it.
    pub expected_host: Option<String>,
    /// Exactly what happens: label and value rows.
    pub details: Vec<(String, String)>,
    /// What is sent (a message's text).
    pub preview: Option<String>,
    /// What follows (`Charged right away`).
    pub consequence: Option<String>,
    /// Hold or click; none takes the kind's.
    pub confirm_mode: Option<ConfirmMode>,
    /// How long to hold, milliseconds.
    pub hold_ms: u64,
    /// Where it stands.
    pub status: GateStatus,
    /// When the request lapses.
    pub expires_at: Option<SystemTime>,
    /// What went wrong.
    pub error_text: Option<String>,
    /// Do it.
    pub on_confirm: Option<Callback<()>>,
    /// Don't.
    pub on_deny: Option<Callback<()>>,
    /// Try again after an error.
    pub on_retry: Option<Callback<()>>,
}

impl Default for SensitiveActionGateProps {
    fn default() -> Self {
        Self {
            kind: GateKind::Pay,
            title: String::new(),
            target: None,
            reason: None,
            url: None,
            expected_host: None,
            details: Vec::new(),
            preview: None,
            consequence: None,
            confirm_mode: None,
            hold_ms: HOLD_MS,
            status: GateStatus::Pending,
            expires_at: None,
            error_text: None,
            on_confirm: None,
            on_deny: None,
            on_retry: None,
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

impl SensitiveActionGateProps {
    setters!(
        kind: GateKind,
        title: String,
        target: Option<String>,
        reason: Option<String>,
        url: Option<String>,
        expected_host: Option<String>,
        details: Vec<(String, String)>,
        preview: Option<String>,
        consequence: Option<String>,
        confirm_mode: Option<ConfirmMode>,
        hold_ms: u64,
        status: GateStatus,
        expires_at: Option<SystemTime>,
        error_text: Option<String>
    );

    unit_handlers!(on_confirm, on_deny, on_retry);
}

/// The default hold, milliseconds.
pub const HOLD_MS: u64 = 1200;
/// The fill's way back on release, milliseconds.
pub const RELEASE_MS: f32 = 200.0;
/// Below this many seconds the countdown turns amber.
pub const WARN_SECONDS: u64 = 30;
/// A keyboard hold lets go when its first auto-repeat has not come this long after the press. gui reports no key
/// release, so a held key is known only by the platform's auto-repeat: a single tap lets go here.
pub const KEY_ALIVE_MS: u64 = 650;
/// Once the key repeats, the hold lets go when the next repeat has not come this long after the last one.
pub const KEY_REPEAT_MS: u64 = 200;

/// How a page's address stands against the task's site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteCheck {
    /// No site to check against.
    Unchecked,
    /// The page is on the task's site (or a subdomain of it).
    Match,
    /// Another site: a lookalike, or the wrong one.
    Mismatch,
}

/// Check `url` against `expected`: the page's host must be `expected` or end in `.expected`, compared whole and
/// without case.
#[must_use]
pub fn check_site(url: Option<&str>, expected: Option<&str>) -> SiteCheck {
    let (Some(url), Some(expected)) = (url, expected) else {
        return SiteCheck::Unchecked;
    };
    let host = host_of(url);
    let want = host_of(expected);
    if want.is_empty() {
        return SiteCheck::Unchecked;
    }
    if host == want || host.strip_suffix(want.as_str()).is_some_and(|rest| rest.ends_with('.')) {
        SiteCheck::Match
    } else {
        SiteCheck::Mismatch
    }
}

/// The confirm mode a gate uses: a mismatched site always holds.
#[must_use]
pub fn gate_mode(kind: GateKind, mode: Option<ConfirmMode>, site: SiteCheck) -> ConfirmMode {
    if site == SiteCheck::Mismatch {
        return ConfirmMode::Hold;
    }
    mode.unwrap_or(if kind.holds() {
        ConfirmMode::Hold
    } else {
        ConfirmMode::Click
    })
}

/// The countdown ticks once a second while the gate is open, and once more at the deadline itself so the gate
/// closes on time. An answer is judged against the clock, not against this timer.
fn run(tick: Timer, now: Signal<SystemTime>, open: Computed<bool>, deadline: Option<SystemTime>) {
    if gui::untrack(|| open.get()) {
        let to_deadline = deadline.map(|at| {
            at.duration_since(clock::wall_time())
                .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        });
        let ms = to_deadline.map_or(1000, |left| left.clamp(1, 1000));
        tick.after(ms, move || {
            now.set(clock::wall_time());
            run(tick, now, open, deadline);
        });
    } else {
        tick.cancel();
    }
}

/// Whether `deadline` has passed on the clock now.
fn lapsed(deadline: Option<SystemTime>) -> bool {
    deadline.is_some_and(|at| clock::wall_time() >= at)
}

fn seconds_left(at: SystemTime, now: SystemTime) -> u64 {
    at.duration_since(now).map(|d| d.as_secs()).unwrap_or(0)
}

/// A builder for the gate.
#[must_use]
pub struct SensitiveActionGate {
    props: Value<SensitiveActionGateProps>,
}

/// The confirmation card.
pub fn sensitive_action_gate<M>(props: impl IntoValue<SensitiveActionGateProps, M>) -> SensitiveActionGate {
    SensitiveActionGate {
        props: props.into_value(),
    }
}

fn call(live: &Value<SensitiveActionGateProps>, pick: fn(&SensitiveActionGateProps) -> Option<Callback<()>>) {
    let f = gui::untrack(|| pick(&read(live)));
    if let Some(f) = f {
        f.call(());
    }
}

/// The one timer of a behaviour, owned by the instance's scope.
#[derive(Clone, Copy)]
struct Timer {
    scope: Scope,
    id: Signal<Option<TimerId>>,
}

impl Timer {
    fn cancel(self) {
        if let Some(t) = self.id.get_untracked() {
            clock::cancel(t);
        }
        self.id.set(None);
    }

    fn after(self, ms: u64, f: impl Fn() + 'static) {
        self.cancel();
        if self.scope.is_alive() {
            let t = self.scope.run(|| clock::after(Duration::from_millis(ms), f));
            self.id.set(Some(t));
        }
    }
}

impl IntoElement for SensitiveActionGate {
    fn into_element(self) -> Element {
        let props = self.props;
        component(move || {
            let c = use_chatcn();
            let live = props.clone();
            let data = Computed::new(move || read(&props));
            let scope = Scope::new();
            let now = Signal::new(clock::wall_time());
            let tick = Timer {
                scope,
                id: Signal::new(None),
            };
            let hold = Timer {
                scope,
                id: Signal::new(None),
            };
            let alive = Timer {
                scope,
                id: Signal::new(None),
            };
            let holding = Signal::new(false);
            // A keyboard hold, and the key-downs that came after its first (the platform's auto-repeat).
            let by_key = Signal::new(false);
            let repeats = Signal::new(0_u32);
            let answered = Signal::new(false);
            let retried = Signal::new(false);
            let status = Computed::new(move || data.with(|p| p.status));
            let expired = Computed::new(move || {
                // Only an open request lapses: an answered one keeps its answer past the deadline.
                match status.get() {
                    GateStatus::Expired => true,
                    GateStatus::Pending => data.with(|p| p.expires_at).is_some_and(|at| now.get() >= at),
                    _ => false,
                }
            });
            let open = Computed::new(move || status.get() == GateStatus::Pending && !expired.get());
            let site = Computed::new(move || data.with(|p| check_site(p.url.as_deref(), p.expected_host.as_deref())));
            let mode = Computed::new(move || data.with(|p| gate_mode(p.kind, p.confirm_mode, site.get())));
            let _tick = gui::watch(
                move || (open.get(), data.with(|p| p.expires_at)),
                move |&(_, deadline), _| {
                    now.set(clock::wall_time());
                    run(tick, now, open, deadline);
                },
            );
            if let Some(deadline) = data.with_untracked(|p| p.expires_at) {
                run(tick, now, open, Some(deadline));
            }
            let release = move || {
                if holding.get_untracked() {
                    holding.set(false);
                    hold.cancel();
                }
                alive.cancel();
                by_key.set(false);
                repeats.set(0);
            };
            // A status change lifts the one-answer and one-retry guards and ends any hold.
            let _status = gui::watch(
                move || status.get(),
                move |_, _| {
                    answered.set(false);
                    retried.set(false);
                    release();
                },
            );
            // Open on the clock now: the deadline is read at the moment of the answer, not at the last tick.
            let answerable = move || {
                if lapsed(data.with_untracked(|p| p.expires_at)) {
                    now.set(clock::wall_time());
                    return false;
                }
                gui::untrack(|| open.get()) && !answered.get_untracked()
            };
            let live_confirm = live.clone();
            let confirm = move || {
                if !answerable() {
                    release();
                    return;
                }
                answered.set(true);
                release();
                call(&live_confirm, |p| p.on_confirm.clone());
            };
            let confirm_hold = confirm.clone();
            let start_hold = move |key: bool| {
                if !answerable() || holding.get_untracked() {
                    return;
                }
                holding.set(true);
                by_key.set(key);
                repeats.set(0);
                let ms = data.with_untracked(|p| p.hold_ms).max(1);
                let confirm = confirm_hold.clone();
                hold.after(ms, move || {
                    // A key that was never seen to repeat was tapped, not held.
                    if by_key.get_untracked() && repeats.get_untracked() == 0 {
                        release();
                    } else {
                        confirm();
                    }
                });
                if key {
                    alive.after(KEY_ALIVE_MS, release);
                }
            };
            let start_pointer = start_hold.clone();
            // Enter or Space on the confirm: the first key-down starts a hold, each auto-repeat keeps it alive, and
            // the hold lets go once the repeats stop. A key-down during a pointer hold changes nothing.
            let key_press = move || {
                if !holding.get_untracked() {
                    start_hold(true);
                } else if by_key.get_untracked() {
                    repeats.update(|r| *r = r.saturating_add(1));
                    alive.after(KEY_REPEAT_MS, release);
                }
            };
            let live_deny = live.clone();
            let deny = move || {
                if !answerable() {
                    return;
                }
                answered.set(true);
                release();
                call(&live_deny, |p| p.on_deny.clone());
            };
            let live_retry = live;
            let retry = move || {
                if status.get_untracked() != GateStatus::Error || retried.get_untracked() {
                    return;
                }
                retried.set(true);
                call(&live_retry, |p| p.on_retry.clone());
            };

            let card = col(0.0)
                .named("sensitive-action-gate")
                .role(Role::Group)
                .aria_label(move || data.with(|p| p.title.clone()))
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || {
                    Some(if site.get() == SiteCheck::Mismatch && open.get() {
                        c.get().status.red.border
                    } else {
                        c.get().border
                    })
                })
                .background(move || Some(c.get().card))
                .text_color(move || c.get().fg)
                .text_size(13.0)
                .overflow(Overflow::Hidden)
                .child(announcer("sensitive-action-gate-status", move || {
                    match (status.get(), expired.get()) {
                        (GateStatus::Pending, false) => "Needs your approval".to_owned(),
                        (GateStatus::Pending | GateStatus::Expired, _) => "Timed out".to_owned(),
                        (GateStatus::Confirming, _) => "Working".to_owned(),
                        (GateStatus::Approved, _) => "Approved".to_owned(),
                        (GateStatus::Denied, _) => "Denied".to_owned(),
                        (GateStatus::Error, _) => "Failed".to_owned(),
                    }
                }));
            card.child(show(
                move || status.get() == GateStatus::Pending && !expired.get(),
                move || {
                    let (start_pointer, key_press) = (start_pointer.clone(), key_press.clone());
                    let (confirm, deny) = (confirm.clone(), deny.clone());
                    let hold = Hold {
                        holding,
                        start_pointer: Rc::new(move || start_pointer(false)),
                        key_press: Rc::new(key_press),
                        release: Rc::new(release),
                    };
                    col(0.0)
                        .child(body(c, data, now, site))
                        .child(footer(c, data, mode, hold, confirm, deny))
                },
            ))
            .child(show(
                move || status.get() != GateStatus::Pending || expired.get(),
                move || {
                    let retry = retry.clone();
                    row(8.0)
                        .named("sensitive-action-gate-answered")
                        .padding_x(14.0)
                        .height(44.0)
                        .animation(motion::fade_in(motion::DISCLOSE))
                        .child(gui::component::dynamic_view(
                            move || {
                                if expired.get() {
                                    GateStatus::Expired
                                } else {
                                    status.get()
                                }
                            },
                            move |s| {
                                let (g, tone): (Icon, fn(&crate::theme::ChatcnTokens) -> gui::Color) = match s {
                                    GateStatus::Approved => (Icon::CircleCheck, |t| t.status.green.fg),
                                    GateStatus::Denied => (crate::icons::ban(), |t| t.fg_muted),
                                    GateStatus::Expired => (Icon::Clock, |t| t.status.amber.fg),
                                    GateStatus::Error => (Icon::CircleX, |t| t.status.red.fg),
                                    _ => (Icon::LoaderCircle, |t| t.fg_muted),
                                };
                                div().text_color(move || tone(&c.get())).child(glyph(g, 14.0))
                            },
                        ))
                        .child(
                            text_bound(move || {
                                let word = match (status.get(), expired.get()) {
                                    (GateStatus::Confirming, _) => "Working",
                                    (GateStatus::Approved, _) => "Approved",
                                    (GateStatus::Denied, _) => "Denied",
                                    (GateStatus::Error, _) => "Failed",
                                    _ => "Timed out",
                                };
                                let what = data.with(|p| match &p.target {
                                    Some(t) => format!("{} {t}", p.title),
                                    None => p.title.clone(),
                                });
                                match (status.get(), data.with(|p| p.error_text.clone())) {
                                    (GateStatus::Error, Some(e)) => format!("{word}: {what}. {e}"),
                                    _ => format!("{word}: {what}"),
                                }
                            })
                            .named("sensitive-action-gate-line")
                            .flex_grow(1.0),
                        )
                        .child(show(
                            move || status.get() == GateStatus::Error,
                            move || {
                                let retry = retry.clone();
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .child(text("Retry"))
                                    .into_div()
                                    .named("sensitive-action-gate-retry")
                                    .on_click(move |_| retry())
                            },
                        ))
                },
            ))
        })
        .into_element()
    }
}

fn body(
    c: ChatcnHandle,
    data: Computed<SensitiveActionGateProps>,
    now: Signal<SystemTime>,
    site: Computed<SiteCheck>,
) -> gui::Div {
    let left = move || data.with(|p| p.expires_at).map(|at| seconds_left(at, now.get()));
    col(8.0)
        .padding(14.0)
        .child(
            row(8.0)
                .text_size(12.0)
                .text_color(move || c.get().fg_muted)
                .child(gui::component::dynamic_view(
                    move || data.with(|p| p.kind),
                    |k| glyph(k.glyph(), 14.0),
                ))
                .child(text("Needs your approval").flex_grow(1.0))
                .child(show(
                    move || left().is_some(),
                    move || {
                        text_bound(move || {
                            let s = left().unwrap_or(0);
                            format!("{}:{:02} left", s / 60, s % 60)
                        })
                        .named("sensitive-action-gate-countdown")
                        .tabular_nums(true)
                        .text_color(move || {
                            if left().is_some_and(|s| s < WARN_SECONDS) {
                                c.get().status.amber.fg
                            } else {
                                c.get().fg_subtle
                            }
                        })
                    },
                )),
        )
        .child(
            row(8.0)
                .flex_wrap(true)
                .child(
                    text_bound(move || data.with(|p| p.title.clone()))
                        .text_size(18.0)
                        .font_weight(700),
                )
                .child(
                    text_bound(move || data.with(|p| p.target.clone()).unwrap_or_default())
                        .text_size(15.0)
                        .text_color(move || c.get().fg_muted),
                ),
        )
        .child(show(
            move || data.with(|p| p.reason.is_some()),
            move || {
                text_bound(move || data.with(|p| p.reason.clone()).unwrap_or_default())
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(
            move || data.with(|p| p.url.is_some()),
            move || site_row(c, data, site),
        ))
        .child(show(
            move || data.with(|p| p.preview.is_some()),
            move || {
                text_bound(move || data.with(|p| p.preview.clone()).unwrap_or_default())
                    .named("sensitive-action-gate-preview")
                    .padding(10.0)
                    .radius(move || c.get().radius.md)
                    .border(1.0)
                    .border_color(move || Some(c.get().border))
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(each(
            move || data.with(|p| p.details.clone()),
            |(k, _): &(String, String)| k.clone(),
            move |item| {
                row(8.0)
                    .named("sensitive-action-gate-detail")
                    .justify_content(Justify::Between)
                    .child(text_bound(move || item.with_item(|(k, _)| k.clone())).text_color(move || c.get().fg_muted))
                    .child(text_bound(move || item.with_item(|(_, v)| v.clone())).text_align(TextAlign::Right))
            },
        ))
        .child(show(
            move || data.with(|p| p.consequence.is_some()),
            move || {
                row(8.0)
                    .text_size(12.0)
                    .child(
                        div()
                            .text_color(move || c.get().status.amber.fg)
                            .child(glyph(Icon::TriangleAlert, 13.0)),
                    )
                    .child(
                        text_bound(move || data.with(|p| p.consequence.clone()).unwrap_or_default())
                            .text_color(move || c.get().fg_muted),
                    )
            },
        ))
}

fn site_row(c: ChatcnHandle, data: Computed<SensitiveActionGateProps>, site: Computed<SiteCheck>) -> gui::Div {
    let url = move || data.with(|p| p.url.clone()).unwrap_or_default();
    let bad = move || site.get() == SiteCheck::Mismatch;
    row(8.0)
        .named("sensitive-action-gate-site")
        .padding_x(10.0)
        .height(34.0)
        .radius(move || c.get().radius.md)
        .background(move || Some(if bad() { c.get().status.red.bg } else { c.get().inset }))
        .child(
            div()
                .text_color(move || c.get().fg_subtle)
                // The lock only for a secure address; a plain one shows a globe.
                .child(gui::component::dynamic_view(
                    move || url().to_ascii_lowercase().starts_with("https://"),
                    |secure| {
                        if *secure {
                            glyph(crate::composer::glyphs::lock(), 13.0)
                        } else {
                            glyph(Icon::Globe, 13.0)
                        }
                    },
                )),
        )
        .child(
            row(0.0)
                .flex_grow(1.0)
                .overflow(Overflow::Hidden)
                .child(text_bound(move || split_url(&url()).0).nowrap(true))
                .child(
                    text_bound(move || split_url(&url()).1)
                        .nowrap(true)
                        .truncate(true)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(show(
            move || site.get() != SiteCheck::Unchecked,
            move || {
                row(6.0)
                    .text_size(12.0)
                    .text_color(move || if bad() { c.get().status.red.fg } else { c.get().fg_muted })
                    .child(gui::component::dynamic_view(bad, |b| {
                        glyph(if *b { glyphs::shield_x() } else { glyphs::shield_check() }, 13.0)
                    }))
                    .child(
                        text_bound(move || {
                            if bad() {
                                data.with(|p| {
                                    format!(
                                        "Not {}, the site from your task",
                                        p.expected_host.clone().unwrap_or_default()
                                    )
                                })
                            } else {
                                "Site from your task".to_owned()
                            }
                        })
                        .named("sensitive-action-gate-check"),
                    )
            },
        ))
}

/// The confirm's hold: whether it is held, and its three moves.
struct Hold {
    holding: Signal<bool>,
    start_pointer: Rc<dyn Fn()>,
    key_press: Rc<dyn Fn()>,
    release: Rc<dyn Fn()>,
}

fn footer(
    c: ChatcnHandle,
    data: Computed<SensitiveActionGateProps>,
    mode: Computed<ConfirmMode>,
    hold: Hold,
    confirm: impl Fn() + Clone + 'static,
    deny: impl Fn() + Clone + 'static,
) -> gui::Div {
    let verb = move || data.with(|p| p.kind.verb());
    let hold_secs = move || f32::from(u16::try_from(data.with(|p| p.hold_ms)).unwrap_or(u16::MAX));
    let Hold {
        holding,
        start_pointer,
        key_press,
        release,
    } = hold;
    let release_key = release.clone();
    row(8.0)
        .justify_content(Justify::End)
        .padding(12.0)
        .border_top(1.0)
        .border_color(move || Some(c.get().border))
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .child(text_bound(move || format!("Don't {}", verb())))
                .into_div()
                .named("sensitive-action-gate-deny")
                .on_click(move |_| deny()),
        )
        .child(
            div()
                .named("sensitive-action-gate-confirm")
                .role(Role::Button)
                .focusable()
                .aria_label(move || {
                    let v = verb();
                    match mode.get() {
                        ConfirmMode::Hold => {
                            let ms = data.with(|p| p.hold_ms);
                            format!(
                                "Hold to {v}: press and hold for {:.1} seconds",
                                Duration::from_millis(ms).as_secs_f32()
                            )
                        }
                        ConfirmMode::Click => {
                            let mut w = v.to_owned();
                            if let Some(first) = w.get_mut(..1) {
                                first.make_ascii_uppercase();
                            }
                            w
                        }
                    }
                })
                .position(Position::Relative)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .height(34.0)
                .padding_x(14.0)
                .radius(move || c.get().radius.lg)
                .border(1.0)
                .border_color(move || Some(c.get().border_strong))
                .overflow(Overflow::Hidden)
                .font_weight(600)
                .cursor(Some(Cursor::Pointer))
                .on_click(move |_| {
                    if mode.get_untracked() == ConfirmMode::Click {
                        confirm();
                    }
                })
                .on_drag(move |e| {
                    if mode.get_untracked() != ConfirmMode::Hold {
                        return;
                    }
                    match e.phase {
                        DragPhase::Start => start_pointer(),
                        DragPhase::End | DragPhase::Cancel => release(),
                        DragPhase::Move => {}
                    }
                })
                .on_key_down(move |e| {
                    let press = e.is(NamedKey::Enter) || e.text.as_deref() == Some(" ");
                    if mode.get_untracked() == ConfirmMode::Hold {
                        // gui reports no key release (issue 571): the key's auto-repeat keeps the hold alive.
                        if press {
                            key_press();
                            return true;
                        }
                        if e.is(NamedKey::Escape) && holding.get_untracked() {
                            release_key();
                            return true;
                        }
                    }
                    false
                })
                .child(
                    div()
                        .named("sensitive-action-gate-fill")
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .left(Length::Px(0.0))
                        .top(Length::Px(0.0))
                        .bottom(Length::Px(0.0))
                        .width(move || pct(if holding.get() { 100.0 } else { 0.0 }))
                        .background(move || Some(c.get().fg))
                        .transition(Properties::WIDTH)
                        .duration_ms(move || if holding.get() { hold_secs() } else { RELEASE_MS })
                        .ease(move || {
                            if holding.get() {
                                Easing::Linear
                            } else {
                                motion::EASE_OUT
                            }
                        }),
                )
                .child(gui::component::dynamic_view(
                    move || data.with(|p| p.kind),
                    |k| glyph(k.glyph(), 14.0),
                ))
                .child(text_bound(move || match mode.get() {
                    ConfirmMode::Hold => format!("Hold to {}", verb()),
                    ConfirmMode::Click => {
                        let mut w = verb().to_owned();
                        if let Some(first) = w.get_mut(..1) {
                            first.make_ascii_uppercase();
                        }
                        w
                    }
                })),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_site_compares_whole_hosts_and_subdomains() {
        assert_eq!(
            check_site(Some("https://shop.example/pay"), Some("shop.example")),
            SiteCheck::Match
        );
        assert_eq!(
            check_site(Some("https://pay.shop.example/"), Some("shop.example")),
            SiteCheck::Match
        );
        assert_eq!(
            check_site(Some("https://myshop.example/"), Some("shop.example")),
            SiteCheck::Mismatch
        );
        assert_eq!(
            check_site(Some("https://shop.example.evil.test/"), Some("shop.example")),
            SiteCheck::Mismatch
        );
        assert_eq!(
            check_site(Some("https://SHOP.example/"), Some("shop.EXAMPLE")),
            SiteCheck::Match
        );
        assert_eq!(check_site(None, Some("shop.example")), SiteCheck::Unchecked);
    }

    #[test]
    fn check_site_reads_the_real_host_past_userinfo_ports_dots_and_backslashes() {
        let shop = Some("shop.example");
        for url in [
            "https://shop.example:1@evil.test/pay",
            "https://shop.example@evil.test/",
            "https://a@shop.example@evil.test",
            "https://evil.test\\@shop.example/",
            "https://evil.test?@shop.example",
            "https://evil.test#@shop.example",
            "https://[::1]:443@evil.test/",
            "https://[2001:db8::1]/shop.example",
        ] {
            assert_eq!(check_site(Some(url), shop), SiteCheck::Mismatch, "{url}");
        }
        for url in [
            "https://shop.example:443/pay",
            "https://shop.example./pay",
            "https://user@shop.example/",
            "https://shop.example\\@evil.test/",
            "https://pay.shop.example.:8443/",
        ] {
            assert_eq!(check_site(Some(url), shop), SiteCheck::Match, "{url}");
        }
    }

    #[test]
    fn a_lookalike_forces_a_hold() {
        assert_eq!(gate_mode(GateKind::Send, None, SiteCheck::Mismatch), ConfirmMode::Hold);
        assert_eq!(gate_mode(GateKind::Send, None, SiteCheck::Match), ConfirmMode::Click);
        assert_eq!(gate_mode(GateKind::Pay, None, SiteCheck::Unchecked), ConfirmMode::Hold);
        assert_eq!(
            gate_mode(GateKind::Pay, Some(ConfirmMode::Click), SiteCheck::Match),
            ConfirmMode::Click
        );
    }
}
