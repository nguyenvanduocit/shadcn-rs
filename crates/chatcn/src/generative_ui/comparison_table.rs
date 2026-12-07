//! Comparison table: options side by side, the best value in each row marked with a check and a word (Lowest,
//! Highest), the recommended option tinted, and a choose button per column.
//!
//! A real table: a caption (the title), column headers for the options and row headers for the attributes. The
//! table sits in a focusable scroll region the arrows scroll when it is wider than the answer; then each choose
//! button is a Tab stop. Booleans are a check or a dash with a hidden Yes or No. Choosing swaps the label to Chosen
//! with no movement and locks the other columns. While options stream, `expected_options` columns are reserved.

use std::collections::BTreeMap;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Role, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::agents::parts::Latest;
use crate::generative_ui::parts::{NumberFormat, block, format_money, format_number, title_text};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One cell's value.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum ComparisonValue {
    /// Nothing for this option.
    #[default]
    Missing,
    /// A number, written by the attribute's type.
    Number(f64),
    /// Words.
    Text(String),
    /// Yes or no.
    Bool(bool),
}

impl From<f64> for ComparisonValue {
    fn from(v: f64) -> Self {
        Self::Number(v)
    }
}

impl From<bool> for ComparisonValue {
    fn from(v: bool) -> Self {
        Self::Bool(v)
    }
}

impl From<&str> for ComparisonValue {
    fn from(v: &str) -> Self {
        Self::Text(v.to_owned())
    }
}

/// One option: a column.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ComparisonOption {
    /// Its id, what choosing reports.
    pub id: String,
    /// Its name, the column header.
    pub name: String,
    /// A line under the name.
    pub description: Option<String>,
    /// Its values by attribute key.
    pub values: BTreeMap<String, ComparisonValue>,
    /// Tinted and badged as the pick.
    pub recommended: bool,
}

// Values come from data and are never NaN once set through `value` (a non-finite number is missing).
impl Eq for ComparisonOption {}

impl ComparisonOption {
    /// The option `id` named `name`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            ..Self::default()
        }
    }

    setters!(description: Option<String>, recommended: bool);

    /// Its value for `key` (a non-finite number counts as missing).
    #[must_use]
    pub fn value(mut self, key: impl Into<String>, v: impl Into<ComparisonValue>) -> Self {
        let v = match v.into() {
            ComparisonValue::Number(n) if !n.is_finite() => ComparisonValue::Missing,
            v => v,
        };
        self.values.insert(key.into(), v);
        self
    }
}

/// How an attribute's values read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AttributeType {
    /// As given.
    #[default]
    Text,
    /// A grouped number.
    Number,
    /// Money in the table's currency.
    Currency,
    /// A fraction as a percent.
    Percent,
    /// Yes or no.
    Boolean,
}

impl AttributeType {
    /// The type a name gives, for specs.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "text" | "string" => Some(Self::Text),
            "number" => Some(Self::Number),
            "currency" => Some(Self::Currency),
            "percent" => Some(Self::Percent),
            "boolean" | "bool" => Some(Self::Boolean),
            _ => None,
        }
    }
}

/// Which end of a row wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Better {
    /// The lowest value.
    Lower,
    /// The highest value.
    Higher,
}

/// One attribute: a row.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ComparisonAttribute {
    /// The values' key.
    pub key: String,
    /// The row header.
    pub label: String,
    /// How values read.
    pub kind: AttributeType,
    /// Which end wins; none marks nothing.
    pub better: Option<Better>,
    /// A unit after numbers.
    pub unit: Option<String>,
    /// A quiet line under the label.
    pub hint: Option<String>,
}

impl ComparisonAttribute {
    /// The row `key` headed `label`.
    #[must_use]
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    setters!(kind: AttributeType, better: Option<Better>, unit: Option<String>, hint: Option<String>);
}

/// What a comparison table shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ComparisonTableProps {
    /// The caption.
    pub title: Option<String>,
    /// The options.
    pub options: Vec<ComparisonOption>,
    /// The attributes.
    pub attributes: Vec<ComparisonAttribute>,
    /// Mark each row's best value. On by default.
    pub mark_best: bool,
    /// The choose buttons' label ("Choose" by default).
    pub select_label: Option<String>,
    /// The chosen option: its label reads Chosen and the others lock.
    pub selected_id: Option<String>,
    /// Columns reserved while options stream.
    pub expected_options: Option<usize>,
    /// The currency for money.
    pub currency: String,
    /// A quiet line under the table.
    pub footer: Option<String>,
    /// Reserved columns and rows.
    pub loading: bool,
    /// Options still arriving.
    pub streaming: bool,
    /// Chosen: the option's id. Adds the choose row.
    pub on_select: Option<Callback<String>>,
}

