//! Rank climb interaction.

use super::run_check::{column, note, pointer_motion, row};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, text_bound};
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

#[derive(Clone, Debug, Default, PartialEq)]
/// A model and score in the ranking.
pub struct RankClimbRow {
    /// Stable row id.
    pub id: String,
    /// Model name.
    pub name: String,
    /// The score. Non-finite values are unknown.
    pub score: f64,
    /// Secondary information.
    pub detail: Option<String>,
}
impl RankClimbRow {
    /// Build an entry.
    pub fn new(id: impl Into<String>, name: impl Into<String>, score: f64) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            score,
            detail: None,
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct RankClimbProps {
    /// rows setting.
    pub rows: Vec<RankClimbRow>,
    /// unit setting.
    pub unit: String,
    /// decimals setting.
    pub decimals: usize,
}
impl Default for RankClimbProps {
    fn default() -> Self {
        Self {
            rows: Default::default(),
            unit: "".into(),
            decimals: 1,
        }
    }
}
impl RankClimbProps {
    setters!(rows: Vec<RankClimbRow>, unit: String, decimals: usize);
}

/// Build the rank climb.
pub fn rank_climb<M>(props: impl IntoValue<RankClimbProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let ranked = Computed::new(move || {
            p.with(|x| {
                let mut seen = HashSet::new();
                let mut rows = x
                    .rows
                    .iter()
                    .rev()
                    .filter(|r| seen.insert(r.id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>();
                rows.sort_by(|a, b| match (a.score.is_finite(), b.score.is_finite()) {
                    (true, true) => b.score.total_cmp(&a.score).then_with(|| a.id.cmp(&b.id)),
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    (false, false) => a.id.cmp(&b.id),
                });
                rows.into_iter().enumerate().map(|(i, r)| (i, r)).collect::<Vec<_>>()
            })
        });
        let changes = Signal::new(HashMap::<String, (i64, f64)>::new());
        let timer = crate::generative_ui::parts::Timer::scoped();
        let _track = gui::watch(
            move || ranked.get(),
            move |next, old| {
                let before = old
                    .iter()
                    .map(|(i, r)| (r.id.as_str(), (*i, r.score)))
                    .collect::<HashMap<_, _>>();
                changes.set(
                    next.iter()
                        .filter_map(|(i, r)| {
                            let (was, score) = before.get(r.id.as_str()).copied()?;
                            let delta = i64::try_from(was).ok()?.saturating_sub(i64::try_from(*i).ok()?);
                            (delta != 0 || score.to_bits() != r.score.to_bits()).then(|| (r.id.clone(), (delta, score)))
                        })
                        .collect(),
                );
                timer.stop();
                if changes.with_untracked(|m| !m.is_empty()) {
                    timer.start(Duration::from_millis(1050), move || changes.set(HashMap::new()));
                }
            },
        );
        let (begin, tick) = super::run_check::phase(
            move || changes.get(),
            Duration::from_millis(560),
            |_, next| !next.is_empty(),
        );
        let factor = move || {
            begin.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |at| {
                crate::motion::EASE_OUT.at((tick.get().saturating_sub(at).as_secs_f32() / 0.56).clamp(0.0, 1.0))
            })
        };
        column()
            .named("rank-climb")
            .role(Role::List)
            .aria_label("Ranking")
            .child(crate::commerce::parts::windowed(
                46.0,
                322.0,
                ranked,
                |(_, r)| r.id.clone(),
                move |item| {
                    let change = move || item.with(|(_, r)| changes.with(|m| m.get(&r.id).copied()));
                    let delta = move || change().map_or(0, |x| x.0);
                    row()
                        .named("rank-climb-row")
                        .role(Role::ListItem)
                        .height(46.0)
                        .padding_x(8.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .translate_y(move || {
                            gui::style::Calc::px(if delta() == 0 {
                                0.0
                            } else {
                                i16::try_from(delta()).map_or_else(
                                    |_| {
                                        if delta() > 0 {
                                            f32::from(i16::MAX)
                                        } else {
                                            f32::from(i16::MIN)
                                        }
                                    },
                                    f32::from,
                                ) * 46.0
                                    * (1.0 - factor())
                            })
                        })
                        .child(note(move || item.with(|(i, _)| i.saturating_add(1).to_string())).width(24.0))
                        .child(
                            column()
                                .gap(2.0)
                                .flex_grow(1.0)
                                .child(text_bound(move || item.with(|(_, r)| r.name.clone())).font_weight(600))
                                .child(show(
                                    move || item.with(|(_, r)| r.detail.is_some()),
                                    move || note(move || item.with(|(_, r)| r.detail.clone().unwrap_or_default())),
                                )),
                        )
                        .child(show(
                            move || delta() != 0,
                            move || {
                                note(move || {
                                    format!(
                                        "{} places {}",
                                        delta().unsigned_abs(),
                                        if delta() > 0 { "up" } else { "down" }
                                    )
                                })
                                .text_color(move || {
                                    if delta() > 0 {
                                        c.get().status.green.fg
                                    } else {
                                        c.get().status.red.fg
                                    }
                                })
                                .animation(move || pointer_motion().then(|| crate::motion::fade_in(0.16)))
                            },
                        ))
                        .child(
                            note(move || {
                                let now = item.with(|(_, r)| r.score);
                                if !now.is_finite() {
                                    return "Unknown".into();
                                }
                                let value = change().map_or(now, |(_, was)| {
                                    if was.is_finite() {
                                        let t = f64::from(factor());
                                        was * (1.0 - t) + now * t
                                    } else {
                                        now
                                    }
                                });
                                p.with(|x| format!("{value:.precision$}{}", x.unit, precision = x.decimals.min(16)))
                            })
                            .font_family(c.mono()),
                        )
                },
            ))
            .into_element()
    })
    .into_element()
}
