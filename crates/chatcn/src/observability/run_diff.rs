//! Align two runs and show the changes in their output and totals.

use std::collections::{HashMap, HashSet};

use gui::component::{
    each,
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Element, Signal, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{RunStep, RunStepStatus, col, format_span_ms, format_usd, panel, row};
use super::run_scrubber::duration_of;
use crate::code::{WordSegment, diff_words};
use crate::theme::use_chatcn;

/// One side of the comparison.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunDiffRun {
    /// Stable recording id.
    pub id: String,
    /// Caption above this side.
    pub label: String,
    /// Extra text beside the caption.
    pub meta: Option<String>,
    /// The recorded sequence.
    pub steps: Vec<RunStep>,
    /// Outcome of the whole run.
    pub status: Option<RunStepStatus>,
}

/// The recordings and display settings.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RunDiffProps {
    /// The baseline recording.
    pub a: RunDiffRun,
    /// The comparison recording.
    pub b: RunDiffRun,
    /// Rows initially expanded, keyed by either step id.
    pub default_open: Option<Vec<String>>,
    /// Name of the comparison.
    pub title: String,
    /// Locale for readouts.
    pub locale: String,
}

impl Default for RunDiffProps {
    fn default() -> Self {
        Self {
            a: RunDiffRun::default(),
            b: RunDiffRun::default(),
            default_open: None,
            title: "Run comparison".to_owned(),
            locale: "en".to_owned(),
        }
    }
}

impl RunDiffProps {
    setters!(a: RunDiffRun, b: RunDiffRun, default_open: Option<Vec<String>>, title: String, locale: String);
}

/// A comparison builder.
#[must_use]
pub struct RunDiff {
    props: Value<RunDiffProps>,
    changes: Bind<bool>,
}

/// Compare two recorded runs.
pub fn run_diff<M>(props: impl IntoValue<RunDiffProps, M>) -> RunDiff {
    RunDiff {
        props: props.into_value(),
        changes: Bind::default(),
    }
}

impl RunDiff {
    bind_setters!(changes: bool, only_changes_model, only_changes, default_only_changes, on_only_changes_change);
}

fn same(a: &RunStep, b: &RunStep) -> bool {
    a.kind == b.kind && a.title == b.title
}

fn lengths(left: &[RunStep], right: &[RunStep], reverse: bool) -> Vec<usize> {
    let mut counts = vec![0_usize; right.len().saturating_add(1)];
    for i in 0..left.len() {
        let at = if reverse {
            left.len().saturating_sub(i.saturating_add(1))
        } else {
            i
        };
        let Some(left) = left.get(at) else { break };
        let mut diagonal = 0_usize;
        let mut last = 0_usize;
        let right = (0..right.len()).filter_map(|j| {
            let at = if reverse {
                right.len().saturating_sub(j.saturating_add(1))
            } else {
                j
            };
            right.get(at)
        });
        for (value, right) in counts.iter_mut().skip(1).zip(right) {
            let above = *value;
            *value = if same(left, right) {
                diagonal.saturating_add(1)
            } else {
                above.max(last)
            };
            diagonal = above;
            last = *value;
        }
    }
    counts
}