impl ComparisonTableProps {
    /// `options` compared on `attributes`.
    #[must_use]
    pub fn new(options: Vec<ComparisonOption>, attributes: Vec<ComparisonAttribute>) -> Self {
        Self {
            options,
            attributes,
            mark_best: true,
            ..Self::default()
        }
    }

    setters!(
        title: Option<String>,
        options: Vec<ComparisonOption>,
        attributes: Vec<ComparisonAttribute>,
        mark_best: bool,
        select_label: Option<String>,
        selected_id: Option<String>,
        expected_options: Option<usize>,
        currency: String,
        footer: Option<String>,
        loading: bool,
        streaming: bool,
    );

    /// Set [`on_select`](Self::on_select).
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }

    /// The ids holding row `key`'s best value: none when the row has no `better`, fewer than two numbers, or every
    /// option ties.
    #[must_use]
    pub fn best(&self, key: &str) -> Vec<String> {
        let Some(a) = self.attributes.iter().find(|a| a.key == key) else {
            return Vec::new();
        };
        let Some(better) = a.better.filter(|_| self.mark_best) else {
            return Vec::new();
        };
        let nums: Vec<(&str, f64)> = self
            .options
            .iter()
            .filter_map(|o| match o.values.get(key) {
                Some(ComparisonValue::Number(n)) => Some((o.id.as_str(), *n)),
                Some(ComparisonValue::Bool(b)) => Some((o.id.as_str(), if *b { 1.0 } else { 0.0 })),
                _ => None,
            })
            .collect();
        let win = match better {
            Better::Lower => nums.iter().map(|x| x.1).fold(f64::INFINITY, f64::min),
            Better::Higher => nums.iter().map(|x| x.1).fold(f64::NEG_INFINITY, f64::max),
        };
        let winners: Vec<String> = nums.iter().filter(|x| x.1 == win).map(|x| x.0.to_owned()).collect();
        if nums.len() < 2 || winners.len() == self.options.len() {
            return Vec::new();
        }
        winners
    }

    /// Cell words for option `o` on attribute `a`.
    #[must_use]
    pub fn cell_words(&self, o: &ComparisonOption, a: &ComparisonAttribute) -> String {
        let unit = |s: String| match &a.unit {
            Some(u) => format!("{s} {u}"),
            None => s,
        };
        match o.values.get(&a.key) {
            None | Some(ComparisonValue::Missing) => "\u{2014}".to_owned(),
            Some(ComparisonValue::Bool(true)) => "Yes".to_owned(),
            Some(ComparisonValue::Bool(false)) => "No".to_owned(),
            Some(ComparisonValue::Text(t)) => t.clone(),
            Some(ComparisonValue::Number(n)) => unit(match a.kind {
                AttributeType::Currency => format_money(*n, &self.currency),
                AttributeType::Percent => format_number(*n, NumberFormat::Percent, ""),
                _ => format_number(*n, NumberFormat::Number, ""),
            }),
        }
    }
}

