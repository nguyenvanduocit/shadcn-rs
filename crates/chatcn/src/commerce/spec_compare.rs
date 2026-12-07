//! Spec compare: two to four products side by side in a real table. A row whose values differ gets a thin accent
//! rule at its start edge and full ink; a row every product shares is a step quieter. A numeric row with `better`
//! ticks its best value (a tie across every product marks nothing). Only differences folds the shared rows into one
//! line that says how many match and opens them again.

use std::collections::BTreeMap;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::text_bound;
use gui::value::IntoValue;
use gui::{Callback, Color, Computed, Div, Element, Icon, ImageSource, Role, Signal, Toggled, div, icon, image};
use shadcn::{ButtonSize, ButtonVariant, button, switch};

use super::parts::{Latest, Pic, block, col, fold_toggle, format_price, grouped, row, sr_text};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A product in the table.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CompareProduct {
    /// Its id, which keys the spec values.
    pub id: String,
    /// What it is.
    pub title: String,
    /// Its photo.
    pub image: Option<ImageSource>,
    /// The store.
    pub merchant: Option<String>,
    /// The price.
    pub price: f64,
    /// A lower price now.
    pub sale_price: Option<f64>,
}

impl CompareProduct {
    /// Product `id` called `title` at `price`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, price: f64) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            price,
            ..Self::default()
        }
    }

    setters!(image: Option<ImageSource>, merchant: Option<String>, sale_price: Option<f64>);

    fn now_price(&self) -> f64 {
        match self.sale_price {
            Some(s) if s < self.price => s,
            _ => self.price,
        }
    }
}

/// One value of a spec.
#[derive(Clone, Debug, PartialEq)]
pub enum SpecValue {
    /// Words.
    Text(String),
    /// A number, written with the spec's unit.
    Number(f64),
    /// Yes or no: a tick or a dash.
    Bool(bool),
}

/// Which way a number is better.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Better {
    /// More is better.
    Higher,
    /// Less is better.
    Lower,
}

/// One row: a spec and its value per product.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// Its id.
    pub id: String,
    /// What it is: "Weight".
    pub label: String,
    /// The value per product id; a product without one says Not listed.
    pub values: BTreeMap<String, SpecValue>,
    /// Which way a number is better.
    pub better: Option<Better>,
    /// The unit after a number: "g".
    pub unit: Option<String>,
}

impl Spec {
    /// Spec `id` called `label` with `values`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, values: BTreeMap<String, SpecValue>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            values,
            better: None,
            unit: None,
        }
    }

    setters!(better: Option<Better>, unit: Option<String>);

    /// Whether the products in `ids` do not all share one value (a missing value counts as its own).
    #[must_use]
    pub fn differs(&self, ids: &[String]) -> bool {
        let mut vals = ids.iter().map(|id| self.values.get(id));
        let Some(first) = vals.next() else {
            return false;
        };
        vals.any(|v| v != first)
    }

    /// The ids holding the best number, for a spec with `better`; none when every product ties or fewer than two
    /// have a number.
    #[must_use]
    pub fn best(&self, ids: &[String]) -> Vec<String> {
        let Some(better) = self.better else {
            return Vec::new();
        };
        let nums: Vec<(&String, f64)> = ids
            .iter()
            .filter_map(|id| match self.values.get(id) {
                Some(SpecValue::Number(n)) if n.is_finite() => Some((id, *n)),
                _ => None,
            })
            .collect();
        if nums.len() < 2 {
            return Vec::new();
        }
        let pick = |a: f64, b: f64| if better == Better::Higher { a.max(b) } else { a.min(b) };
        let Some(best) = nums.iter().map(|(_, n)| *n).reduce(pick) else {
            return Vec::new();
        };
        let winners: Vec<String> = nums
            .iter()
            .filter(|(_, n)| (*n - best).abs() < f64::EPSILON)
            .map(|(id, _)| (*id).clone())
            .collect();
        if winners.len() == ids.len() {
            Vec::new()
        } else {
            winners
        }
    }
}

/// Every string the table writes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SpecCompareLabels {
    /// "Compare" (the caption).
    pub caption: String,
    /// "Spec".
    pub spec: String,
    /// "Only differences".
    pub only_differences: String,
    /// "specs match" (4 specs match).
    pub match_words: String,
    /// "Hide matching specs".
    pub hide_matching: String,
    /// "Best".
    pub best: String,
    /// "Yes".
    pub yes: String,
    /// "No".
    pub no: String,
    /// "Not listed".
    pub not_listed: String,
    /// "Agent's pick".
    pub pick: String,
    /// "Choose".
    pub choose: String,
    /// "Chosen".
    pub chosen: String,
    /// "Add another product to compare".
    pub too_few: String,
}