// Linear-space LCS leaves room for long recordings with repeated calls.
fn alignment(a: &[RunStep], b: &[RunStep], offset_a: usize, offset_b: usize, out: &mut Vec<(usize, usize)>) {
    if a.is_empty() || b.is_empty() {
        return;
    }
    if let [only] = a {
        if let Some(index) = b.iter().position(|step| same(only, step)) {
            out.push((offset_a, offset_b.saturating_add(index)));
        }
        return;
    }
    let middle = a.len() / 2;
    let (before, after) = a.split_at(middle);
    let split = {
        let prefix = lengths(before, b, false);
        let suffix = lengths(after, b, true);
        prefix
            .into_iter()
            .zip(suffix.into_iter().rev())
            .enumerate()
            .max_by_key(|(_, (left, right))| left.saturating_add(*right))
            .map_or(0, |(at, _)| at)
    };
    let (left, right) = b.split_at(split);
    alignment(before, left, offset_a, offset_b, out);
    alignment(
        after,
        right,
        offset_a.saturating_add(middle),
        offset_b.saturating_add(split),
        out,
    );
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct PairId {
    a: Option<String>,
    b: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Pair {
    id: PairId,
    a: Option<RunStep>,
    b: Option<RunStep>,
}

impl Pair {
    fn new(a: Option<&RunStep>, b: Option<&RunStep>) -> Self {
        Self {
            id: PairId {
                a: a.map(|s| s.id.clone()),
                b: b.map(|s| s.id.clone()),
            },
            a: a.cloned(),
            b: b.cloned(),
        }
    }

    fn change(&self) -> &'static str {
        match (&self.a, &self.b) {
            (None, _) => "Added",
            (_, None) => "Removed",
            (Some(a), Some(b))
                if a.input == b.input
                    && a.output == b.output
                    && a.detail == b.detail
                    && a.status == b.status
                    && a.duration_ms == b.duration_ms
                    && a.tokens == b.tokens
                    && a.cost_usd == b.cost_usd =>
            {
                "Unchanged"
            }
            _ => "Changed",
        }
    }
}

fn pairs(a: &[RunStep], b: &[RunStep]) -> Vec<Pair> {
    let unique = |steps: &[RunStep]| {
        let mut seen = HashSet::new();
        let mut list = steps
            .iter()
            .rev()
            .filter(|step| seen.insert(step.id.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        list.reverse();
        list
    };
    let (a, b) = (unique(a), unique(b));
    let mut matched = Vec::new();
    alignment(&a, &b, 0, 0, &mut matched);
    let mut rows = Vec::new();
    let (mut ai, mut bi) = (0, 0);
    for (next_a, next_b) in matched.into_iter().chain(std::iter::once((a.len(), b.len()))) {
        rows.extend((ai..next_a).map(|index| Pair::new(a.get(index), None)));
        rows.extend((bi..next_b).map(|index| Pair::new(None, b.get(index))));
        if let (Some(a), Some(b)) = (a.get(next_a), b.get(next_b)) {
            rows.push(Pair::new(Some(a), Some(b)));
        }
        ai = next_a.saturating_add(1);
        bi = next_b.saturating_add(1);
    }
    rows
}

fn token_total(steps: &[RunStep]) -> u64 {
    steps
        .iter()
        .fold(0_u64, |sum, step| sum.saturating_add(step.tokens.unwrap_or_default()))
}

fn signed(value: f64, format: impl Fn(f64) -> String) -> String {
    let sign = if value > 0.0 {
        "+"
    } else if value < 0.0 {
        "−"
    } else {
        ""
    };
    format!("{sign}{}", format(value.abs()))
}

fn output(step: Option<&RunStep>) -> &str {
    step.and_then(|step| step.output.as_deref().or(step.detail.as_deref()))
        .unwrap_or("")
}

impl IntoElement for RunDiff {
    fn into_element(self) -> Element {
        let Self { props, changes } = self;
        component(move || {
            let c = use_chatcn();
            let defaults = gui::untrack(|| crate::read(&props).default_open);
            let data = Computed::new(move || crate::read(&props));
            let changes = use_model(changes);
            let expanded = Signal::new(HashMap::<PairId, bool>::new());
            let pairs = Computed::new(move || data.with(|p| pairs(&p.a.steps, &p.b.steps)));
            let _prune = gui::watch(
                move || pairs.with(|pairs| pairs.iter().map(|pair| pair.id.clone()).collect::<HashSet<_>>()),
                move |ids, _| expanded.update(|states| states.retain(|id, _| ids.contains(id))),
            );
            let order = Computed::new(move || {
                pairs.with(|pairs| {
                    let only = changes.get() == Some(true);
                    let mut rows: Vec<(PairId, usize, usize)> = Vec::new();
                    for (index, pair) in pairs.iter().enumerate() {
                        if only && pair.change() == "Unchanged" {
                            if let Some((_, _, count)) = rows.last_mut()
                                && *count > 0
                            {
                                *count = count.saturating_add(1);
                                continue;
                            }
                            rows.push((pair.id.clone(), index, 1));
                        } else {
                            rows.push((pair.id.clone(), index, 0));
                        }
                    }
                    rows
                })
            });
            let default_open = Computed::new(move || {
                pairs.with(|pairs| {
                    pairs
                        .iter()
                        .filter(|pair| pair.change() == "Changed")
                        .filter(|pair| {
                            defaults
                                .as_ref()
                                .is_none_or(|ids| pair.id.a.iter().chain(pair.id.b.iter()).any(|id| ids.contains(id)))
                        })
                        .take(if defaults.is_none() { 1 } else { usize::MAX })
                        .map(|pair| pair.id.clone())
                        .collect::<HashSet<_>>()
                })
            });
            let metrics = move || {
                data.with(|p| {
                    let cost = |run: &RunDiffRun| run.steps.iter().filter_map(|step| step.cost_usd).sum::<f64>();
                    [
                        (
                            "Time",
                            duration_of(&p.b.steps) - duration_of(&p.a.steps),
                            signed(duration_of(&p.b.steps) - duration_of(&p.a.steps), format_span_ms),
                        ),
                        (
                            "Tokens",
                            super::parts::fd64(token_total(&p.b.steps)) - super::parts::fd64(token_total(&p.a.steps)),
                            format!(
                                "{:+}",
                                i128::from(token_total(&p.b.steps)).saturating_sub(i128::from(token_total(&p.a.steps)))
                            ),
                        ),
                        (
                            "Cost",
                            cost(&p.b) - cost(&p.a),
                            signed(cost(&p.b) - cost(&p.a), format_usd),
                        ),
                    ]
                })
            };
            panel(c, "run-diff")
                .padding(14.0)
                .gap(8.0)
                .child(
                    row(8.0)
                        .child(
                            text_bound(move || data.with(|p| p.title.clone()))
                                .font_weight(600)
                                .flex_grow(1.0),
                        )
                        .child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .child(text("Only changes"))
                                .into_div()
                                .named("run-diff-only")
                                .aria_pressed(move || {
                                    changes
                                        .get()
                                        .map(|on| if on { gui::Toggled::True } else { gui::Toggled::False })
                                })
                                .on_click(move |_| changes.set(changes.get_untracked() != Some(true))),
                        ),
                )
                .child(
                    row(10.0)
                        .child(
                            text_bound(move || {
                                data.with(|p| format!("{} {}", p.a.label, p.a.meta.as_deref().unwrap_or("")))
                            })
                            .flex_grow(1.0),
                        )
                        .child(
                            text_bound(move || {
                                data.with(|p| format!("{} {}", p.b.label, p.b.meta.as_deref().unwrap_or("")))
                            })
                            .flex_grow(1.0),
                        ),
                )
                .child(row(12.0).children((0..3).map(|index| {
                    text_bound(move || {
                        metrics()
                            .get(index)
                            .map_or_else(String::new, |(kind, _, number)| format!("{kind} {number}"))
                    })
                    .text_color(move || {
                        metrics().get(index).map_or(c.get().fg, |(_, value, _)| {
                            if *value < 0.0 {
                                c.get().status.green.fg
                            } else if *value > 0.0 {
                                c.get().status.red.fg
                            } else {
                                c.get().fg
                            }
                        })
                    })
                })))
                .child(show(move || pairs.with(Vec::is_empty), || text("No runs to compare")))
                .child(each(
                    move || order.get(),
                    |(id, _, _)| id.clone(),
                    move |item| {
                        let id = item.key();
                        let click = id.clone();
                        let key = move || item.with_item(|(_, index, count)| (*index, *count));
                        let entry = move || pairs.with(|pairs| pairs.get(key().0).cloned());
                        let expanded_now = move || {
                            expanded
                                .with(|opened| opened.get(&id).copied())
                                .unwrap_or_else(|| default_open.with(|opened| opened.contains(&id)))
                        };
                        let folded_key = key;
                        let folded_count = key;
                        let changed = entry;
                        let change_label = entry;
                        let diff_entry = entry;
                        let expanded_show = expanded_now.clone();
                        let expanded_aria = expanded_now.clone();
                        let changed_entry = changed;
                        let key_for_label = key;
                        let normal_entry = entry;
                        col(4.0)
                            .named("run-diff-row")
                            .child(show(
                                move || folded_key().1 > 0,
                                move || {
                                    text_bound(move || format!("{} unchanged steps", folded_count().1))
                                        .text_color(move || c.get().fg_muted)
                                },
                            ))
                            .child(show(
                                move || {
                                    key_for_label().1 == 0
                                        && !changed_entry().is_some_and(|pair| pair.change() == "Changed")
                                },
                                move || {
                                    let entry = normal_entry;
                                    text_bound(move || describe(entry().as_ref()))
                                },
                            ))
                            .child(show(
                                move || key().1 == 0 && changed().is_some_and(|pair| pair.change() == "Changed"),
                                move || {
                                    let click = click.clone();
                                    let label = change_label;
                                    let aria = expanded_aria.clone();
                                    let expanded_now = expanded_now.clone();
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .child(text_bound(move || describe(label().as_ref())))
                                        .into_div()
                                        .named("run-diff-expand")
                                        .aria_expanded(move || Some(aria()))
                                        .on_click(move |_| {
                                            let next = !gui::untrack(&expanded_now);
                                            expanded.update(|states| {
                                                states.insert(click.clone(), next);
                                            });
                                        })
                                },
                            ))
                            .child(show(expanded_show, move || {
                                let parts = Computed::new(move || {
                                    diff_entry()
                                        .map(|pair| diff_words(output(pair.a.as_ref()), output(pair.b.as_ref())))
                                        .unwrap_or_default()
                                });
                                row(10.0)
                                    .named("run-diff-output")
                                    .child(word_side(c, move || parts.with(|parts| parts.0.clone()), false))
                                    .child(word_side(c, move || parts.with(|parts| parts.1.clone()), true))
                            }))
                    },
                ))
        })
        .into_element()
    }
}

fn describe(pair: Option<&Pair>) -> String {
    pair.map_or_else(String::new, |pair| {
        let title = pair
            .b
            .as_ref()
            .or(pair.a.as_ref())
            .map_or("", |step| step.title.as_str());
        format!("{} · {title}", pair.change())
    })
}

fn word_side(
    c: crate::theme::ChatcnHandle,
    segments: impl Fn() -> Vec<WordSegment> + 'static,
    added: bool,
) -> gui::Div {
    row(0.0).width(pct(50.0)).flex_wrap(true).child(each(
        move || segments().into_iter().enumerate().collect::<Vec<_>>(),
        |(index, _)| *index,
        move |row| {
            let readable = row;
            let tone = row;
            text_bound(move || row.with_item(|(_, segment)| segment.text.clone()))
                .text_color(move || {
                    tone.with_item(|(_, segment)| {
                        if segment.changed {
                            if added {
                                c.get().status.green.fg
                            } else {
                                c.get().status.red.fg
                            }
                        } else {
                            c.get().fg
                        }
                    })
                })
                .aria_label(move || {
                    readable.with_item(|(_, segment)| {
                        segment
                            .changed
                            .then(|| format!("{} {}", if added { "Inserted" } else { "Deleted" }, segment.text))
                    })
                })
        },
    ))
}
