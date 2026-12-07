//! Variant picker: choose a colour and a size where availability is worked out per combination. An option is sold
//! out only when nothing that fits the other picks is in stock, so picking a colour strikes exactly the sizes gone
//! in that colour. A sold out combination can still be picked; the button then becomes a back in stock note.

use std::collections::BTreeMap;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Color, Computed, Div, Element, Icon, Role, Signal, div, icon, text_bound};
use primitives::{Keymap, Roving};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{
    ActionReply, Latest, OnePress, Pending, col, done_line, error_line, format_price, radio, rolling, row,
};
use crate::theme::{ChatcnHandle, use_chatcn};

/// The pick per group, keyed by the group's name.
pub type VariantSelection = BTreeMap<String, String>;

/// One option of a group.
#[derive(Clone, Debug, PartialEq)]
pub struct VariantOption {
    /// Its value.
    pub value: String,
    /// What it is called.
    pub label: String,
    /// A colour: the group becomes swatches.
    pub swatch: Option<Color>,
}

impl VariantOption {
    /// Option `value` called `label`.
    #[must_use]
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            swatch: None,
        }
    }

    setters!(swatch: Option<Color>);
}

/// A group of options: Color, Size.
#[derive(Clone, Debug, PartialEq)]
pub struct VariantGroup {
    /// Its name, which keys the selection.
    pub name: String,
    /// Its options.
    pub options: Vec<VariantOption>,
}

impl VariantGroup {
    /// Group `name` of `options`.
    #[must_use]
    pub fn new(name: impl Into<String>, options: Vec<VariantOption>) -> Self {
        Self {
            name: name.into(),
            options,
        }
    }
}

/// One buyable combination.
#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    /// The option per group.
    pub options: VariantSelection,
    /// How many are in stock.
    pub stock: u32,
    /// Its own price, when it differs.
    pub price: Option<f64>,
}

impl Variant {
    /// The combination `options` with `stock` in stock.
    #[must_use]
    pub fn new(options: VariantSelection, stock: u32) -> Self {
        Self {
            options,
            stock,
            price: None,
        }
    }

    setters!(price: Option<f64>);

    fn fits(&self, picks: &VariantSelection) -> bool {
        picks.iter().all(|(g, v)| self.options.get(g) == Some(v))
    }
}

/// Every string the picker writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct VariantPickerLabels {
    /// "Choose" (Choose size).
    pub choose: String,
    /// "Add to cart".
    pub add: String,
    /// "Adding".
    pub adding: String,
    /// "Added to cart".
    pub added: String,
    /// "Notify me when it is back".
    pub notify: String,
    /// "We'll tell you when it is back".
    pub notified: String,
    /// "sold out".
    pub sold_out: String,
    /// "left" (2 left).
    pub left: String,
    /// "In stock".
    pub in_stock: String,
    /// "Sold out in" (Sold out in Moss, 42).
    pub sold_out_in: String,
    /// "Couldn't do that. Try again."
    pub failed: String,
}

impl Default for VariantPickerLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            choose: s("Choose"),
            add: s("Add to cart"),
            adding: s("Adding"),
            added: s("Added to cart"),
            notify: s("Notify me when it is back"),
            notified: s("We'll tell you when it is back"),
            sold_out: s("sold out"),
            left: s("left"),
            in_stock: s("In stock"),
            sold_out_in: s("Sold out in"),
            failed: s("Couldn't do that. Try again."),
        }
    }
}

/// A variant picker.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VariantPickerProps {
    /// The groups.
    pub groups: Vec<VariantGroup>,
    /// Every buyable combination.
    pub variants: Vec<Variant>,
    /// The price when a variant has none.
    pub price: Option<f64>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// The picks, controlled.
    pub selection: Option<VariantSelection>,
    /// The picks to start with.
    pub default_selection: VariantSelection,
    /// A pick changed.
    pub on_selection_change: Option<Callback<VariantSelection>>,
    /// At or under this many, an option says how many are left. Default 3.
    pub low_stock_at: u32,
    /// Add: the picks and the reply.
    pub on_add: Option<Callback<(VariantSelection, ActionReply)>>,
    /// Notify for a sold out combination: the picks and the reply.
    pub on_notify: Option<Callback<(VariantSelection, ActionReply)>>,
    /// Locks every group.
    pub disabled: bool,
    /// Every string.
    pub labels: VariantPickerLabels,
}