impl Default for SpecCompareLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            caption: s("Compare"),
            spec: s("Spec"),
            only_differences: s("Only differences"),
            match_words: s("specs match"),
            hide_matching: s("Hide matching specs"),
            best: s("Best"),
            yes: s("Yes"),
            no: s("No"),
            not_listed: s("Not listed"),
            pick: s("Agent's pick"),
            choose: s("Choose"),
            chosen: s("Chosen"),
            too_few: s("Add another product to compare"),
        }
    }
}

/// A spec table.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpecCompareProps {
    /// Two to four products.
    pub products: Vec<CompareProduct>,
    /// The rows.
    pub specs: Vec<Spec>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// Fold shared rows, controlled.
    pub only_differences: Option<bool>,
    /// Fold shared rows to start with.
    pub default_only_differences: bool,
    /// The fold changed.
    pub on_only_differences_change: Option<Callback<bool>>,
    /// The agent's pick.
    pub recommended_id: Option<String>,
    /// Adds Choose under each column.
    pub on_choose: Option<Callback<String>>,
    /// The chosen product.
    pub chosen_id: Option<String>,
    /// Skeleton columns.
    pub loading: bool,
    /// Every string.
    pub labels: SpecCompareLabels,
}

impl Default for SpecCompareProps {
    fn default() -> Self {
        Self {
            products: Vec::new(),
            specs: Vec::new(),
            currency: "USD".to_owned(),
            only_differences: None,
            default_only_differences: false,
            on_only_differences_change: None,
            recommended_id: None,
            on_choose: None,
            chosen_id: None,
            loading: false,
            labels: SpecCompareLabels::default(),
        }
    }
}

impl SpecCompareProps {
    /// `products` compared on `specs`.
    #[must_use]
    pub fn new(products: Vec<CompareProduct>, specs: Vec<Spec>) -> Self {
        Self {
            products,
            specs,
            ..Self::default()
        }
    }

    setters!(
        products: Vec<CompareProduct>,
        specs: Vec<Spec>,
        currency: String,
        only_differences: Option<bool>,
        default_only_differences: bool,
        recommended_id: Option<String>,
        chosen_id: Option<String>,
        loading: bool,
        labels: SpecCompareLabels,
    );

    /// The fold calls `f` with its new state.
    #[must_use]
    pub fn on_only_differences_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_only_differences_change = Some(Callback::new(f));
        self
    }

    /// Choose calls `f` with the product id.
    #[must_use]
    pub fn on_choose(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_choose = Some(Callback::new(f));
        self
    }

    fn ids(&self) -> Vec<String> {
        self.products.iter().take(4).map(|p| p.id.clone()).collect()
    }

    /// A value as the cell writes it.
    #[must_use]
    pub fn cell_words(&self, spec: &Spec, id: &str) -> String {
        let l = &self.labels;
        match spec.values.get(id) {
            None => l.not_listed.clone(),
            Some(SpecValue::Text(t)) => t.clone(),
            Some(SpecValue::Bool(b)) => {
                if *b {
                    l.yes.clone()
                } else {
                    l.no.clone()
                }
            }
            Some(SpecValue::Number(n)) => match &spec.unit {
                Some(u) => format!("{} {u}", grouped(*n, 2, true)),
                None => grouped(*n, 2, true),
            },
        }
    }

    fn state(&self) -> u8 {
        if self.loading {
            2
        } else if self.products.len() < 2 {
            1
        } else {
            0
        }
    }
}

#[derive(Clone, Copy)]
struct Table {
    c: ChatcnHandle,
    data: Computed<SpecCompareProps>,
    latest: Latest<SpecCompareProps>,
    local: Signal<bool>,
    /// The folded rows opened again.
    unfolded: Signal<bool>,
}

impl Table {
    fn only(self) -> bool {
        self.data
            .with(|p| p.only_differences)
            .unwrap_or_else(|| self.local.get())
    }

    fn set_only(self, on: bool) {
        if self.latest.now(|p| p.only_differences.is_none()) {
            self.local.set(on);
        }
        self.unfolded.set(false);
        if let Some(cb) = self.latest.now(|p| p.on_only_differences_change.clone()) {
            let _ = cb.call(on);
        }
    }

