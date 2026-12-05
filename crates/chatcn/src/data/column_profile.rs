//! Column summaries computed from samples or supplied by a data service.

use std::collections::{BTreeMap, BTreeSet};

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, Key, NamedKey, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::{DataValueFormat, box_stats, format_amount, histogram_bins, sorted_values};
use crate::{Json, theme::use_chatcn};

/// Inferred or explicitly selected column type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProfileType {
    /// Text or mixed data.
    #[default]
    Text,
    /// Numeric quantities.
    Number,
    /// Boolean flags.
    Boolean,
    /// ISO calendar dates.
    Date,
}

impl ProfileType {
    fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Number => "Number",
            Self::Boolean => "Boolean",
            Self::Date => "Date",
        }
    }
}

/// One bin or one common value.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProfileBucket {
    /// Label for the value or range.
    pub label: String,
    /// Number of values.
    pub count: usize,
    /// This bucket contains only outliers.
    pub outliers: bool,
}

impl ProfileBucket {
    /// A normal bucket with a label and frequency.
    #[must_use]
    pub fn new(label: impl Into<String>, count: usize) -> Self {
        Self {
            label: label.into(),
            count,
            outliers: false,
        }
    }
    setters!(outliers: bool);
}

/// A profile computed from values or loaded from a data service.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProfileStats {
    /// Column type.
    pub kind: ProfileType,
    /// Null or absent values.
    pub nulls: usize,
    /// Number of distinct non-null values.
    pub unique: usize,
    /// Number of numeric outliers.
    pub outliers: usize,
    /// Total rows.
    pub rows: usize,
    /// Ordered distribution.
    pub buckets: Vec<ProfileBucket>,
    /// Proposed conversion and count of non-null values that would fail.
    pub conversion: Option<(ProfileType, usize)>,
}

impl ProfileStats {
    setters!(
        kind: ProfileType, nulls: usize, unique: usize, outliers: usize, rows: usize,
        buckets: Vec<ProfileBucket>, conversion: Option<(ProfileType, usize)>,
    );
}

/// A column to profile.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ProfileColumn {
    /// Column name.
    pub name: String,
    /// Sample values. Omit when providing precomputed statistics.
    pub values: Vec<Json>,
    /// Statistics for large datasets.
    pub stats: Option<ProfileStats>,
    /// Override type after a conversion.
    pub interpreted_as: Option<ProfileType>,
    /// Numeric display format.
    pub format: DataValueFormat,
}

impl ProfileColumn {
    /// Start with an empty sample.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            values: Vec::new(),
            stats: None,
            interpreted_as: None,
            format: DataValueFormat::default(),
        }
    }
    setters!(values: Vec<Json>, stats: Option<ProfileStats>, interpreted_as: Option<ProfileType>, format: DataValueFormat);
}

fn iso_date(text: &str) -> bool {
    let Some((year, rest)) = text.split_once('-') else {
        return false;
    };
    let Some((month, day)) = rest.split_once('-') else {
        return false;
    };
    if year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (year.parse::<u32>(), month.parse::<u32>(), day.parse::<u32>()) else {
        return false;
    };
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    };
    (1..=days).contains(&day)
}

fn number(value: &Json) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str()?.trim().parse().ok())
        .filter(|value| value.is_finite())
}

fn parses(value: &Json, kind: ProfileType) -> bool {
    match kind {
        ProfileType::Text => true,
        ProfileType::Number => number(value).is_some(),
        ProfileType::Boolean => {
            value.is_boolean()
                || value
                    .as_str()
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("true") || v.trim().eq_ignore_ascii_case("false"))
        }
        ProfileType::Date => value.as_str().is_some_and(|value| iso_date(value.trim())),
    }
}

fn numeric_buckets(values: &[Json], format: &DataValueFormat) -> (usize, Vec<ProfileBucket>) {
    let numbers: Vec<_> = values.iter().filter_map(number).collect();
    let Some(stats) = box_stats(&numbers) else {
        return (0, Vec::new());
    };
    let low = numbers.iter().filter(|&&x| x < stats.low).count();
    let high = numbers.iter().filter(|&&x| x > stats.high).count();
    let regular = sorted_values(
        &numbers
            .into_iter()
            .filter(|&x| x >= stats.low && x <= stats.high)
            .collect::<Vec<_>>(),
    );
    let width = if stats.high > stats.low {
        (stats.high - stats.low) / 8.0
    } else {
        1.0
    };
    let format_value = |value| format_amount(value, format, "");
    let mut buckets = Vec::new();
    if low > 0 {
        buckets.push(ProfileBucket::new(format!("Below {}", format_value(stats.low)), low).outliers(true));
    }
    buckets.extend(histogram_bins(&regular, width).into_iter().map(|bin| {
        ProfileBucket::new(
            format!("{} to {}", format_value(bin.lo), format_value(bin.hi)),
            bin.count,
        )
    }));
    if high > 0 {
        buckets.push(ProfileBucket::new(format!("Above {}", format_value(stats.high)), high).outliers(true));
    }
    (low.saturating_add(high), buckets)
}

