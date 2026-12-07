//! What the agent can reach right now, in one line, expandable to a list of grants each with Revoke.
//!
//! The line names the sources and counts how many can change things; each grant carries a reach mark of three ticks
//! (read, write, acts as you), and acting as the person is the only level in amber, always with its words. A revoke
//! goes to the app with a [`RevokeReply`]: done keeps the grant struck through so the person sees what they took
//! away (keyed by the grant's value, so a grant given again is live again); failed keeps the grant and announces why
//! as an alert under it. The line is a button with `aria-expanded`; each Revoke names its source.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Icon, NamedKey, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{Latest, Pending, col, glyph, names, row, windowed};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// How far a grant reaches: the same three step scale as the risk badge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Reach {
    /// It can read.
    #[default]
    Read,
    /// It can change things.
    Write,
    /// It acts as the person (pays, sends, signs).
    Act,
}

impl Reach {
    /// Its words.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Read => "Read",
            Self::Write => "Write",
            Self::Act => "Acts as you",
        }
    }

    /// How many of the three ticks it fills.
    #[must_use]
    pub const fn ticks(self) -> u8 {
        match self {
            Self::Read => 1,
            Self::Write => 2,
            Self::Act => 3,
        }
    }
}

/// One thing the agent can reach.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Grant {
    /// Its id, sent to the revoke.
    pub id: String,
    /// The source (`Mail`).
    pub name: String,
    /// What exactly (`Read and draft, not send`).
    pub scope: Option<String>,
    /// How far it reaches.
    pub level: Reach,
    /// The source's glyph.
    pub icon: Option<Icon>,
    /// When it lapses (`until 18:00`).
    pub expires: Option<String>,
}

impl Grant {
    /// A grant `id` to `name` at `level`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, level: Reach) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            level,
            ..Self::default()
        }
    }

    setters!(scope: Option<String>, icon: Option<Icon>, expires: Option<String>);
}

/// One revoke and the grant it was for, as it was then.
#[derive(Clone, Debug, PartialEq)]
struct Revoke {
    grant: Grant,
    state: Pending<()>,
}

/// The answer to one revoke: [`Self::done`] or [`Self::failed`], once, now or later. An answer to an older attempt,
/// or after the element is gone, is dropped.
#[derive(Clone, Debug)]
pub struct RevokeReply {
    revokes: Signal<Vec<Revoke>>,
    id: String,
    attempt: u64,
}

impl RevokeReply {
    fn answer(&self, to: Pending<()>) {
        if self.is_pending() {
            self.revokes.update(|all| {
                if let Some(r) = all.iter_mut().find(|r| r.grant.id == self.id) {
                    r.state = to;
                }
            });
        }
    }

    /// The grant is revoked.
    pub fn done(&self) {
        self.answer(Pending::Done(()));
    }

    /// It could not be revoked; `message` says why.
    pub fn failed(&self, message: impl Into<String>) {
        self.answer(Pending::Failed(message.into()));
    }

    /// Whether this attempt still waits for its answer.
    #[must_use]
    pub fn is_pending(&self) -> bool {
        self.revokes.is_alive()
            && self.revokes.with_untracked(|all| {
                all.iter()
                    .any(|r| r.grant.id == self.id && r.state == Pending::Busy(self.attempt))
            })
    }
}

/// The line's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AccessScopeSize {
    /// Small.
    Sm,
    /// The default.
    #[default]
    Md,
}

/// What an access scope shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AccessScopeProps {
    /// What the agent can reach.
    pub grants: Vec<Grant>,
    /// Who reaches (`The agent`).
    pub subject: String,
    /// The line's size.
    pub size: AccessScopeSize,
    /// Revoke: gets the grant's id and the reply. None hides Revoke.
    pub on_revoke: Option<Callback<(String, RevokeReply)>>,
}

impl Default for AccessScopeProps {
    fn default() -> Self {
        Self {
            grants: Vec::new(),
            subject: "The agent".to_owned(),
            size: AccessScopeSize::Md,
            on_revoke: None,
        }
    }
}

impl AccessScopeProps {
    /// A scope over `grants`.
    #[must_use]
    pub fn new(grants: Vec<Grant>) -> Self {
        Self {
            grants,
            ..Self::default()
        }
    }

    setters!(grants: Vec<Grant>, subject: String, size: AccessScopeSize);

    /// Set [`on_revoke`](Self::on_revoke).
    #[must_use]
    pub fn on_revoke(mut self, f: impl Fn(String, RevokeReply) + 'static) -> Self {
        self.on_revoke = Some(Callback::new(move |(id, reply)| f(id, reply)));
        self
    }
}