    fn choose(self, id: &str) {
        if let Some(cb) = self.latest.now(|p| p.on_choose.clone()) {
            let _ = cb.call(id.to_owned());
        }
    }
}

/// A spec table showing `props` (a value, or a closure).
pub fn spec_compare<M>(props: impl IntoValue<SpecCompareProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let k = Table {
            c,
            data,
            latest,
            local: Signal::new(gui::untrack(|| data.with(|p| p.default_only_differences))),
            unfolded: Signal::new(false),
        };
        col(10.0)
            .named("spec-compare")
            .width(pct(100.0))
            .max_width(720.0)
            .padding(14.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(dynamic_view(
                move || data.with(SpecCompareProps::state),
                move |s: &u8| match s {
                    2 => row(12.0)
                        .named("spec-compare-loading")
                        .role(Role::Status)
                        .aria_label("Loading")
                        .align_items(Align::Start)
                        .children((0..3).map(move |_| {
                            col(8.0)
                                .flex_grow(1.0)
                                .child(block(c, None, 64.0))
                                .child(block(c, None, 12.0))
                                .child(block(c, None, 12.0))
                                .child(block(c, None, 12.0))
                        }))
                        .into_element(),
                    1 => row(8.0)
                        .named("spec-compare-too-few")
                        .role(Role::Status)
                        .text_color(move || c.get().fg_muted)
                        .child(icon(Icon::Info).size(14.0).aria_hidden(true))
                        .child(text_bound(move || data.with(|p| p.labels.too_few.clone())))
                        .into_element(),
                    _ => col(10.0).child(toolbar(k)).child(table(k)).into_element(),
                },
            ))
    })
    .into_element()
}

fn toolbar(k: Table) -> Div {
    let Table { c, data, .. } = k;
    row(8.0)
        .justify_content(Justify::End)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(
            switch()
                .small(true)
                .checked(move || k.only())
                .on_change(move |on: bool| k.set_only(on))
                .class(move |d| {
                    d.named("spec-compare-only")
                        .aria_label(move || Some(data.with(|p| p.labels.only_differences.clone())))
                }),
        )
        .child(text_bound(move || data.with(|p| p.labels.only_differences.clone())).aria_hidden(true))
}

/// The real table: a caption, a header row of products, a row per spec, and Choose under each column.
fn table(k: Table) -> impl IntoElement {
    let Table { c, data, .. } = k;
    // The table's shape is the products and specs it shows; values change through bindings below.
    let shape = move || {
        data.with(|p| {
            let ids = p.ids();
            let specs: Vec<(String, bool)> = p.specs.iter().map(|s| (s.id.clone(), s.differs(&ids))).collect();
            (ids, specs)
        })
    };
    dynamic_view(shape, move |(ids, specs): &(Vec<String>, Vec<(String, bool)>)| {
        let n = ids.len();
        let shared: Vec<String> = specs.iter().filter(|(_, d)| !*d).map(|(id, _)| id.clone()).collect();
        let shared_n = shared.len();
        let rows = specs.iter().map(|(sid, differs)| {
            let (sid, differs) = (sid.clone(), *differs);
            let visible = move || differs || !k.only() || k.unfolded.get();
            let ids = ids.clone();
            show(visible, move || spec_row(k, sid.clone(), ids.clone(), differs))
        });
        div()
            .named("spec-compare-table")
            .role(Role::Table)
            .aria_label(move || Some(data.with(|p| p.labels.caption.clone())))
            .overflow_x(Overflow::Scroll)
            .child(sr_text(move || data.with(|p| p.labels.caption.clone())).role(Role::Caption))
            .child(header(k, ids.clone()))
            .children(rows)
            .child(show(
                move || shared_n > 0 && k.only(),
                move || {
                    div().padding_y(8.0).padding_left(10.0).child(fold_toggle(
                        c,
                        "spec-compare-fold",
                        move || {
                            if k.unfolded.get() {
                                data.with(|p| p.labels.hide_matching.clone())
                            } else {
                                data.with(|p| format!("{shared_n} {}", p.labels.match_words))
                            }
                        },
                        move || k.unfolded.get(),
                        move || k.unfolded.update(|u| *u = !*u),
                    ))
                },
            ))
            .child(show(move || data.with(|p| p.on_choose.is_some()), {
                let ids = ids.clone();
                move || choose_row(k, ids.clone())
            }))
            .min_width(140.0 + 130.0 * f32::from(u8::try_from(n).unwrap_or(4)))
            .into_element()
    })
}