impl Default for VariantPickerProps {
    fn default() -> Self {
        Self {
            groups: Vec::new(),
            variants: Vec::new(),
            price: None,
            currency: "USD".to_owned(),
            selection: None,
            default_selection: VariantSelection::new(),
            on_selection_change: None,
            low_stock_at: 3,
            on_add: None,
            on_notify: None,
            disabled: false,
            labels: VariantPickerLabels::default(),
        }
    }
}

impl VariantPickerProps {
    /// `groups` over `variants`.
    #[must_use]
    pub fn new(groups: Vec<VariantGroup>, variants: Vec<Variant>) -> Self {
        Self {
            groups,
            variants,
            ..Self::default()
        }
    }

    setters!(
        groups: Vec<VariantGroup>,
        variants: Vec<Variant>,
        price: Option<f64>,
        currency: String,
        selection: Option<VariantSelection>,
        default_selection: VariantSelection,
        low_stock_at: u32,
        disabled: bool,
        labels: VariantPickerLabels,
    );

    /// A pick calls `f` with every pick.
    #[must_use]
    pub fn on_selection_change(mut self, f: impl Fn(VariantSelection) + 'static) -> Self {
        self.on_selection_change = Some(Callback::new(f));
        self
    }

    /// Add calls `f` with the picks and the reply.
    #[must_use]
    pub fn on_add(mut self, f: impl Fn(VariantSelection, ActionReply) + 'static) -> Self {
        self.on_add = Some(Callback::new(move |(s, r)| f(s, r)));
        self
    }

    /// Notify calls `f` with the picks and the reply.
    #[must_use]
    pub fn on_notify(mut self, f: impl Fn(VariantSelection, ActionReply) + 'static) -> Self {
        self.on_notify = Some(Callback::new(move |(s, r)| f(s, r)));
        self
    }

    /// The picks of groups that exist, with options that exist.
    #[must_use]
    pub fn clean(&self, picks: &VariantSelection) -> VariantSelection {
        picks
            .iter()
            .filter(|(g, v)| {
                self.groups
                    .iter()
                    .any(|gr| gr.name == **g && gr.options.iter().any(|o| o.value == **v))
            })
            .map(|(g, v)| (g.clone(), v.clone()))
            .collect()
    }

    /// How many are in stock of `value` in `group`, given the other picks.
    #[must_use]
    pub fn stock_of(&self, picks: &VariantSelection, group: &str, value: &str) -> u32 {
        let mut want = picks.clone();
        want.insert(group.to_owned(), value.to_owned());
        self.variants
            .iter()
            .filter(|v| v.fits(&want))
            .map(|v| v.stock)
            .fold(0_u32, u32::saturating_add)
    }

    /// The first group without a pick.
    #[must_use]
    pub fn missing(&self, picks: &VariantSelection) -> Option<String> {
        self.groups
            .iter()
            .find(|g| !picks.contains_key(&g.name))
            .map(|g| g.name.clone())
    }

    /// The variant every group's pick names, once each group has one.
    #[must_use]
    pub fn exact(&self, picks: &VariantSelection) -> Option<Variant> {
        if self.missing(picks).is_some() {
            return None;
        }
        self.variants
            .iter()
            .find(|v| v.fits(picks) && v.options.len() == picks.len())
            .cloned()
    }

    /// The price of the picks: the exact variant's, or the base.
    #[must_use]
    pub fn price_of(&self, picks: &VariantSelection) -> Option<f64> {
        self.exact(picks).and_then(|v| v.price).or(self.price)
    }

    /// The stock line for the picks, said politely: "In stock", "2 left", "Sold out in Moss, 42".
    #[must_use]
    pub fn stock_words(&self, picks: &VariantSelection) -> String {
        let l = &self.labels;
        if self.missing(picks).is_some() {
            return String::new();
        }
        let stock = self.exact(picks).map_or(0, |v| v.stock);
        if stock == 0 {
            let names: Vec<String> = self
                .groups
                .iter()
                .filter_map(|g| {
                    let v = picks.get(&g.name)?;
                    g.options.iter().find(|o| o.value == *v).map(|o| o.label.clone())
                })
                .collect();
            format!("{} {}", l.sold_out_in, names.join(", "))
        } else if stock <= self.low_stock_at {
            format!("{stock} {}", l.left)
        } else {
            l.in_stock.clone()
        }
    }

    /// The groups' shape: names, option values and whether they are swatches.
    fn shape(&self) -> Vec<(String, Vec<String>, bool)> {
        self.groups
            .iter()
            .map(|g| {
                (
                    g.name.clone(),
                    g.options.iter().map(|o| o.value.clone()).collect(),
                    g.options.iter().any(|o| o.swatch.is_some()),
                )
            })
            .collect()
    }
}

