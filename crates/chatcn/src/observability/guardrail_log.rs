//! Review guardrail decisions and record a reason for an override.

use std::collections::HashSet;
use std::ops::Range;

use gui::component::{
    each, on_mounted,
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Element, FocusHandle, Live, NamedKey, Role, Signal, div, span, text, text_bound,
    text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, button, textarea};

use super::parts::{col, panel, row, segmented};
use crate::read;
use crate::theme::use_chatcn;

/// The treatment the guardrail applied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GuardrailAction {
    /// The output was withheld.
    #[default]
    Blocked,
    /// A replacement was supplied.
    Modified,
    /// The text was flagged for review.
    Flagged,
}

impl GuardrailAction {
    fn name(self) -> &'static str {
        match self {
            Self::Blocked => "Blocked",
            Self::Modified => "Modified",
            Self::Flagged => "Flagged",
        }
    }
}

/// Which direction the inspected text was traveling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GuardrailDirection {
    /// Text going into the agent.
    Input,
    /// Text coming out of the agent.
    #[default]
    Output,
}

/// Visible filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GuardrailFilter {
    /// All actions.
    #[default]
    All,
    /// Only withheld output.
    Blocked,
    /// Only rewritten text.
    Modified,
    /// Only flagged text.
    Flagged,
}

impl GuardrailFilter {
    fn accepts(self, action: GuardrailAction) -> bool {
        matches!(
            (self, action),
            (Self::All, _)
                | (Self::Blocked, GuardrailAction::Blocked)
                | (Self::Modified, GuardrailAction::Modified)
                | (Self::Flagged, GuardrailAction::Flagged)
        )
    }
}

/// The host's audit record for an override.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuardrailOverride {
    /// Actor's display name.
    pub actor: String,
    /// Display timestamp.
    pub at: String,
    /// Reason given by the operator.
    pub reason: String,
}

/// One result of applying a guardrail rule.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuardrailEntry {
    /// Stable event id.
    pub id: String,
    /// Display timestamp.
    pub at: String,
    /// Rule that matched.
    pub rule: String,
    /// The action applied by the rule.
    pub action: GuardrailAction,
    /// Whether the text was inbound or outbound.
    pub direction: GuardrailDirection,
    /// Excerpt with matched text.
    pub excerpt: String,
    /// UTF-8 byte ranges in the excerpt.
    pub matches: Vec<Range<usize>>,
    /// Replacement for a rewrite.
    pub replacement: Option<String>,
    /// Corresponding trace, if available.
    pub trace_id: Option<String>,
    /// The override recorded by the host.
    pub audit: Option<GuardrailOverride>,
}

/// Guardrail events and editor settings.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GuardrailLogProps {
    /// Events in display order.
    pub entries: Vec<GuardrailEntry>,
    /// Minimum length of the trimmed reason in characters.
    pub min_reason: usize,
    /// Reference timestamp in Unix milliseconds.
    pub now: Option<u64>,
    /// Show a loading placeholder.
    pub loading: bool,
    /// Panel heading.
    pub title: String,
    /// Receive the event id and reason.
    pub on_override: Option<Callback<(String, String)>>,
}

impl Default for GuardrailLogProps {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            min_reason: 12,
            now: None,
            loading: false,
            title: "Guardrail log".to_owned(),
            on_override: None,
        }
    }
}

impl GuardrailLogProps {
    setters!(entries: Vec<GuardrailEntry>, min_reason: usize, now: Option<u64>, loading: bool, title: String);

    /// Set the override action.
    #[must_use]
    pub fn on_override(mut self, action: impl Fn(String, String) + 'static) -> Self {
        self.on_override = Some(Callback::new(move |(id, reason)| action(id, reason)));
        self
    }
}

/// An audit panel builder.
#[must_use]
pub struct GuardrailLog {
    props: Value<GuardrailLogProps>,
    filter: Bind<GuardrailFilter>,
}

/// Show guardrail activity and optionally allow the operator to release output.
pub fn guardrail_log<M>(props: impl IntoValue<GuardrailLogProps, M>) -> GuardrailLog {
    GuardrailLog {
        props: props.into_value(),
        filter: Bind::default(),
    }
}

impl GuardrailLog {
    bind_setters!(filter: GuardrailFilter, filter_model, filter, default_filter, on_filter_change);
}

fn eligible(entry: &GuardrailEntry) -> bool {
    entry.action != GuardrailAction::Modified && entry.audit.is_none()
}

fn matches(entry: &GuardrailEntry) -> Vec<Range<usize>> {
    let mut ranges = entry
        .matches
        .iter()
        .filter(|range| range.start < range.end && entry.excerpt.get((*range).clone()).is_some())
        .cloned()
        .collect::<Vec<_>>();
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        if let Some(last) = merged.last_mut()
            && range.start <= last.end
        {
            last.end = last.end.max(range.end);
        } else {
            merged.push(range);
        }
    }
    merged
}