/// The grants still in force: those in the data not revoked as they stand.
#[must_use]
fn live(grants: &[Grant], revokes: &[Revoke]) -> Vec<Grant> {
    grants
        .iter()
        .filter(|g| !revokes.iter().any(|r| r.state == Pending::Done(()) && r.grant == **g))
        .cloned()
        .collect()
}

/// The line's words after the subject (`Mail, Calendar and Drive`), and how many of them can change things.
#[must_use]
pub fn reach_summary(grants: &[Grant]) -> (String, usize) {
    let all: Vec<String> = grants.iter().map(|g| g.name.clone()).collect();
    (
        names(&all, 3),
        grants.iter().filter(|g| g.level >= Reach::Write).count(),
    )
}

/// An access scope being built: the list's open state is the caller's (`open`) or its own (`default_open`).
#[must_use]
pub struct AccessScope {
    props: Value<AccessScopeProps>,
    open: Bind<bool>,
}

/// What the agent can reach.
pub fn access_scope<M>(props: impl IntoValue<AccessScopeProps, M>) -> AccessScope {
    AccessScope {
        props: props.into_value(),
        open: Bind::default(),
    }
}

impl AccessScope {
    bind_setters!(open: bool, open, open_value, default_open, on_open_change);
}

/// A row: a grant, and whether it was revoked as it stands.
#[derive(Clone, Debug, Default, PartialEq)]
struct Line {
    grant: Grant,
    revoked: bool,
}

impl IntoElement for AccessScope {
    fn into_element(self) -> Element {
        let Self { props, open } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || read(&props));
            let open = once::use_model(open);
            let revokes: Signal<Vec<Revoke>> = Signal::new(Vec::new());
            let attempts = Signal::new(0_u64);
            // A revoke is kept only while its grant stands as it was: a grant given again, or changed, is live again,
            // and a revoke that never went through goes with its grant.
            let _prune = gui::watch(
                move || data.with(|p| p.grants.clone()),
                move |grants, _| {
                    let keep = |r: &Revoke| match grants.iter().find(|g| g.id == r.grant.id) {
                        Some(g) => *g == r.grant,
                        None => r.state == Pending::Done(()),
                    };
                    if revokes.with_untracked(|all| !all.iter().all(keep)) {
                        revokes.update(|all| all.retain(keep));
                    }
                },
            );
            let active = Computed::new(move || revokes.with(|r| data.with(|p| live(&p.grants, r))));
            let lines = Computed::new(move || {
                revokes.with(|r| {
                    data.with(|p| {
                        let mut out: Vec<Line> = p
                            .grants
                            .iter()
                            .map(|g| Line {
                                grant: g.clone(),
                                revoked: r.iter().any(|x| x.state == Pending::Done(()) && x.grant == *g),
                            })
                            .collect();
                        out.extend(
                            r.iter()
                                .filter(|x| {
                                    x.state == Pending::Done(()) && !p.grants.iter().any(|g| g.id == x.grant.id)
                                })
                                .map(|x| Line {
                                    grant: x.grant.clone(),
                                    revoked: true,
                                }),
                        );
                        out
                    })
                })
            });
            let revoke = move |g: Grant| {
                if revokes.with_untracked(|all| all.iter().any(|r| r.grant.id == g.id && r.state.busy())) {
                    return;
                }
                let Some(f) = latest.now(|p| p.on_revoke.clone()) else {
                    return;
                };
                let attempt = attempts.get_untracked().saturating_add(1);
                attempts.set(attempt);
                let id = g.id.clone();
                revokes.update(|all| {
                    all.retain(|r| r.grant.id != id);
                    all.push(Revoke {
                        grant: g,
                        state: Pending::Busy(attempt),
                    });
                });
                f.call((id.clone(), RevokeReply { revokes, id, attempt }));
            };
            let shown = move || open.get().unwrap_or(false);
            let has_rows = move || lines.with(|l| !l.is_empty());
            let toggle = move || {
                if has_rows() {
                    open.set(!gui::untrack(shown));
                }
            };
            let sm = Computed::new(move || data.with(|p| p.size) == AccessScopeSize::Sm);
            let i = Interaction::new();
            col(0.0)
                .named("access-scope")
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || Some(c.get().card))
                .text_color(move || c.get().fg)
                .overflow(Overflow::Hidden)
                .child(
                    row(10.0)
                        .named("access-scope-line")
                        .interaction(i)
                        .role(move || if has_rows() { Role::Button } else { Role::Group })
                        .focusable()
                        .tab_stop(has_rows)
                        .aria_expanded(move || has_rows().then(shown))
                        .aria_label(move || Some(summary(data, active)))
                        .height(move || if sm.get() { 38.0 } else { 46.0 })
                        .padding_x(move || if sm.get() { 12.0 } else { 16.0 })
                        .text_size(move || if sm.get() { 12.0 } else { 13.0 })
                        .cursor(move || has_rows().then_some(Cursor::Pointer))
                        .background(move || (i.hovered() && has_rows()).then(|| c.get().fill_hover))
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| toggle())
                        .on_key_down(move |e| {
                            if e.is(NamedKey::Enter) || e.is(NamedKey::Space) {
                                toggle();
                                return true;
                            }
                            false
                        })
                        .child(
                            div()
                                .text_color(move || c.get().fg_muted)
                                .child(glyph(glyphs::lock_open(), 14.0)),
                        )
                        .child(line_words(c, data, active))
                        .child(show(
                            move || active.with(|a| reach_summary(a).1 > 0),
                            move || {
                                text_bound(move || format!("{} can change things", active.with(|a| reach_summary(a).1)))
                                    .named("access-scope-count")
                                    .aria_hidden(true)
                                    .nowrap(true)
                                    .text_size(11.0)
                                    .text_color(move || {
                                        if active.with(|a| a.iter().any(|g| g.level == Reach::Act)) {
                                            c.get().status.amber.fg
                                        } else {
                                            c.get().fg_muted
                                        }
                                    })
                            },
                        ))
                        .child(show(has_rows, move || {
                            div()
                                .text_color(move || c.get().fg_subtle)
                                .rotate(move || if shown() { 180.0 } else { 0.0 })
                                .transition(Properties::TRANSFORM)
                                .duration_ms(motion::POPOVER * 1000.0)
                                .child(glyph(Icon::ChevronDown, 14.0))
                        })),
                )
                .child(show(
                    move || shown() && has_rows(),
                    move || {
                        windowed(
                            48.0,
                            320.0,
                            lines,
                            |l: &Line| l.grant.id.clone(),
                            move |line| grant_row(c, data, revokes, line, revoke),
                        )
                        .named("access-scope-list")
                        .role(Role::List)
                        .border_top(1.0)
                        .border_color(move || c.get().border)
                        .animation(motion::fade_in(motion::POPOVER))
                    },
                ))
        })
        .into_element()
    }
}