fn header(k: Table, ids: Vec<String>) -> Div {
    let Table { c, data, .. } = k;
    row(0.0)
        .role(Role::Row)
        .align_items(Align::End)
        .padding_bottom(8.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .role(Role::ColumnHeader)
                .width(140.0)
                .flex_shrink(0.0)
                .child(sr_text(move || data.with(|p| p.labels.spec.clone()))),
        )
        .children(ids.into_iter().map(move |id| {
            let product = {
                let id = id.clone();
                move || {
                    data.with(|p| p.products.iter().find(|x| x.id == id).cloned())
                        .unwrap_or_default()
                }
            };
            let (p1, p2, p3, p4) = (product.clone(), product.clone(), product.clone(), product);
            let picked = move || data.with(|p| p.recommended_id.as_deref() == Some(id.as_str()));
            let p_aria = picked.clone();
            col(4.0)
                .named("spec-compare-product")
                .role(Role::ColumnHeader)
                .aria_label(move || {
                    let x = p4();
                    Some(if p_aria() {
                        data.with(|p| format!("{}, {}", x.title, p.labels.pick))
                    } else {
                        x.title
                    })
                })
                .flex_grow(1.0)
                .flex_basis(0.0)
                .min_width(120.0)
                .padding_x(8.0)
                .child(
                    div()
                        .aria_hidden(true)
                        .size(56.0)
                        .radius(move || c.get().radius.md)
                        .overflow(Overflow::Hidden)
                        .background(move || c.get().fill)
                        .child(dynamic_view(
                            move || Pic(p1().image),
                            |pic: &Pic| match &pic.0 {
                                Some(src) => image(src.clone()).size(56.0).into_element(),
                                None => div().into_element(),
                            },
                        )),
                )
                .child(show(picked, move || {
                    row(4.0)
                        .named("spec-compare-pick")
                        .aria_hidden(true)
                        .text_size(11.0)
                        .font_weight(500)
                        .text_color(move || c.get().status.blue.fg)
                        .child(icon(Icon::Star).size(11.0))
                        .child(text_bound(move || data.with(|p| p.labels.pick.clone())))
                }))
                .child(
                    text_bound(move || p2().title)
                        .aria_hidden(true)
                        .font_weight(500)
                        .line_clamp(2),
                )
                .child(
                    text_bound(move || format_price(p3().now_price(), &data.with(|p| p.currency.clone())))
                        .aria_hidden(true)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_muted),
                )
        }))
}

fn spec_row(k: Table, sid: String, ids: Vec<String>, differs: bool) -> Div {
    let Table { c, data, .. } = k;
    let spec = move || data.with(|p| p.specs.iter().find(|s| s.id == sid).cloned());
    let s1 = spec.clone();
    let ink = move || if differs { c.get().fg } else { c.get().fg_muted };
    let all = ids.clone();
    row(0.0)
        .named(if differs {
            "spec-compare-row-differs"
        } else {
            "spec-compare-row-shared"
        })
        .role(Role::Row)
        .align_items(Align::Center)
        .min_height(36.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .role(Role::RowHeader)
                .width(140.0)
                .flex_shrink(0.0)
                .padding_left(10.0)
                .border_left(2.0)
                .border_color(move || if differs { c.get().accent } else { Color::TRANSPARENT })
                .text_color(ink)
                .font_weight(if differs { 500 } else { 400 })
                .child(text_bound(move || s1().map(|s| s.label).unwrap_or_default())),
        )
        .children(ids.iter().cloned().map(move |id| {
            let spec = spec.clone();
            let (sp1, sp2, sp3, sp4) = (spec.clone(), spec.clone(), spec.clone(), spec);
            let (id1, id2, id3, id4) = (id.clone(), id.clone(), id.clone(), id);
            let ids_all = all.clone();
            let best = move || sp1().is_some_and(|s| s.best(&ids_all).contains(&id1));
            let b2 = best.clone();
            let kind = move || match sp2().and_then(|s| s.values.get(&id2).cloned()) {
                Some(SpecValue::Bool(true)) => 1_u8,
                Some(SpecValue::Bool(false)) => 2,
                None => 3,
                _ => 0,
            };
            row(4.0)
                .named("spec-compare-cell")
                .role(Role::Cell)
                .aria_label(move || {
                    let words = sp3().map(|s| data.with(|p| p.cell_words(&s, &id3))).unwrap_or_default();
                    Some(if b2() {
                        data.with(|p| format!("{words}, {}", p.labels.best))
                    } else {
                        words
                    })
                })
                .flex_grow(1.0)
                .flex_basis(0.0)
                .min_width(120.0)
                .padding_x(8.0)
                .padding_y(6.0)
                .tabular_nums(true)
                .text_color(ink)
                .child(dynamic_view(kind, move |kd: &u8| match kd {
                    1 => icon(Icon::Check).size(14.0).aria_hidden(true).into_element(),
                    2 => icon(Icon::Minus).size(14.0).aria_hidden(true).into_element(),
                    3 => text_bound(move || data.with(|p| p.labels.not_listed.clone()))
                        .aria_hidden(true)
                        .italic(true)
                        .text_color(move || c.get().fg_subtle)
                        .into_element(),
                    _ => {
                        let sp = sp4.clone();
                        let id = id4.clone();
                        text_bound(move || sp().map(|s| data.with(|p| p.cell_words(&s, &id))).unwrap_or_default())
                            .aria_hidden(true)
                            .into_element()
                    }
                }))
                .child(show(best, move || {
                    row(2.0)
                        .named("spec-compare-best")
                        .aria_hidden(true)
                        .text_size(11.0)
                        .text_color(move || c.get().status.green.fg)
                        .child(icon(Icon::Check).size(11.0))
                        .child(text_bound(move || data.with(|p| p.labels.best.clone())))
                }))
        }))
}

