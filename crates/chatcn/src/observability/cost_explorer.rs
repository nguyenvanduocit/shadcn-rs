//! Cost explorer: spend by model, user or feature over days, with its change against the period before and a
//! breakdown table. The total sits large. Columns rest as tints: point at a day for its card, or at a table row to
//! light that group in every day, and pointing at a segment lights its row back; a click on a row keeps it lit. The
//! biggest groups keep their own colour in a fixed order and the rest fold into a gray Other, so colours never
//! cycle. `Area` draws stacked bands for longer ranges; `daily_budget` adds a dashed target per day.
//!
//! The breakdown switch is a radio group. The plot is focusable: the arrows, Home and End move between days and
//! show each day's card. Each row has a toggle button that lights its group; a hidden list gives spend per day.

use std::collections::HashMap;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Color, Computed, Element, Role, Signal, Toggled, div, text_bound};

use crate::generative_ui::chart_color;
use crate::observability::parts::{Tone, col, format_day, narrow, pill, quiet, row, segmented};
use crate::observability::stack::{Figures, StackModel, money, stack_plot};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One day of spend for one model, user and feature.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CostRecord {
    /// The day, ISO (`2026-10-15`).
    pub day: String,
    /// The model.
    pub model: String,
    /// The user.
    pub user: String,
    /// The feature.
    pub feature: String,
    /// What it cost.
    pub cost: f64,
    /// How many requests.
    pub requests: u64,
}

impl CostRecord {
    /// `cost` over `requests` on `day` for `model`, `user` and `feature`.
    #[must_use]
    pub fn new(
        day: impl Into<String>,
        model: impl Into<String>,
        user: impl Into<String>,
        feature: impl Into<String>,
        cost: f64,
        requests: u64,
    ) -> Self {
        Self {
            day: day.into(),
            model: model.into(),
            user: user.into(),
            feature: feature.into(),
            cost,
            requests,
        }
    }

    fn group(&self, d: CostDimension) -> &str {
        match d {
            CostDimension::Model => &self.model,
            CostDimension::User => &self.user,
            CostDimension::Feature => &self.feature,
        }
    }
}

/// What spend is broken down by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CostDimension {
    /// By model.
    #[default]
    Model,
    /// By user.
    User,
    /// By feature.
    Feature,
}

impl CostDimension {
    /// The dimension in words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Model => "Model",
            Self::User => "User",
            Self::Feature => "Feature",
        }
    }
}

/// Columns or bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CostVariant {
    /// Stacked columns per day.
    #[default]
    Bars,
    /// Stacked bands, for longer ranges.
    Area,
}

/// What a cost explorer shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CostExplorerProps {
    /// This period's records.
    pub records: Vec<CostRecord>,
    /// The period before, the same length: adds the change.
    pub previous_records: Option<Vec<CostRecord>>,
    /// Columns or bands.
    pub variant: CostVariant,
    /// A dashed target per day.
    pub daily_budget: Option<f64>,
    /// Groups before Other. Default 5.
    pub max_series: usize,
    /// The plot's height. Default 220.
    pub height: f32,
    /// The money's ISO code.
    pub currency: String,
    /// Skeleton at the final size.
    pub loading: bool,
}

impl Default for CostExplorerProps {
    fn default() -> Self {
        Self {
            records: Vec::new(),
            previous_records: None,
            variant: CostVariant::Bars,
            daily_budget: None,
            max_series: 5,
            height: 220.0,
            currency: "USD".to_owned(),
            loading: false,
        }
    }
}

/// One row of the breakdown.
#[derive(Clone, Debug, PartialEq)]
pub struct CostGroup {
    /// Its name; `Other` for the fold.
    pub name: String,
    /// How many groups it folds (Other only).
    pub folded: usize,
    /// Its spend.
    pub spend: f64,
    /// Its share of the total.
    pub share: f64,
    /// Its change against the period before; `None` when new or without a period before.
    pub change: Option<f64>,
    /// Whether it had no spend in the period before.
    pub new: bool,
    /// Its requests.
    pub requests: u64,
}

impl CostExplorerProps {
    setters!(
        records: Vec<CostRecord>,
        previous_records: Option<Vec<CostRecord>>,
        variant: CostVariant,
        daily_budget: Option<f64>,
        max_series: usize,
        height: f32,
        currency: String,
        loading: bool,
    );

    /// An explorer over `records`.
    #[must_use]
    pub fn new(records: Vec<CostRecord>) -> Self {
        Self {
            records,
            ..Self::default()
        }
    }