impl IntoElement for GuardrailLog {
    fn into_element(self) -> Element {
        let Self { props, filter } = self;
        component(move || {
            let c = use_chatcn();
            let latest = props.clone();
            let data = Computed::new(move || read(&props));
            let filter = use_model(filter);
            let pending = Signal::new(HashSet::<String>::new());
            let source = Computed::new(move || {
                data.with(|p| {
                    let mut seen = HashSet::new();
                    let mut entries = p
                        .entries
                        .iter()
                        .rev()
                        .filter(|entry| seen.insert(entry.id.as_str()))
                        .cloned()
                        .collect::<Vec<_>>();
                    entries.reverse();
                    entries
                })
            });
            let _prune = gui::watch(
                move || source.with(|source| source.iter().map(|entry| entry.id.clone()).collect::<HashSet<_>>()),
                move |ids, _| pending.update(|pending| pending.retain(|id| ids.contains(id))),
            );
            let shown = Computed::new(move || {
                let filter = filter.get().unwrap_or_default();
                if data.with(|p| p.loading) {
                    return Vec::new();
                }
                source.with(|source| {
                    source
                        .iter()
                        .filter(|entry| filter.accepts(entry.action))
                        .cloned()
                        .collect::<Vec<_>>()
                })
            });
            panel(c, "guardrail-log")
                .padding(14.0)
                .gap(10.0)
                .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                .child(segmented(
                    c,
                    "guardrail-log-filter",
                    "Filter guardrail actions",
                    vec![
                        ("All", GuardrailFilter::All),
                        ("Blocked", GuardrailFilter::Blocked),
                        ("Modified", GuardrailFilter::Modified),
                        ("Flagged", GuardrailFilter::Flagged),
                    ],
                    move || filter.get().unwrap_or_default(),
                    move |value| filter.set(value),
                ))
                .child(show(
                    move || data.with(|p| p.loading),
                    || shadcn::skeleton().height(94.0),
                ))
                .child(show(
                    move || !data.with(|p| p.loading) && shown.with(Vec::is_empty),
                    || text("No matching guardrail events"),
                ))
                .child(each(
                    move || shown.get(),
                    |entry: &GuardrailEntry| entry.id.clone(),
                    move |item| {
                        let id = item.key();
                        let status_id = id.clone();
                        let open = Signal::new(false);
                        let trigger = FocusHandle::new();
                        let data_item = move || item.with_item(Clone::clone);
                        let header = data_item;
                        let appearance = data_item;
                        let words = data_item;
                        let aria = data_item;
                        let replacement = data_item;
                        let response = data_item;
                        let audit = data_item;
                        let details = data_item;
                        let live = latest.clone();
                        let available = latest.clone();
                        let can_override = move || {
                            eligible(&data_item())
                                && !pending.with(|pending| pending.contains(&status_id))
                                && read(&available).on_override.is_some()
                        };
                        let open_form = can_override.clone();
                        col(6.0)
                            .named("guardrail-log-entry")
                            .padding(10.0)
                            .radius(move || c.get().radius.lg)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .child(
                                row(8.0).child(
                                    text_bound(move || {
                                        let item = header();
                                        let direction = match item.direction {
                                            GuardrailDirection::Input => "Input",
                                            GuardrailDirection::Output => "Output",
                                        };
                                        format!("{} · {} · {} · {}", item.action.name(), item.rule, direction, item.at)
                                    })
                                    .font_weight(600)
                                    .text_color(move || {
                                        match appearance().action {
                                            GuardrailAction::Blocked => c.get().status.red.fg,
                                            GuardrailAction::Modified => c.get().status.blue.fg,
                                            GuardrailAction::Flagged => c.get().status.amber.fg,
                                        }
                                    }),
                                ),
                            )
                            .child(
                                text_spans(move || {
                                    let item = words();
                                    let mut parts = Vec::new();
                                    let mut last = 0;
                                    for range in matches(&item) {
                                        if let Some(before) = item.excerpt.get(last..range.start) {
                                            parts.push(span(before));
                                        }
                                        if let Some(marked) = item.excerpt.get(range.clone()) {
                                            let marked = match item.action {
                                                GuardrailAction::Blocked => {
                                                    span(marked).text_color(c.get().status.red.fg).underline(true)
                                                }
                                                GuardrailAction::Modified => {
                                                    span(marked).text_color(c.get().status.red.fg).line_through(true)
                                                }
                                                GuardrailAction::Flagged => {
                                                    span(marked).text_color(c.get().status.amber.fg)
                                                }
                                            };
                                            parts.push(marked);
                                        }
                                        last = range.end;
                                    }
                                    if let Some(end) = item.excerpt.get(last..) {
                                        parts.push(span(end));
                                    }
                                    parts
                                })
                                .aria_description(move || {
                                    let item = aria();
                                    let highlights = matches(&item)
                                        .into_iter()
                                        .filter_map(|range| item.excerpt.get(range))
                                        .collect::<Vec<_>>();
                                    if highlights.is_empty() {
                                        String::new()
                                    } else {
                                        let prefix = if item.action == GuardrailAction::Modified {
                                            "Removed"
                                        } else {
                                            "Caught"
                                        };
                                        format!("{prefix}: {}", highlights.join(", "))
                                    }
                                }),
                            )
                            .child(
                                text_bound(move || {
                                    replacement()
                                        .replacement
                                        .map_or_else(String::new, |replacement| format!("Replaced with: {replacement}"))
                                })
                                .text_color(move || c.get().status.green.fg),
                            )
                            .child(
                                text_bound(move || {
                                    audit().audit.map_or_else(String::new, |audit| {
                                        format!("Overridden by {} · {} · {}", audit.actor, audit.at, audit.reason)
                                    })
                                })
                                .named("guardrail-log-audit"),
                            )
                            .child(
                                text_bound(move || {
                                    response().trace_id.map_or_else(String::new, |id| format!("Trace {id}"))
                                })
                                .text_color(move || c.get().fg_muted),
                            )
                            .child(show(can_override, move || {
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .child(text("Override"))
                                    .into_div()
                                    .named("guardrail-log-override")
                                    .track_focus(trigger)
                                    .aria_expanded(move || Some(open.get()))
                                    .on_click(move |_| open.set(true))
                            }))
                            .child(show(
                                move || open.get() && open_form(),
                                move || {
                                    let live = live.clone();
                                    let id = id.clone();
                                    let draft = Signal::new(String::new());
                                    let field_focus = FocusHandle::new();
                                    on_mounted(move || field_focus.focus());
                                    let short = move || {
                                        draft.with(|draft| draft.trim().chars().count() < data.with(|p| p.min_reason))
                                    };
                                    let cancel = move || {
                                        open.set(false);
                                        trigger.focus();
                                    };
                                    let submit = move || {
                                        if gui::untrack(short)
                                            || pending.with_untracked(|pending| pending.contains(&id))
                                            || !gui::untrack(|| eligible(&details()))
                                        {
                                            return;
                                        }
                                        let action = gui::untrack(|| read(&live).on_override);
                                        if let Some(action) = action {
                                            let reason = draft.get_untracked().trim().to_owned();
                                            pending.update(|pending| {
                                                pending.insert(id.clone());
                                            });
                                            open.set(false);
                                            action.call((id.clone(), reason));
                                        }
                                    };
                                    let submit_key = submit.clone();
                                    col(6.0)
                                        .named("guardrail-log-form")
                                        .child(
                                            textarea()
                                                .model(draft)
                                                .named("guardrail-log-reason")
                                                .placeholder("Reason for overriding")
                                                .map(move |field| {
                                                    let submit_key = submit_key.clone();
                                                    field
                                                        .track_focus(field_focus)
                                                        .aria_label("Override reason")
                                                        .aria_invalid(short)
                                                        .on_key_down(move |event| {
                                                            if event.is(NamedKey::Escape) {
                                                                cancel();
                                                                return true;
                                                            }
                                                            if event.is(NamedKey::Enter)
                                                                && (event.modifiers.control || event.modifiers.command)
                                                            {
                                                                submit_key();
                                                                return true;
                                                            }
                                                            false
                                                        })
                                                }),
                                        )
                                        .child(div().role(Role::Status).aria_live(Live::Polite).child(text_bound(
                                            move || {
                                                if short() {
                                                    format!(
                                                        "Enter at least {} characters.",
                                                        data.with(|p| p.min_reason)
                                                    )
                                                } else {
                                                    String::new()
                                                }
                                            },
                                        )))
                                        .child(
                                            row(6.0)
                                                .child(
                                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                                        .child(text("Cancel"))
                                                        .into_div()
                                                        .on_click(move |_| cancel()),
                                                )
                                                .child(
                                                    button(ButtonVariant::Default, ButtonSize::Sm)
                                                        .child(text("Release output"))
                                                        .into_div()
                                                        .named("guardrail-log-submit")
                                                        .disabled(short)
                                                        .on_click(move |_| submit()),
                                                ),
                                        )
                                },
                            ))
                    },
                ))
        })
        .into_element()
    }
}