#[derive(Clone, Copy)]
struct Picker {
    c: ChatcnHandle,
    data: Computed<VariantPickerProps>,
    latest: Latest<VariantPickerProps>,
    local: Signal<VariantSelection>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    /// What the last answered action was: an add (true) or a notify.
    added: Signal<bool>,
    press: OnePress,
}

impl Picker {
    fn picks(self) -> VariantSelection {
        let raw = self
            .data
            .with(|p| p.selection.clone())
            .unwrap_or_else(|| self.local.get());
        self.data.with(|p| p.clean(&raw))
    }

    fn others(self, group: &str) -> VariantSelection {
        let mut p = self.picks();
        p.remove(group);
        p
    }

    fn pick(self, group: &str, value: &str) {
        if self.latest.now(|p| p.disabled) {
            return;
        }
        let mut next = gui::untrack(|| self.picks());
        if next.get(group).map(String::as_str) == Some(value) {
            return;
        }
        next.insert(group.to_owned(), value.to_owned());
        if self.latest.now(|p| p.selection.is_none()) {
            self.local.set(next.clone());
        }
        if let Some(cb) = self.latest.now(|p| p.on_selection_change.clone()) {
            let _ = cb.call(next);
        }
    }

    /// 0 incomplete, 1 can add, 2 sold out (notify).
    fn mode(self) -> u8 {
        let picks = self.picks();
        self.data.with(|p| {
            if p.missing(&picks).is_some() {
                0
            } else if p.exact(&picks).is_some_and(|v| v.stock > 0) {
                1
            } else {
                2
            }
        })
    }

    fn act(self) {
        let mode = gui::untrack(|| self.mode());
        if mode == 0 || self.latest.now(|p| p.disabled) || matches!(self.pending.get_untracked(), Pending::Busy(_)) {
            return;
        }
        let cb = self.latest.now(|p| {
            if mode == 1 {
                p.on_add.clone()
            } else {
                p.on_notify.clone()
            }
        });
        let Some(cb) = cb else {
            return;
        };
        let picks = gui::untrack(|| self.picks());
        self.added.set(mode == 1);
        self.press.run(|| {
            let reply = ActionReply::start(self.pending, self.attempts);
            let _ = cb.call((picks, reply));
        });
    }
}

/// A variant picker showing `props` (a value, or a closure).
pub fn variant_picker<M>(props: impl IntoValue<VariantPickerProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let pending = Signal::new(Pending::Idle);
        let local = Signal::new(gui::untrack(|| data.with(|p| p.default_selection.clone())));
        let k = Picker {
            c,
            data,
            latest,
            local,
            pending,
            attempts: Signal::new(0),
            added: Signal::new(true),
            press: OnePress::new(move || pending.get()),
        };
        // A new pick is a new question: the last outcome goes.
        gui::watch(
            move || k.picks(),
            move |_: &VariantSelection, _| {
                if !matches!(pending.get_untracked(), Pending::Idle | Pending::Busy(_)) {
                    pending.set(Pending::Idle);
                }
            },
        );
        col(14.0)
            .named("variant-picker")
            .width(pct(100.0))
            .max_width(420.0)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(dynamic_view(
                move || data.with(VariantPickerProps::shape),
                move |shape: &Vec<(String, Vec<String>, bool)>| {
                    col(14.0)
                        .children(
                            shape
                                .iter()
                                .map(|(name, values, swatch)| group(k, name.clone(), values.clone(), *swatch)),
                        )
                        .into_element()
                },
            ))
            .child(footer(k))
    })
    .into_element()
}