    /// The days, in order.
    #[must_use]
    pub fn days(&self) -> Vec<String> {
        let mut d: Vec<String> = self.records.iter().map(|r| r.day.clone()).collect();
        d.sort();
        d.dedup();
        d
    }

    /// The total spend.
    #[must_use]
    pub fn total(&self) -> f64 {
        self.records.iter().map(|r| r.cost).sum()
    }

    /// The change of the total against the period before.
    #[must_use]
    pub fn change(&self) -> Option<f64> {
        let before: f64 = self.previous_records.as_ref()?.iter().map(|r| r.cost).sum();
        (before > 0.0).then(|| self.total() / before - 1.0)
    }

    /// The breakdown by `d`: the biggest `max_series` groups, then Other.
    #[must_use]
    pub fn groups(&self, d: CostDimension) -> Vec<CostGroup> {
        let mut by: HashMap<&str, (f64, u64)> = HashMap::new();
        for r in &self.records {
            let e = by.entry(r.group(d)).or_default();
            e.0 += r.cost;
            e.1 = e.1.saturating_add(r.requests);
        }
        let mut before: HashMap<&str, f64> = HashMap::new();
        if let Some(prev) = &self.previous_records {
            for r in prev {
                *before.entry(r.group(d)).or_default() += r.cost;
            }
        }
        let mut list: Vec<(&str, f64, u64)> = by.into_iter().map(|(k, (c, n))| (k, c, n)).collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        let total = self.total().max(1e-12);
        let keep = self.max_series.max(1);
        let has_prev = self.previous_records.is_some();
        let make = |name: String, folded: usize, spend: f64, prev: f64, requests: u64| CostGroup {
            name,
            folded,
            spend,
            share: spend / total,
            change: (has_prev && prev > 0.0).then(|| spend / prev - 1.0),
            new: has_prev && prev <= 0.0,
            requests,
        };
        let mut out: Vec<CostGroup> = list
            .iter()
            .take(keep)
            .map(|(k, c, n)| make((*k).to_owned(), 0, *c, before.get(k).copied().unwrap_or(0.0), *n))
            .collect();
        let rest: Vec<&(&str, f64, u64)> = list.iter().skip(keep).collect();
        if !rest.is_empty() {
            let spend = rest.iter().map(|r| r.1).sum();
            let prev = rest.iter().map(|r| before.get(r.0).copied().unwrap_or(0.0)).sum();
            let requests = rest.iter().fold(0_u64, |a, r| a.saturating_add(r.2));
            out.push(make("Other".to_owned(), rest.len(), spend, prev, requests));
        }
        out
    }

    fn model(&self, d: CostDimension, colors: &[Color]) -> StackModel {
        let groups = self.groups(d);
        let named: Vec<&str> = groups
            .iter()
            .filter(|g| g.folded == 0)
            .map(|g| g.name.as_str())
            .collect();
        let days = self.days();
        let index: HashMap<&str, usize> = days.iter().enumerate().map(|(i, d)| (d.as_str(), i)).collect();
        let mut values = vec![vec![0.0; groups.len()]; days.len()];
        for r in &self.records {
            let s = named.iter().position(|n| *n == r.group(d)).unwrap_or(named.len());
            if let Some(v) = index
                .get(r.day.as_str())
                .and_then(|i| values.get_mut(*i))
                .and_then(|row| row.get_mut(s))
            {
                *v += r.cost;
            }
        }
        StackModel {
            labels: days.iter().map(|d| format_day(d)).collect(),
            slots: days,
            series: groups.iter().map(|g| g.name.clone()).collect(),
            colors: groups
                .iter()
                .enumerate()
                .map(|(i, g)| {
                    if g.folded > 0 {
                        colors.last().copied().unwrap_or(Color::TRANSPARENT)
                    } else {
                        colors.get(i).copied().unwrap_or(Color::TRANSPARENT)
                    }
                })
                .collect(),
            values,
            share: false,
            area: self.variant == CostVariant::Area,
            target: self.daily_budget,
            target_label: self
                .daily_budget
                .map(|b| {
                    format!(
                        "Budget {}/day",
                        crate::observability::parts::format_money_whole(b, &self.currency)
                    )
                })
                .unwrap_or_default(),
            height: self.height,
            figures: Figures::Money(self.currency.clone()),
        }
    }
}

/// A change as a signed percent: `+34.1%`.
fn percent(v: f64) -> String {
    let sign = if v >= 0.0 { "+" } else { "\u{2212}" };
    format!("{sign}{:.1}%", v.abs() * 100.0)
}

