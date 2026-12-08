//! Debounced typing and writing activity for a composer footer.

use super::presence_stack::{CollabMember, avatar, muted, names, rise, row};
use crate::read;
use gui::component::once::component;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Effect, Element, Signal, clock};
use std::{cell::Cell, collections::BTreeMap, rc::Rc, time::Duration};

/// A participant currently editing or working.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TypingPresenceTyper {
    /// The participant.
    pub member: CollabMember,
    /// An agent's current task.
    pub activity: Option<String>,
}

/// Wording used to assemble the footer.
#[derive(Clone, Debug)]
pub struct TypingPresenceLabels {
    /// Format the people currently typing.
    pub typing: fn(&str, usize) -> String,
    /// Format the agents currently writing.
    pub writing: fn(&str, usize) -> String,
    /// Format a single agent's activity.
    pub acting: fn(&str, &str) -> String,
    /// Format the additional participant count.
    pub others: fn(usize) -> String,
    /// Join the human and agent parts.
    pub join: fn(&str, &str) -> String,
}
impl Default for TypingPresenceLabels {
    fn default() -> Self {
        Self {
            typing: |names, count| format!("{names} {} typing", if count == 1 { "is" } else { "are" }),
            writing: |names, count| format!("{names} {} writing", if count == 1 { "is" } else { "are" }),
            acting: |name, activity| format!("{name} is {activity}"),
            others: |n| format!("{n} {}", if n == 1 { "other" } else { "others" }),
            join: |first, second| format!("{first}, {second}"),
        }
    }
}

/// Props for the typing footer.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct TypingPresenceProps {
    /// Latest server typing state.
    pub typers: Vec<TypingPresenceTyper>,
    /// Hint displayed while nobody types.
    pub fallback: String,
    /// Time a typing signal must persist before appearing.
    pub delay: Duration,
    /// Time a stopped typer remains visible.
    pub linger: Duration,
    /// Render decorative avatars.
    pub avatars: bool,
    /// Use people's full display names.
    pub full_names: bool,
    /// Locale for list joining.
    pub locale: String,
    /// Wording callbacks.
    pub labels: TypingPresenceLabels,
}
impl Default for TypingPresenceProps {
    fn default() -> Self {
        Self {
            typers: Vec::new(),
            fallback: String::new(),
            delay: Duration::from_millis(300),
            linger: Duration::from_millis(1500),
            avatars: true,
            full_names: false,
            locale: "en".into(),
            labels: TypingPresenceLabels::default(),
        }
    }
}
impl TypingPresenceProps {
    setters!(typers: Vec<TypingPresenceTyper>, fallback: String, delay: Duration, linger: Duration,
        avatars: bool, full_names: bool, locale: String, labels: TypingPresenceLabels);
}

#[derive(Clone, PartialEq)]
struct Entry {
    typer: TypingPresenceTyper,
    arrived: Duration,
    stopped: Option<Duration>,
}

fn wording(p: &TypingPresenceProps, visible: &[TypingPresenceTyper]) -> String {
    if visible.is_empty() {
        return p.fallback.clone();
    }
    let people = visible.iter().filter(|t| !t.member.agent).map(|t| {
        if p.full_names {
            t.member.name.as_str()
        } else {
            t.member.name.split_whitespace().next().unwrap_or_default()
        }
    });
    let agents: Vec<_> = visible.iter().filter(|t| t.member.agent).collect();
    let join = |all: Vec<&str>| {
        let mut head: Vec<_> = all.iter().take(3).map(|n| (*n).to_owned()).collect();
        if all.len() > 3 {
            head.push((p.labels.others)(all.len().saturating_sub(3)));
        }
        names(&head, &p.locale)
    };
    let people: Vec<_> = people.collect();
    let people = (!people.is_empty()).then(|| (p.labels.typing)(&join(people.clone()), people.len()));
    let agents = match agents.as_slice() {
        [] => None,
        [agent] if agent.activity.is_some() => Some((p.labels.acting)(
            &agent.member.name,
            agent.activity.as_deref().unwrap_or_default(),
        )),
        _ => Some((p.labels.writing)(
            &join(agents.iter().map(|t| t.member.name.as_str()).collect()),
            agents.len(),
        )),
    };
    match (people, agents) {
        (Some(a), Some(b)) => (p.labels.join)(&a, &b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => p.fallback.clone(),
    }
}

/// Render a fixed-height typing footer. A brief typing signal never becomes visible.
pub fn typing_presence<M>(props: impl IntoValue<TypingPresenceProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let visible = Signal::new(Vec::<TypingPresenceTyper>::new());
        let entries = Signal::new(BTreeMap::<String, Entry>::new());
        let tick = Signal::new(0_u64);
        let timer = Rc::new(Cell::new(None));
        let stop = timer.clone();
        gui::component::on_unmounted(move || {
            if let Some(timer) = stop.take() {
                clock::cancel(timer);
            }
        });
        let settings = props.clone();
        let _debounce = Effect::new(move || {
            let p = read(&settings);
            let _ = tick.get();
            if let Some(id) = timer.take() {
                clock::cancel(id);
            }
            let now = clock::current_time();
            let active: BTreeMap<_, _> = p
                .typers
                .into_iter()
                .filter(|t| !t.member.you)
                .map(|t| (t.member.id.clone(), t))
                .collect();
            let mut all = entries.get_untracked();
            all.retain(|id, entry| {
                if let Some(typer) = active.get(id) {
                    entry.typer = typer.clone();
                    entry.stopped = None;
                    true
                } else if now < entry.arrived.saturating_add(p.delay) {
                    false
                } else {
                    let stopped = *entry.stopped.get_or_insert(now);
                    now < stopped.saturating_add(p.linger)
                }
            });
            for (id, typer) in active {
                all.entry(id).or_insert(Entry {
                    typer,
                    arrived: now,
                    stopped: None,
                });
            }
            let mut shown = Vec::new();
            let mut next = None;
            for entry in all.values() {
                let due = entry.arrived.saturating_add(p.delay);
                if now >= due {
                    shown.push(entry.typer.clone());
                }
                let due = entry.stopped.map_or(due, |at| at.saturating_add(p.linger));
                if due > now {
                    next = Some(next.map_or(due, |old: Duration| old.min(due)));
                }
            }
            entries.set(all);
            visible.set(shown);
            if let Some(next) = next {
                timer.set(Some(clock::after(next.saturating_sub(now), move || {
                    tick.set(tick.get_untracked().wrapping_add(1));
                })));
            }
        });
        let cfg = props.clone();
        let words = Computed::new(move || visible.with(|v| wording(&read(&props), v)));
        row(6.0)
            .height(20.0)
            .min_width(0.0)
            .named("typing-presence")
            .position(Position::Relative)
            .child(show(
                move || read(&cfg).avatars,
                move || {
                    row(0.0).aria_hidden(true).child(each(
                        move || visible.with(|v| v.iter().take(3).cloned().collect()),
                        |t: &TypingPresenceTyper| t.member.id.clone(),
                        move |t| avatar(move || t.with_item(|t| t.member.clone()), 16.0),
                    ))
                },
            ))
            .child(dynamic_view(
                move || words.get(),
                move |_: &String| {
                    muted(move || words.get())
                        .named("typing-presence-line")
                        .truncate(true)
                        .animation(rise(0.18, 4.0))
                },
            ))
            .child(crate::agents::parts::announcer("typing-presence-status", move || {
                (!visible.with(Vec::is_empty)).then(|| words.get())
            }))
    })
    .into_element()
}