/// Profile a column. Ninety percent of non-null values must parse before offering conversion.
#[must_use]
pub fn profile_column(column: &ProfileColumn) -> ProfileStats {
    if let Some(stats) = &column.stats {
        return stats.clone();
    }
    let values: Vec<_> = column.values.iter().filter(|value| !value.is_null()).cloned().collect();
    let kind = column.interpreted_as.unwrap_or_else(|| {
        if !values.is_empty() && values.iter().all(Json::is_number) {
            ProfileType::Number
        } else if !values.is_empty() && values.iter().all(Json::is_boolean) {
            ProfileType::Boolean
        } else {
            ProfileType::Text
        }
    });
    let distinct: BTreeSet<_> = values.iter().map(Json::to_string).collect();
    let conversion = (kind == ProfileType::Text && !values.is_empty())
        .then(|| {
            [ProfileType::Date, ProfileType::Number, ProfileType::Boolean]
                .into_iter()
                .map(|kind| (kind, values.iter().filter(|value| !parses(value, kind)).count()))
                .filter(|(_, fails)| *fails <= values.len().saturating_div(10))
                .min_by_key(|(_, fails)| *fails)
        })
        .flatten();
    let (outliers, buckets) = if kind == ProfileType::Number {
        numeric_buckets(&values, &column.format)
    } else {
        let mut counts = BTreeMap::<String, usize>::new();
        for value in &values {
            let label = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
            let count = counts.entry(label).or_default();
            *count = count.saturating_add(1);
        }
        let mut groups: Vec<_> = counts.into_iter().collect();
        groups.sort_by(|(a, ac), (b, bc)| bc.cmp(ac).then_with(|| a.cmp(b)));
        (
            0,
            groups
                .into_iter()
                .take(6)
                .map(|(label, count)| ProfileBucket::new(label, count))
                .collect(),
        )
    };
    ProfileStats {
        kind,
        nulls: column.values.len().saturating_sub(values.len()),
        unique: distinct.len(),
        outliers,
        rows: column.values.len(),
        buckets,
        conversion,
    }
}

/// Column profile layout and load state.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct ColumnProfileProps {
    /// Heading.
    pub title: String,
    /// Profiles to display.
    pub columns: Vec<ProfileColumn>,
    /// Stack the panels vertically.
    pub list: bool,
    /// Column currently being converted.
    pub fixing: Option<String>,
    /// Waiting for the data service.
    pub loading: bool,
    /// Load failure.
    pub error: Option<String>,
}

impl ColumnProfileProps {
    setters!(title: String, columns: Vec<ProfileColumn>, list: bool, fixing: Option<String>, loading: bool, error: Option<String>);
}

/// A column profiler with application-owned conversion.
#[must_use]
pub struct ColumnProfile {
    props: gui::value::Value<ColumnProfileProps>,
    fix: Option<Callback<(String, ProfileType)>>,
    retry: Option<Callback<()>>,
}

/// Render the typed summary and distribution for each column.
pub fn column_profile<M>(props: impl IntoValue<ColumnProfileProps, M>) -> ColumnProfile {
    ColumnProfile {
        props: props.into_value(),
        fix: None,
        retry: None,
    }
}

impl ColumnProfile {
    /// Request conversion of a column.
    pub fn on_fix_type(mut self, f: impl Fn(String, ProfileType) + 'static) -> Self {
        self.fix = Some(Callback::new(move |(name, kind)| f(name, kind)));
        self
    }
    /// Retry loading after an error.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.retry = Some(Callback::new(move |()| f()));
        self
    }
}