/// A cost explorer being built.
#[must_use]
pub struct CostExplorer {
    props: Value<CostExplorerProps>,
    dimension: Bind<CostDimension>,
}

/// A cost explorer showing `props` (a value, or a closure that reads the records).
pub fn cost_explorer<M>(props: impl IntoValue<CostExplorerProps, M>) -> CostExplorer {
    CostExplorer {
        props: props.into_value(),
        dimension: Bind::default_value(CostDimension::Model),
    }
}

impl CostExplorer {
    bind_setters!(dimension: CostDimension, dimension_model, dimension, default_dimension, on_dimension_change);
}

impl IntoElement for CostExplorer {
    fn into_element(self) -> Element {
        let Self { props, dimension } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let dim = once::use_model(dimension);
            let d = move || dim.get().unwrap_or_default();
            let groups = Computed::new(move || data.with(|p| p.groups(d())));
            let palette = Computed::new(move || {
                let n = data.with(|p| p.max_series.max(1));
                let mut out: Vec<Color> = (0..n).map(|i| chart_color(c, i)).collect();
                out.push(c.get().gray.get(600));
                out
            });
            let model = Computed::new(move || palette.with(|pal| data.with(|p| p.model(d(), pal))));
            // The group lit by a click (kept) and by pointing, by name so a new day keeps them.
            let pinned: Signal<Option<String>> = Signal::new(None);
            let hovered: Signal<Option<String>> = Signal::new(None);
            let pointed: Signal<Option<usize>> = Signal::new(None);
            let active: Signal<Option<usize>> = Signal::new(None);
            let _drop = gui::watch(
                move || groups.with(|g| g.iter().map(|g| g.name.clone()).collect::<Vec<_>>()),
                move |names, _| {
                    if pinned.get_untracked().is_some_and(|p| !names.contains(&p)) {
                        pinned.set(None);
                    }
                    if active
                        .get_untracked()
                        .is_some_and(|a| a >= gui::untrack(|| model.with(|m| m.slots.len())))
                    {
                        active.set(None);
                    }
                },
            );
            let lit = move || {
                let name = hovered.get().or_else(|| pinned.get())?;
                groups.with(|g| g.iter().position(|g| g.name == name))
            };
            let row_lit = move |name: &str| {
                let by_pointer = pointed
                    .get()
                    .and_then(|i| groups.with(|g| g.get(i).map(|g| g.name.clone())));
                hovered.get().as_deref() == Some(name)
                    || pinned.get().as_deref() == Some(name)
                    || by_pointer.as_deref() == Some(name)
            };
            let empty = move || data.with(|p| p.records.is_empty());
            col(16.0)
                .named("cost-explorer")
                .role(Role::Group)
                .aria_label("Cost explorer")
                .text_size(13.0)
                .text_color(move || c.get().fg)
                .child(
                    row(12.0)
                        .align_items(Align::End)
                        .child(
                            col(4.0)
                                .flex_grow(1.0)
                                .child(quiet(c, move || {
                                    data.with(|p| format!("Spend, last {} days", p.days().len()))
                                }))
                                .child(
                                    row(10.0)
                                        .align_items(Align::Baseline)
                                        .child(
                                            text_bound(move || data.with(|p| money(p.total(), &p.currency)))
                                                .named("cost-explorer-total")
                                                .text_size(28.0)
                                                .font_weight(600)
                                                .tabular_nums(true),
                                        )
                                        .child(show(
                                            move || data.with(|p| p.change().is_some()),
                                            move || {
                                                row(6.0)
                                                    .child(
                                                        pill(
                                                            c,
                                                            move || {
                                                                if data.with(|p| p.change().unwrap_or(0.0)) > 0.0 {
                                                                    Tone::Bad
                                                                } else {
                                                                    Tone::Good
                                                                }
                                                            },
                                                            move || data.with(|p| percent(p.change().unwrap_or(0.0))),
                                                        )
                                                        .named("cost-explorer-change"),
                                                    )
                                                    .child(quiet(c, move || {
                                                        data.with(|p| format!("vs the {} days before", p.days().len()))
                                                    }))
                                            },
                                        )),
                                ),
                        )
                        .child(segmented(
                            c,
                            "cost-explorer-dimension",
                            "Break down by",
                            vec![
                                ("Model", CostDimension::Model),
                                ("User", CostDimension::User),
                                ("Feature", CostDimension::Feature),
                            ],
                            d,
                            move |v| dim.set(v),
                        )),
                )
                .child(
                    show(
                        move || data.with(|p| p.loading),
                        move || {
                            shadcn::skeleton()
                                .named("cost-explorer-loading")
                                .height(move || data.with(|p| p.height) + 20.0)
                                .radius(move || c.get().radius.md)
                                .background(move || c.get().fill)
                        },
                    )
                    .or_else(move || {
                        show(empty, move || {
                            div()
                                .named("cost-explorer-empty")
                                .height(move || data.with(|p| p.height))
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center)
                                .child(quiet(c, || "No spend in this period".to_owned()))
                        })
                        .or_else(move || {
                            stack_plot(
                                c,
                                "cost-explorer-plot",
                                move || {
                                    data.with(|p| {
                                        format!(
                                            "Spend per day by {}, {} total",
                                            d().label().to_lowercase(),
                                            money(p.total(), &p.currency)
                                        )
                                    })
                                },
                                model,
                                active,
                                lit,
                                pointed,
                            )
                        })
                    }),
                )
                .child(show(
                    move || !empty() && !data.with(|p| p.loading),
                    move || table(c, data, groups, palette, d, pinned, hovered, row_lit),
                ))
        })
        .into_element()
    }
}