/// The line read aloud.
fn summary(data: Computed<AccessScopeProps>, active: Computed<Vec<Grant>>) -> String {
    let subject = data.with(|p| p.subject.clone());
    active.with(|a| {
        if a.is_empty() {
            format!("{subject} has no access")
        } else {
            let (names, writes) = reach_summary(a);
            format!("{subject} can reach {names}; {writes} can change things")
        }
    })
}

/// `The agent can reach Mail, Calendar and Drive`, or the no-access line.
fn line_words(c: ChatcnHandle, data: Computed<AccessScopeProps>, active: Computed<Vec<Grant>>) -> gui::Div {
    row(4.0)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .overflow(Overflow::Hidden)
        .aria_hidden(true)
        .child(
            text_bound(move || {
                let subject = data.with(|p| p.subject.clone());
                if active.with(Vec::is_empty) {
                    format!("{subject} has no access. It only sees what you share here.")
                } else {
                    format!("{subject} can reach")
                }
            })
            .nowrap(true)
            .flex_shrink(0.0)
            .text_color(move || c.get().fg_muted),
        )
        .child(
            text_bound(move || active.with(|a| reach_summary(a).0))
                .named("access-scope-names")
                .nowrap(true)
                .truncate(true)
                .font_weight(600),
        )
}

/// Three ticks rising left to right, `n` of them filled; amber for acting as the person.
fn reach_mark(c: ChatcnHandle, level: impl Fn() -> Reach + Copy + 'static) -> gui::Div {
    let tick = move |k: u8, h: f32| {
        div().width(3.0).height(h).radius(1.0).background(move || {
            let t = c.get();
            Some(match level() {
                l if l.ticks() < k => t.border_strong,
                Reach::Act => t.status.amber.fg,
                _ => t.fg_muted,
            })
        })
    };
    row(1.5)
        .aria_hidden(true)
        .align_items(Align::End)
        .height(10.0)
        .child(tick(1, 4.0))
        .child(tick(2, 7.0))
        .child(tick(3, 10.0))
}