impl IntoElement for ColumnProfile {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let profiles = Computed::new(move || {
                data.with(|p| {
                    if p.loading || p.error.is_some() {
                        Vec::new()
                    } else {
                        p.columns
                            .iter()
                            .map(|col| (col.name.clone(), profile_column(col)))
                            .collect()
                    }
                })
            });
            let fix = self.fix.clone();
            let retry = self.retry;
            let can_retry = retry.is_some();
            let c = use_chatcn();
            div()
                .named("column-profile")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            if let Some(error) = &p.error {
                                error.clone()
                            } else if p.loading {
                                "Profiling columns".into()
                            } else if p.columns.is_empty() {
                                "No columns".into()
                            } else {
                                String::new()
                            }
                        })
                    })
                    .role(Role::Status),
                )
                .child(show(
                    move || can_retry && data.with(|p| p.error.is_some()),
                    move || {
                        let retry = retry.clone();
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .child(text("Retry"))
                            .on_click(move |_| {
                                if let Some(retry) = &retry {
                                    let _called = retry.call(());
                                }
                            })
                    },
                ))
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .flex_direction(move || {
                            if data.with(|p| p.list) {
                                FlexDirection::Column
                            } else {
                                FlexDirection::Row
                            }
                        })
                        .overflow_x(Overflow::Scroll)
                        .child(each(
                            move || profiles.get(),
                            |profile| profile.0.clone(),
                            move |row| {
                                let cursor = Signal::new(0_usize);
                                let fix = fix.clone();
                                let can_fix = fix.is_some();
                                let selected = move || {
                                    row.with_item(|(_, stats)| {
                                        stats
                                            .buckets
                                            .get(cursor.get().min(stats.buckets.len().saturating_sub(1)))
                                            .map_or_else(
                                                || "No values".into(),
                                                |bin| format!("{}, {} rows", bin.label, bin.count),
                                            )
                                    })
                                };
                                let fix_in_progress = move || data.with(|p| p.fixing.as_ref() == Some(&row.key()));
                                div()
                                    .named("column-profile-column")
                                    .role(Role::Region)
                                    .aria_label(move || {
                                        Some(row.with_item(|(name, stats)| format!("{name}, {}", stats.kind.label())))
                                    })
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .min_width(164.0)
                                    .gap(6.0)
                                    .padding(10.0)
                                    .border(1.0)
                                    .border_color(move || c.get().border)
                                    .radius(move || c.get().radius.md)
                                    .child(text_bound(move || {
                                        row.with_item(|(name, stats)| format!("{name}  ·  {}", stats.kind.label()))
                                    }))
                                    .child(
                                        div()
                                            .named("column-profile-plot")
                                            .focusable()
                                            .role(Role::Slider)
                                            .aria_label(move || Some(format!("Distribution of {}", row.key())))
                                            .aria_value(selected)
                                            .height(64.0)
                                            .display(Display::Flex)
                                            .align_items(Align::End)
                                            .gap(2.0)
                                            .on_key_down(move |event| {
                                                let last = gui::untracked(|| {
                                                    row.with_item(|(_, stats)| stats.buckets.len().saturating_sub(1))
                                                });
                                                let cur = cursor.get_untracked().min(last);
                                                let at = match event.key {
                                                    Key::Named(NamedKey::ArrowLeft) => cur.saturating_sub(1),
                                                    Key::Named(NamedKey::ArrowRight) => cur.saturating_add(1).min(last),
                                                    Key::Named(NamedKey::Home) => 0,
                                                    Key::Named(NamedKey::End) => last,
                                                    _ => return false,
                                                };
                                                cursor.set(at);
                                                true
                                            })
                                            .child(each(
                                                move || row.with_item(|(_, stats)| (0..stats.buckets.len()).collect()),
                                                |i: &usize| *i,
                                                move |bin| {
                                                    let i = bin.key();
                                                    div()
                                                        .width(12.0)
                                                        .radius(2.0)
                                                        .aria_hidden(true)
                                                        .height(move || {
                                                            row.with_item(|(_, stats)| {
                                                                let max = stats
                                                                    .buckets
                                                                    .iter()
                                                                    .map(|bin| bin.count)
                                                                    .max()
                                                                    .unwrap_or(1)
                                                                    .max(1);
                                                                let count =
                                                                    stats.buckets.get(i).map_or(0, |bin| bin.count);
                                                                super::parts::px32(
                                                                    super::parts::fl(count) / super::parts::fl(max)
                                                                        * 54.0,
                                                                )
                                                                .max(2.0)
                                                            })
                                                        })
                                                        .background(move || {
                                                            if row.with_item(|(_, stats)| {
                                                                stats.buckets.get(i).is_some_and(|bin| bin.outliers)
                                                            }) {
                                                                c.get().status.amber.fg
                                                            } else {
                                                                c.get().status.blue.fg
                                                            }
                                                        })
                                                        .opacity(move || if cursor.get() == i { 1.0 } else { 0.55 })
                                                        .on_hover(move |hovered| {
                                                            if hovered {
                                                                cursor.set(i);
                                                            }
                                                        })
                                                },
                                            )),
                                    )
                                    .child(text_bound(selected).named("column-profile-bucket"))
                                    .child(text_bound(move || {
                                        row.with_item(|(_, stats)| {
                                            format!(
                                                "{} null · {} unique · {} outliers",
                                                stats.nulls, stats.unique, stats.outliers
                                            )
                                        })
                                    }))
                                    .child(show(
                                        move || can_fix && row.with_item(|(_, stats)| stats.conversion.is_some()),
                                        move || {
                                            let fix = fix.clone();
                                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                                .named("column-profile-convert")
                                                .disabled(fix_in_progress)
                                                .child(text_bound(move || {
                                                    if fix_in_progress() {
                                                        "Converting".into()
                                                    } else {
                                                        row.with_item(|(_, stats)| {
                                                            stats.conversion.map_or_else(String::new, |(kind, bad)| {
                                                                format!("Convert to {} ({bad} invalid)", kind.label())
                                                            })
                                                        })
                                                    }
                                                }))
                                                .on_click(move |_| {
                                                    if !gui::untracked(fix_in_progress)
                                                        && let Some((kind, _)) = gui::untracked(|| {
                                                            row.with_item(|(_, stats)| stats.conversion)
                                                        })
                                                        && let Some(fix) = &fix
                                                    {
                                                        let _called = fix.call((row.key(), kind));
                                                    }
                                                })
                                        },
                                    ))
                            },
                        )),
                )
        })
        .into_element()
    }
}