/// The breakdown table.
#[expect(
    clippy::too_many_arguments,
    reason = "the table reads every piece of the explorer's state"
)]
fn table(
    c: ChatcnHandle,
    data: Computed<CostExplorerProps>,
    groups: Computed<Vec<CostGroup>>,
    palette: Computed<Vec<Color>>,
    d: impl Fn() -> CostDimension + Copy + 'static,
    pinned: Signal<Option<String>>,
    hovered: Signal<Option<String>>,
    row_lit: impl Fn(&str) -> bool + Copy + 'static,
) -> gui::Div {
    let has_prev = move || data.with(|p| p.previous_records.is_some());
    let head = move |w: Option<f32>, words: &'static str, right: bool| {
        let t = gui::text(words)
            .role(Role::ColumnHeader)
            .text_size(12.0)
            .font_weight(500)
            .text_color(move || c.get().fg_muted)
            .text_align(if right { TextAlign::Right } else { TextAlign::Left });
        match w {
            Some(w) => t.width(w).flex_shrink(0.0),
            None => t.flex_grow(1.0).min_width(0.0),
        }
    };
    col(0.0)
        .named("cost-explorer-table")
        .role(Role::Table)
        .aria_label(move || Some(format!("Spend by {}", d().label().to_lowercase())))
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .overflow(Overflow::Hidden)
        .child(
            row(12.0)
                .role(Role::Row)
                .height(36.0)
                .padding_x(12.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    text_bound(move || d().label().to_owned())
                        .role(Role::ColumnHeader)
                        .flex_grow(1.0)
                        .text_size(12.0)
                        .font_weight(500)
                        .text_color(move || c.get().fg_muted),
                )
                .child(head(Some(96.0), "Spend", true))
                .child(head(Some(140.0), "Share", true))
                .child(show(has_prev, move || head(Some(88.0), "Change", true)))
                .child(head(Some(88.0), "Requests", true)),
        )
        .child(each(
            move || {
                groups.with(|g| {
                    g.iter()
                        .enumerate()
                        .map(|(i, g)| (i, g.name.clone()))
                        .collect::<Vec<_>>()
                })
            },
            |(_, n): &(usize, String)| n.clone(),
            move |r| {
                let r2 = r;
                let i = move || r2.with_item(|(i, _)| *i);
                let g = Computed::new(move || groups.with(|g| g.get(i()).cloned()));
                let name = move || g.with(|g| g.as_ref().map(|g| g.name.clone()).unwrap_or_default());
                let on = move || row_lit(&name());
                let kept = move || pinned.get().as_deref() == Some(name().as_str());
                let color = move || {
                    let folded = g.with(|g| g.as_ref().is_some_and(|g| g.folded > 0));
                    palette
                        .with(|p| if folded { p.last().copied() } else { p.get(i()).copied() })
                        .unwrap_or(c.get().fg_muted)
                };
                let it = Interaction::new();
                row(12.0)
                    .named("cost-explorer-row")
                    .role(Role::Row)
                    .height(40.0)
                    .padding_x(12.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .background(move || on().then(|| c.get().fill))
                    .on_hover(move |inside| {
                        if inside {
                            hovered.set(Some(gui::untrack(name)));
                        } else if hovered.get_untracked().as_deref() == Some(gui::untrack(name).as_str()) {
                            hovered.set(None);
                        }
                    })
                    .child(
                        row(8.0)
                            .flex_grow(1.0)
                            .child(
                                div()
                                    .named("cost-explorer-toggle")
                                    .interaction(it)
                                    .role(Role::Button)
                                    .aria_label(move || Some(format!("Light {}", name())))
                                    .aria_pressed(move || Some(if kept() { Toggled::True } else { Toggled::False }))
                                    .focusable()
                                    .cursor(Cursor::Pointer)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .radius(4.0)
                                    .ring(move || it.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                    .on_click(move |_| {
                                        let n = gui::untrack(name);
                                        pinned.set(if pinned.get_untracked().as_deref() == Some(n.as_str()) {
                                            None
                                        } else {
                                            Some(n)
                                        });
                                    })
                                    .child(div().size(8.0).radius(999.0).background(color))
                                    .child(text_bound(name).font_weight(500)),
                            )
                            .child(quiet(c, move || {
                                g.with(|g| {
                                    g.as_ref()
                                        .filter(|g| g.folded > 0)
                                        .map(|g| format!("{} more", g.folded))
                                        .unwrap_or_default()
                                })
                            })),
                    )
                    .child(
                        text_bound(move || {
                            let cur = data.with(|p| p.currency.clone());
                            g.with(|g| g.as_ref().map(|g| money(g.spend, &cur)).unwrap_or_default())
                        })
                        .role(Role::Cell)
                        .width(96.0)
                        .flex_shrink(0.0)
                        .text_align(TextAlign::Right)
                        .font_weight(600)
                        .tabular_nums(true),
                    )
                    .child(
                        row(10.0)
                            .role(Role::Cell)
                            .width(140.0)
                            .flex_shrink(0.0)
                            .justify_content(Justify::End)
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .width(56.0)
                                    .height(4.0)
                                    .radius(999.0)
                                    .background(move || c.get().fill)
                                    .child(
                                        div()
                                            .height(pct(100.0))
                                            .radius(999.0)
                                            .width(move || {
                                                pct(narrow(g.with(|g| g.as_ref().map_or(0.0, |g| g.share))) * 100.0)
                                            })
                                            .background(color),
                                    ),
                            )
                            .child(
                                text_bound(move || {
                                    g.with(|g| {
                                        g.as_ref()
                                            .map(|g| format!("{:.1}%", g.share * 100.0))
                                            .unwrap_or_default()
                                    })
                                })
                                .width(44.0)
                                .text_align(TextAlign::Right)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                            ),
                    )
                    .child(show(has_prev, move || {
                        row(0.0)
                            .role(Role::Cell)
                            .width(88.0)
                            .flex_shrink(0.0)
                            .justify_content(Justify::End)
                            .child(pill(
                                c,
                                move || {
                                    g.with(|g| match g {
                                        Some(g) if g.new => Tone::Info,
                                        Some(g) if g.change.unwrap_or(0.0) > 0.0 => Tone::Bad,
                                        Some(_) => Tone::Good,
                                        None => Tone::Neutral,
                                    })
                                },
                                move || {
                                    g.with(|g| match g {
                                        Some(g) if g.new => "New".to_owned(),
                                        Some(g) => g.change.map(percent).unwrap_or_default(),
                                        None => String::new(),
                                    })
                                },
                            ))
                    }))
                    .child(
                        text_bound(move || {
                            g.with(|g| {
                                g.as_ref()
                                    .map(|g| crate::agents::format_count(g.requests))
                                    .unwrap_or_default()
                            })
                        })
                        .role(Role::Cell)
                        .width(88.0)
                        .flex_shrink(0.0)
                        .text_align(TextAlign::Right)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_muted),
                    )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(day: u32, model: &str, cost: f64) -> CostRecord {
        CostRecord::new(format!("2026-10-{day:02}"), model, "ana", "chat", cost, 10)
    }

    #[test]
    fn the_biggest_groups_keep_their_place_and_the_rest_fold_into_other() {
        let records = vec![
            rec(1, "a", 10.0),
            rec(1, "b", 5.0),
            rec(2, "c", 1.0),
            rec(2, "d", 0.5),
            rec(2, "a", 10.0),
        ];
        let p = CostExplorerProps::new(records)
            .max_series(2)
            .previous_records(Some(vec![rec(1, "a", 10.0), rec(1, "c", 3.0)]));
        let g = p.groups(CostDimension::Model);
        let names: Vec<&str> = g.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "Other"]);
        assert_eq!(g[2].folded, 2);
        assert!(g[1].new, "b had no spend before");
        assert_eq!(g[0].change, Some(1.0));
        assert_eq!(percent(0.341), "+34.1%");
        assert_eq!(money(265.7, "USD"), "$265.70");
    }
}