/// One group: a fieldset whose legend names the current pick; radios with one tab stop.
fn group(k: Picker, name: String, values: Vec<String>, swatch: bool) -> Div {
    let Picker { c, data, .. } = k;
    let roving: Roving<String> = Roving::new(Keymap::RADIO_GROUP, primitives::use_direction(None));
    let n1 = name.clone();
    let label_of = move |g: &str, v: &str| {
        data.with(|p| {
            p.groups
                .iter()
                .find(|x| x.name == g)
                .and_then(|x| x.options.iter().find(|o| o.value == v))
                .map(|o| o.label.clone())
                .unwrap_or_default()
        })
    };
    let legend = move || {
        let chosen = k.picks().get(&n1).cloned();
        match chosen {
            Some(v) => format!("{}: {}", n1, label_of(&n1, &v)),
            None => n1.clone(),
        }
    };
    let l2 = legend.clone();
    let options = values.into_iter().map(move |value| {
        let (g1, g2, g3, g4) = (name.clone(), name.clone(), name.clone(), name.clone());
        let (v1, v2, v3, v4, v5) = (
            value.clone(),
            value.clone(),
            value.clone(),
            value.clone(),
            value.clone(),
        );
        let left = move || data.with(|p| p.stock_of(&k.others(&g1), &g1, &v1));
        let (left2, left3, left4) = (left.clone(), left.clone(), left.clone());
        let low_at = move || data.with(|p| p.low_stock_at);
        let on = move || k.picks().get(&g2).map(String::as_str) == Some(v2.as_str());
        let on2 = on.clone();
        let label = move || {
            let name = label_of(&g3, &v3);
            let n = left2();
            data.with(|p| {
                if n == 0 {
                    format!("{name}, {}", p.labels.sold_out)
                } else if n <= p.low_stock_at {
                    format!("{name}, {n} {}", p.labels.left)
                } else {
                    name
                }
            })
        };
        let sw = move || {
            data.with(|p| {
                p.groups
                    .iter()
                    .find(|x| x.name == g4)
                    .and_then(|x| x.options.iter().find(|o| o.value == v4))
                    .and_then(|o| o.swatch)
            })
        };
        let text_label = {
            let g = name.clone();
            let v = value;
            move || label_of(&g, &v)
        };
        let pick_group = name.clone();
        let d = radio(
            c,
            roving,
            v5,
            on,
            move || !data.with(|p| p.disabled),
            label,
            move |v: String| k.pick(&pick_group, &v),
        )
        .named("variant-picker-option")
        .position(Position::Relative)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center);
        if swatch {
            d.size(32.0)
                .radius(999.0)
                .border(2.0)
                .border_color(move || if on2() { c.get().fg } else { gui::Color::TRANSPARENT })
                .child(
                    div()
                        .size(24.0)
                        .radius(999.0)
                        .border(1.0)
                        .border_color(move || c.get().border_strong)
                        .background(move || sw().unwrap_or(gui::Color::TRANSPARENT))
                        .opacity(move || if left3() == 0 { 0.4 } else { 1.0 })
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .child(show(
                            move || left4() == 0,
                            || icon(Icon::Slash).size(16.0).aria_hidden(true),
                        )),
                )
                .child(show(
                    move || {
                        let n = left();
                        n > 0 && n <= low_at()
                    },
                    move || {
                        div()
                            .named("variant-picker-low-dot")
                            .aria_hidden(true)
                            .position(Position::Absolute)
                            .right(0.0)
                            .top(0.0)
                            .size(7.0)
                            .radius(999.0)
                            .border(1.0)
                            .border_color(move || c.get().card)
                            .background(move || c.get().status.amber.fg)
                    },
                ))
        } else {
            let on3 = on2;
            col(0.0)
                .child(
                    d.min_width(44.0)
                        .height(34.0)
                        .padding_x(10.0)
                        .radius(move || c.get().radius.md)
                        .border(1.0)
                        .border_color(move || if on3() { c.get().fg } else { c.get().border })
                        .text_color(move || if left3() == 0 { c.get().fg_subtle } else { c.get().fg })
                        .child(
                            text_bound(text_label)
                                .line_through(move || left4() == 0)
                                .tabular_nums(true),
                        ),
                )
                .child(
                    text_bound(move || {
                        let n = left();
                        if n > 0 && n <= low_at() {
                            data.with(|p| format!("{n} {}", p.labels.left))
                        } else {
                            String::new()
                        }
                    })
                    .aria_hidden(true)
                    .text_size(10.0)
                    .text_align(TextAlign::Center)
                    .text_color(move || c.get().status.amber.fg),
                )
        }
    });
    col(8.0)
        .named("variant-picker-group")
        .role(Role::RadioGroup)
        .aria_label(move || Some(l2()))
        .child(
            text_bound(legend)
                .named("variant-picker-legend")
                .aria_hidden(true)
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(row(8.0).flex_wrap(true).align_items(Align::Start).children(options))
}