fn grant_row(
    c: ChatcnHandle,
    data: Computed<AccessScopeProps>,
    revokes: Signal<Vec<Revoke>>,
    line: Computed<Line>,
    revoke: impl Fn(Grant) + Copy + 'static,
) -> gui::Div {
    let g = move || line.with(|l| l.grant.clone());
    let level = move || line.with(|l| l.grant.level);
    let revoked = move || line.with(|l| l.revoked);
    let state = move || {
        let id = line.with(|l| l.grant.id.clone());
        revokes.with(|all| all.iter().find(|r| r.grant.id == id).map(|r| r.state.clone()))
    };
    let busy = move || state().is_some_and(|s| s.busy());
    let error = move || {
        if revoked() {
            None
        } else {
            state().and_then(|s| s.error())
        }
    };
    col(4.0)
        .named("access-scope-grant")
        .role(Role::ListItem)
        .padding_x(16.0)
        .padding_y(8.0)
        .child(
            row(12.0)
                .child(div().text_color(move || c.get().fg_muted).child(dynamic_view(
                    move || line.with(|l| l.grant.icon),
                    |i| glyph(i.unwrap_or(Icon::Globe), 15.0),
                )))
                .child(
                    col(2.0)
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .child(
                            text_bound(move || line.with(|l| l.grant.name.clone()))
                                .named("access-scope-name")
                                .font_weight(600)
                                .text_size(13.0)
                                .line_through(revoked)
                                .text_color(move || if revoked() { c.get().fg_subtle } else { c.get().fg }),
                        )
                        .child(show(
                            move || line.with(|l| l.grant.scope.is_some() || l.grant.expires.is_some()),
                            move || {
                                text_bound(move || {
                                    line.with(|l| match (&l.grant.scope, &l.grant.expires) {
                                        (Some(s), Some(e)) => format!("{s}, {e}"),
                                        (Some(s), None) => s.clone(),
                                        (None, Some(e)) => e.clone(),
                                        (None, None) => String::new(),
                                    })
                                })
                                .text_size(12.0)
                                .line_through(revoked)
                                .text_color(move || c.get().fg_muted)
                            },
                        )),
                )
                .child(
                    row(6.0)
                        .text_size(12.0)
                        .text_color(move || {
                            if level() == Reach::Act && !revoked() {
                                c.get().status.amber.fg
                            } else {
                                c.get().fg_muted
                            }
                        })
                        .child(reach_mark(c, level))
                        .child(text_bound(move || level().word().to_owned()).named("access-scope-reach")),
                )
                .child(dynamic_view(
                    move || (data.with(|p| p.on_revoke.is_some()), revoked(), busy()),
                    move |&(can, gone, busy)| {
                        if gone {
                            text("Revoked")
                                .named("access-scope-revoked")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle)
                                .into_element()
                        } else if !can {
                            div().into_element()
                        } else {
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .disabled(busy)
                                .aria_label(move || Some(format!("Revoke {}", line.with(|l| l.grant.name.clone()))))
                                .child(text(if busy { "Revoking" } else { "Revoke" }))
                                .into_div()
                                .named("access-scope-revoke")
                                .on_click(move |_| revoke(g()))
                                .into_element()
                        }
                    },
                )),
        )
        .child(show(
            move || error().is_some(),
            move || {
                text_bound(move || format!("Couldn't revoke: {}", error().unwrap_or_default()))
                    .named("access-scope-error")
                    .role(Role::Alert)
                    .padding_left(27.0)
                    .text_size(12.0)
                    .text_color(move || c.get().status.red.fg)
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_names_three_and_counts_what_can_change_things() {
        let g = vec![
            Grant::new("m", "Mail", Reach::Write),
            Grant::new("c", "Calendar", Reach::Read),
            Grant::new("d", "Drive", Reach::Read),
            Grant::new("k", "Card", Reach::Act),
        ];
        assert_eq!(reach_summary(&g), ("Mail, Calendar, Drive and 1 more".to_owned(), 2));
    }

    #[test]
    fn a_revoke_holds_only_for_the_grant_as_it_was() {
        let mail = Grant::new("m", "Mail", Reach::Write);
        let revokes = vec![Revoke {
            grant: mail.clone(),
            state: Pending::Done(()),
        }];
        assert!(live(std::slice::from_ref(&mail), &revokes).is_empty());
        let again = mail.scope(Some("Read only".to_owned()));
        assert_eq!(live(std::slice::from_ref(&again), &revokes).len(), 1);
    }
}