fn choose_row(k: Table, ids: Vec<String>) -> Div {
    let Table { data, .. } = k;
    row(0.0)
        .role(Role::Row)
        .padding_top(10.0)
        .child(div().role(Role::Cell).width(140.0).flex_shrink(0.0))
        .children(ids.into_iter().map(move |id| {
            let (i1, i2, i3) = (id.clone(), id.clone(), id);
            let chosen = move || data.with(|p| p.chosen_id.as_deref() == Some(i1.as_str()));
            let c2 = chosen.clone();
            let c3 = chosen.clone();
            div()
                .role(Role::Cell)
                .flex_grow(1.0)
                .flex_basis(0.0)
                .min_width(120.0)
                .padding_x(8.0)
                .child(
                    button(
                        move || {
                            if c2() {
                                ButtonVariant::Default
                            } else {
                                ButtonVariant::Outline
                            }
                        },
                        ButtonSize::Sm,
                    )
                    .named("spec-compare-choose")
                    .aria_label(move || {
                        Some(data.with(|p| {
                            let title = p
                                .products
                                .iter()
                                .find(|x| x.id == i2)
                                .map(|x| x.title.clone())
                                .unwrap_or_default();
                            format!("{} {title}", p.labels.choose)
                        }))
                    })
                    .on_click(move |_| k.choose(&i3))
                    .child(text_bound(move || {
                        data.with(|p| {
                            if c3() {
                                p.labels.chosen.clone()
                            } else {
                                p.labels.choose.clone()
                            }
                        })
                    }))
                    .into_div()
                    .aria_pressed(move || Some(if chosen() { Toggled::True } else { Toggled::False }))
                    .width(pct(100.0)),
                )
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(better: Option<Better>, vals: &[(&str, f64)]) -> Spec {
        Spec::new(
            "wt",
            "Weight",
            vals.iter()
                .map(|(k, v)| ((*k).to_owned(), SpecValue::Number(*v)))
                .collect(),
        )
        .better(better)
    }

    #[test]
    fn the_best_value_is_ticked_unless_every_product_ties() {
        let ids = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
        let s = spec(Some(Better::Lower), &[("a", 840.0), ("b", 690.0), ("c", 690.0)]);
        assert_eq!(s.best(&ids), vec!["b".to_owned(), "c".to_owned()]);
        let tie = spec(Some(Better::Lower), &[("a", 1.0), ("b", 1.0), ("c", 1.0)]);
        assert!(tie.best(&ids).is_empty());
        assert!(!tie.differs(&ids));
        let missing = spec(None, &[("a", 1.0), ("b", 1.0)]);
        assert!(missing.differs(&ids), "a missing value differs");
        assert!(spec(None, &[("a", 1.0), ("b", 2.0), ("c", 3.0)]).best(&ids).is_empty());
    }
}