/// A comparison table showing `props` (a value, or a closure).
pub fn comparison_table<M>(props: impl IntoValue<ComparisonTableProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let choose = move |id: String| {
            if let Some(f) = latest.now(|p| p.on_select.clone()) {
                let _ = f.call(id);
            }
        };
        let columns = move || {
            data.with(|p| {
                let mut cols: Vec<Column> = p.options.iter().map(|o| Column::Option(o.id.clone())).collect();
                let want = if p.loading {
                    p.expected_options.unwrap_or(3)
                } else {
                    p.expected_options.unwrap_or(0)
                };
                let mut k = 0_usize;
                while cols.len() < want {
                    cols.push(Column::Reserved(k));
                    k = k.saturating_add(1);
                }
                cols
            })
        };
        let header = div()
            .named("comparison-table-head")
            .role(Role::Row)
            .display(Display::Flex)
            .border_bottom(1.0)
            .border_color(move || c.get().border)
            .child(div().width(ATTR_W).flex_shrink(0.0).role(Role::Cell))
            .child(each(columns, Clone::clone, move |col| {
                let id = col.item_untracked();
                let option = move || {
                    let id = col.item();
                    data.with(|p| match &id {
                        Column::Option(id) => p.options.iter().find(|o| &o.id == id).cloned(),
                        Column::Reserved(_) => None,
                    })
                };
                let recommended = move || option().is_some_and(|o| o.recommended);
                match id {
                    Column::Reserved(_) => div()
                        .named("comparison-table-reserved")
                        .width(COL_W)
                        .flex_shrink(0.0)
                        .padding(12.0)
                        .child(block(c, Some(90.0), 14.0)),
                    Column::Option(_) => div()
                        .named("comparison-table-option")
                        .role(Role::ColumnHeader)
                        .width(COL_W)
                        .flex_shrink(0.0)
                        .padding(12.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .background(move || recommended().then(|| c.get().status.blue.bg))
                        .child(show(recommended, move || {
                            gui::text("Recommended")
                                .named("comparison-table-recommended")
                                .text_size(11.0)
                                .font_weight(500)
                                .text_color(move || c.get().status.blue.fg)
                        }))
                        .child(
                            text_bound(move || option().map(|o| o.name).unwrap_or_default())
                                .text_size(14.0)
                                .font_weight(600),
                        )
                        .child(
                            text_bound(move || option().and_then(|o| o.description).unwrap_or_default())
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                        ),
                }
            }));
        let rows = each(
            move || data.with(|p| p.attributes.clone()),
            |a: &ComparisonAttribute| a.key.clone(),
            move |row| {
                div()
                    .named("comparison-table-row")
                    .role(Role::Row)
                    .display(Display::Flex)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(
                        div()
                            .role(Role::RowHeader)
                            .aria_label(move || Some(row.with_item(|a| a.label.clone())))
                            .width(ATTR_W)
                            .flex_shrink(0.0)
                            .padding(12.0)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .child(
                                text_bound(move || row.with_item(|a| a.label.clone()))
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg_muted),
                            )
                            .child(
                                text_bound(move || row.with_item(|a| a.hint.clone().unwrap_or_default()))
                                    .text_size(11.0)
                                    .text_color(move || c.get().fg_subtle),
                            ),
                    )
                    .child(each(columns, Clone::clone, move |col| {
                        let cell = move || {
                            let col = col.item();
                            row.with_item(|a| {
                                data.with(|p| match &col {
                                    Column::Option(id) => p.options.iter().find(|o| &o.id == id).map(|o| {
                                        let best = p.best(&a.key).contains(id);
                                        let word = match a.better {
                                            Some(Better::Lower) => "Lowest",
                                            Some(Better::Higher) => "Highest",
                                            None => "",
                                        };
                                        let boolean = match o.values.get(&a.key) {
                                            Some(ComparisonValue::Bool(b)) => Some(*b),
                                            _ => None,
                                        };
                                        let recommended = o.recommended;
                                        (p.cell_words(o, a), best.then_some(word), boolean, recommended)
                                    }),
                                    Column::Reserved(_) => None,
                                })
                            })
                        };
                        div()
                            .named("comparison-table-cell")
                            .role(Role::Cell)
                            .aria_label(move || {
                                cell().map(|(w, best, _, _)| match best {
                                    Some(b) => format!("{w}, {b}"),
                                    None => w,
                                })
                            })
                            .width(COL_W)
                            .flex_shrink(0.0)
                            .padding(12.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .text_size(13.0)
                            .tabular_nums(true)
                            .background(move || cell().is_some_and(|x| x.3).then(|| c.get().status.blue.bg))
                            .child(dynamic_cell(c, cell))
                    }))
            },
        );
        let select_row = show(
            move || data.with(|p| p.on_select.is_some() && !p.options.is_empty()),
            move || {
                div()
                    .named("comparison-table-choose-row")
                    .role(Role::Row)
                    .display(Display::Flex)
                    .child(div().width(ATTR_W).flex_shrink(0.0).role(Role::Cell))
                    .child(each(
                        move || data.with(|p| p.options.iter().map(|o| o.id.clone()).collect::<Vec<_>>()),
                        Clone::clone,
                        move |col| {
                            let chosen = move || data.with(|p| p.selected_id.as_ref() == Some(&col.item()));
                            let locked = move || data.with(|p| p.selected_id.is_some()) && !chosen();
                            div()
                                .role(Role::Cell)
                                .width(COL_W)
                                .flex_shrink(0.0)
                                .padding(12.0)
                                .child(
                                    button(
                                        move || {
                                            if chosen() {
                                                ButtonVariant::Default
                                            } else {
                                                ButtonVariant::Outline
                                            }
                                        },
                                        ButtonSize::Sm,
                                    )
                                    .named("comparison-table-choose")
                                    .into_div()
                                    .width(pct(100.0))
                                    .aria_label(move || {
                                        let name = data.with(|p| {
                                            p.options.iter().find(|o| o.id == col.item()).map(|o| o.name.clone())
                                        });
                                        let verb = if chosen() {
                                            "Chosen".to_owned()
                                        } else {
                                            data.with(|p| p.select_label.clone().unwrap_or_else(|| "Choose".to_owned()))
                                        };
                                        Some(format!("{verb} {}", name.unwrap_or_default()))
                                    })
                                    .disabled(locked)
                                    .child(text_bound(move || {
                                        if chosen() {
                                            "Chosen".to_owned()
                                        } else {
                                            data.with(|p| p.select_label.clone().unwrap_or_else(|| "Choose".to_owned()))
                                        }
                                    }))
                                    .on_click(move |_| {
                                        if gui::untrack(|| data.with(|p| p.selected_id.is_none())) {
                                            choose(col.item_untracked());
                                        }
                                    }),
                                )
                        },
                    ))
            },
        );
        div()
            .named("comparison-table")
            // Still loading or streaming in (`aria-busy`).
            .aria_busy(move || data.with(|p| p.loading || p.streaming))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .text_color(move || c.get().fg)
            .child(show(
                move || data.with(|p| p.title.is_some()),
                move || {
                    title_text(c, "comparison-table-title", move || {
                        data.with(|p| p.title.clone().unwrap_or_default())
                    })
                },
            ))
            .child(
                div()
                    .named("comparison-table-scroll")
                    .role(Role::Region)
                    .aria_label(move || data.with(|p| p.title.clone().or_else(|| Some("Comparison".to_owned()))))
                    .focusable()
                    .overflow(Overflow::Scroll)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.lg)
                    .child(
                        div()
                            .named("comparison-table-grid")
                            .role(Role::Table)
                            .aria_label(move || data.with(|p| p.title.clone()))
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .child(header)
                            .child(rows)
                            .child(select_row),
                    ),
            )
            .child(show(
                move || data.with(|p| p.footer.is_some()),
                move || {
                    text_bound(move || data.with(|p| p.footer.clone().unwrap_or_default()))
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                },
            ))
    })
    .into_element()
}