fn footer(k: Picker) -> Div {
    let Picker { c, data, .. } = k;
    let busy = move || matches!(k.pending.get(), Pending::Busy(_));
    let done = move || matches!(k.pending.get(), Pending::Done(_));
    let words = move || {
        data.with(|p| {
            let l = &p.labels;
            if busy() {
                return l.adding.clone();
            }
            match k.mode() {
                0 => format!(
                    "{} {}",
                    l.choose,
                    p.missing(&k.picks()).unwrap_or_default().to_lowercase()
                ),
                1 => match p.price_of(&k.picks()) {
                    Some(pr) => format!("{} \u{b7} {}", l.add, format_price(pr, &p.currency)),
                    None => l.add.clone(),
                },
                _ => l.notify.clone(),
            }
        })
    };
    let w2 = words;
    col(8.0)
        .child(
            row(8.0)
                .justify_content(Justify::Between)
                .child(
                    div()
                        .named("variant-picker-price")
                        .aria_label(move || data.with(|p| p.price_of(&k.picks()).map(|v| format_price(v, &p.currency))))
                        .font_weight(600)
                        .text_size(18.0)
                        .child(rolling("variant-picker-price-digits", move || {
                            data.with(|p| {
                                p.price_of(&k.picks())
                                    .map(|v| format_price(v, &p.currency))
                                    .unwrap_or_default()
                            })
                        })),
                )
                .child(
                    div()
                        .named("variant-picker-stock")
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                        .text_size(12.0)
                        .text_color(move || {
                            let t = c.get();
                            match k.mode() {
                                2 => t.status.red.fg,
                                1 if data.with(|p| p.exact(&k.picks()).is_some_and(|v| v.stock <= p.low_stock_at)) => {
                                    t.status.amber.fg
                                }
                                _ => t.fg_muted,
                            }
                        })
                        .child(text_bound(move || data.with(|p| p.stock_words(&k.picks())))),
                ),
        )
        .child(
            button(
                move || {
                    if k.mode() == 2 {
                        ButtonVariant::Outline
                    } else {
                        ButtonVariant::Default
                    }
                },
                ButtonSize::Default,
            )
            .named("variant-picker-action")
            .disabled(move || k.mode() == 0 || data.with(|p| p.disabled) || busy())
            .aria_label(move || Some(w2()))
            .on_click(move |_| k.act())
            .child(dynamic_view(
                move || (k.mode(), busy()),
                |s: &(u8, bool)| match s {
                    (_, true) => shadcn::spinner().size(14.0).into_element(),
                    (2, _) => icon(glyphs::bell_ring()).size(14.0).into_element(),
                    _ => div().into_element(),
                },
            ))
            .child(text_bound(words))
            .into_div()
            .width(pct(100.0)),
        )
        .child(show(done, move || {
            done_line(c, "variant-picker-done", move || {
                data.with(|p| {
                    if k.added.get() {
                        p.labels.added.clone()
                    } else {
                        p.labels.notified.clone()
                    }
                })
            })
        }))
        .child(show(
            move || matches!(k.pending.get(), Pending::Failed(_)),
            move || {
                error_line(c, "variant-picker-error", move || match k.pending.get() {
                    Pending::Failed(m) if !m.is_empty() => m,
                    _ => data.with(|p| p.labels.failed.clone()),
                })
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(pairs: &[(&str, &str)]) -> VariantSelection {
        pairs.iter().map(|(g, v)| ((*g).to_owned(), (*v).to_owned())).collect()
    }

    fn shoe() -> VariantPickerProps {
        VariantPickerProps::new(
            vec![
                VariantGroup::new(
                    "Color",
                    vec![VariantOption::new("moss", "Moss"), VariantOption::new("tan", "Tan")],
                ),
                VariantGroup::new(
                    "Size",
                    vec![VariantOption::new("41", "41"), VariantOption::new("42", "42")],
                ),
            ],
            vec![
                Variant::new(sel(&[("Color", "moss"), ("Size", "41")]), 0),
                Variant::new(sel(&[("Color", "moss"), ("Size", "42")]), 2).price(Some(135.0)),
                Variant::new(sel(&[("Color", "tan"), ("Size", "41")]), 9),
            ],
        )
        .price(Some(131.0))
    }

    #[test]
    fn availability_is_worked_out_per_combination() {
        let p = shoe();
        let moss = sel(&[("Color", "moss")]);
        assert_eq!(p.stock_of(&moss, "Size", "41"), 0, "41 is gone in moss");
        assert_eq!(p.stock_of(&sel(&[]), "Size", "41"), 9, "but not in tan");
        assert_eq!(
            p.stock_of(&sel(&[("Color", "tan")]), "Size", "42"),
            0,
            "no tan 42 at all"
        );
        let full = sel(&[("Color", "moss"), ("Size", "42")]);
        assert_eq!(p.price_of(&full), Some(135.0));
        assert_eq!(p.stock_words(&full), "2 left");
        assert_eq!(
            p.stock_words(&sel(&[("Color", "moss"), ("Size", "41")])),
            "Sold out in Moss, 41"
        );
        assert_eq!(p.missing(&moss).as_deref(), Some("Size"));
    }
}