/// The attribute column's width.
const ATTR_W: f32 = 168.0;
/// An option column's width.
const COL_W: f32 = 156.0;

/// A column: an option by id, or a slot reserved while options stream.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Column {
    Option(String),
    Reserved(usize),
}

/// A cell's look: the words, or a check or dash for booleans; the best mark beside it; a skeleton when reserved.
fn dynamic_cell(
    c: ChatcnHandle,
    cell: impl Fn() -> Option<(String, Option<&'static str>, Option<bool>, bool)> + Copy + 'static,
) -> Div {
    let kind = move || match cell() {
        None => 0_u8,
        Some((_, _, Some(true), _)) => 1,
        Some((_, _, Some(false), _)) => 2,
        Some(_) => 3,
    };
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .aria_hidden(true)
        .child(gui::component::dynamic_view(kind, move |k: &u8| match k {
            0 => block(c, Some(64.0), 12.0).into_element(),
            1 => icon(gui::Icon::Check)
                .size(15.0)
                .text_color(move || c.get().fg)
                .into_element(),
            2 => icon(gui::Icon::Minus)
                .size(15.0)
                .text_color(move || c.get().fg_subtle)
                .into_element(),
            _ => text_bound(move || cell().map(|x| x.0).unwrap_or_default()).into_element(),
        }))
        .child(show(
            move || cell().is_some_and(|x| x.1.is_some()),
            move || {
                div()
                    .named("comparison-table-best")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(3.0)
                    .padding_x(6.0)
                    .height(18.0)
                    .radius(999.0)
                    .background(move || c.get().status.green.bg)
                    .text_color(move || c.get().status.green.fg)
                    .text_size(11.0)
                    .font_weight(500)
                    .child(icon(gui::Icon::Check).size(11.0))
                    .child(text_bound(move || {
                        cell().and_then(|x| x.1).unwrap_or_default().to_owned()
                    }))
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn best_marks_the_winner_and_a_full_tie_marks_nothing() {
        let attrs = vec![
            ComparisonAttribute::new("price", "Price")
                .kind(AttributeType::Currency)
                .better(Some(Better::Lower)),
            ComparisonAttribute::new("same", "Same").better(Some(Better::Higher)),
        ];
        let p = ComparisonTableProps::new(
            vec![
                ComparisonOption::new("a", "A").value("price", 19.0).value("same", 1.0),
                ComparisonOption::new("b", "B").value("price", 25.0).value("same", 1.0),
            ],
            attrs,
        );
        assert_eq!(p.best("price"), vec!["a".to_owned()]);
        assert!(p.best("same").is_empty());
        assert!(p.mark_best(false).best("price").is_empty());
    }
}
