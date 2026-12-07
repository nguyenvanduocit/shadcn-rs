//! Shopping list: items grouped by section in the order they first appear; what the agent added or changed carries a
//! thin rail (and says so in words), a swap explains itself under the item, a tick draws a strike across the name.
//! The header counts what is done with a small meter; the footer names the stores and buys what is left in one go,
//! the estimate rolling as you tick. Controlled when `on_items_change` is set, otherwise it keeps its own copy.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Callback, Computed, Div, Element, Icon, NamedKey, Role, Signal, TextField, div, icon, text_bound, text_input,
};
use shadcn::{ButtonSize, ButtonVariant, CheckedState, button, checkbox};

use super::parts::{
    ActionReply, Answer, Latest, OnePress, Pending, col, done_line, error_line, fnum, format_price, loading, meter,
    rise, rolling, row, windowed,
};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One item.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ShoppingItem {
    /// Its id.
    pub id: String,
    /// What it is.
    pub title: String,
    /// How much: "2 × 400 g".
    pub amount: Option<String>,
    /// Its estimated price.
    pub price: Option<f64>,
    /// Where to buy it.
    pub store: Option<String>,
    /// Its aisle or section.
    pub section: Option<String>,
    /// Got.
    pub checked: bool,
    /// Added or changed by the agent since you last looked.
    pub fresh: bool,
    /// Why it was swapped.
    pub note: Option<String>,
}

impl ShoppingItem {
    /// `title` as `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            ..Self::default()
        }
    }

    setters!(
        amount: Option<String>,
        price: Option<f64>,
        store: Option<String>,
        section: Option<String>,
        checked: bool,
        fresh: bool,
        note: Option<String>,
    );
}

/// Every string the list writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ShoppingListLabels {
    /// "Shopping list".
    pub title: String,
    /// "Got".
    pub got: String,
    /// "Remove".
    pub remove: String,
    /// "Added by the agent".
    pub fresh: String,
    /// "of" (… 3 of 8 done).
    pub of: String,
    /// "done".
    pub done: String,
    /// "Other".
    pub other: String,
    /// "Add an item".
    pub add: String,
    /// "Buy what's left".
    pub buy: String,
    /// "Ordering…".
    pub ordering: String,
    /// "Ordered".
    pub ordered: String,
    /// "Estimate".
    pub estimate: String,
    /// "From".
    pub from: String,
    /// "Nothing on the list yet".
    pub empty: String,
    /// "All done".
    pub all_done: String,
}

impl Default for ShoppingListLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            title: s("Shopping list"),
            got: s("Got"),
            remove: s("Remove"),
            fresh: s("Added by the agent"),
            of: s("of"),
            done: s("done"),
            other: s("Other"),
            add: s("Add an item"),
            buy: s("Buy what's left"),
            ordering: s("Ordering…"),
            ordered: s("Ordered"),
            estimate: s("Estimate"),
            from: s("From"),
            empty: s("Nothing on the list yet"),
            all_done: s("All done"),
        }
    }
}

/// A shopping list.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ShoppingListProps {
    /// The items.
    pub items: Vec<ShoppingItem>,
    /// The items changed; when set, `items` controls the list.
    pub on_items_change: Option<Callback<Vec<ShoppingItem>>>,
    /// The title; default "Shopping list".
    pub title: Option<String>,
    /// Add a typed item: answer with the new item (none to drop it).
    pub on_add: Option<Callback<(String, Answer<ShoppingItem>)>>,
    /// Buy what is left.
    pub on_buy: Option<Callback<(Vec<ShoppingItem>, ActionReply)>>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// A skeleton.
    pub loading: bool,
    /// Locks the list.
    pub disabled: bool,
    /// Every string.
    pub labels: ShoppingListLabels,
}

impl Default for ShoppingListProps {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            on_items_change: None,
            title: None,
            on_add: None,
            on_buy: None,
            currency: "USD".to_owned(),
            loading: false,
            disabled: false,
            labels: ShoppingListLabels::default(),
        }
    }
}

impl ShoppingListProps {
    /// A list of `items`.
    #[must_use]
    pub fn new(items: Vec<ShoppingItem>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }

    setters!(
        items: Vec<ShoppingItem>,
        title: Option<String>,
        currency: String,
        loading: bool,
        disabled: bool,
        labels: ShoppingListLabels,
    );

    /// Changes call `f` with the new items; the list is then controlled.
    #[must_use]
    pub fn on_items_change(mut self, f: impl Fn(Vec<ShoppingItem>) + 'static) -> Self {
        self.on_items_change = Some(Callback::new(f));
        self
    }

    /// Adding calls `f` with the typed title and the answer.
    #[must_use]
    pub fn on_add(mut self, f: impl Fn(String, Answer<ShoppingItem>) + 'static) -> Self {
        self.on_add = Some(Callback::new(move |(t, a)| f(t, a)));
        self
    }

    /// Buy calls `f` with what is left and the reply.
    #[must_use]
    pub fn on_buy(mut self, f: impl Fn(Vec<ShoppingItem>, ActionReply) + 'static) -> Self {
        self.on_buy = Some(Callback::new(move |(i, r)| f(i, r)));
        self
    }
}

/// The sections in the order they first appear, each with its items.
#[must_use]
pub fn sections(items: &[ShoppingItem], other: &str) -> Vec<(String, Vec<ShoppingItem>)> {
    let mut out: Vec<(String, Vec<ShoppingItem>)> = Vec::new();
    for item in items {
        let name = item.section.clone().unwrap_or_else(|| other.to_owned());
        match out.iter_mut().find(|(s, _)| *s == name) {
            Some((_, list)) => list.push(item.clone()),
            None => out.push((name, vec![item.clone()])),
        }
    }
    out
}

/// What is left, its estimate, and the stores it comes from, in order.
#[must_use]
pub fn left(items: &[ShoppingItem]) -> (Vec<ShoppingItem>, f64, Vec<String>) {
    let rest: Vec<ShoppingItem> = items.iter().filter(|i| !i.checked).cloned().collect();
    let estimate = rest.iter().filter_map(|i| i.price).sum();
    let mut stores: Vec<String> = Vec::new();
    for s in rest.iter().filter_map(|i| i.store.clone()) {
        if !stores.contains(&s) {
            stores.push(s);
        }
    }
    (rest, estimate, stores)
}

/// A row of the list: a section's heading or an item.
#[derive(Clone, Debug, PartialEq, Default)]
enum ListRow {
    #[default]
    None,
    Section(String),
    Item(ShoppingItem),
}

#[derive(Clone, Copy)]
struct List {
    c: ChatcnHandle,
    data: Computed<ShoppingListProps>,
    latest: Latest<ShoppingListProps>,
    local: Signal<Vec<ShoppingItem>>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    press: OnePress,
    add: Signal<Pending>,
    add_attempts: Signal<u64>,
    added: Signal<Option<ShoppingItem>>,
    field: TextField,
}

impl List {
    fn items(self) -> Vec<ShoppingItem> {
        if self.data.with(|p| p.on_items_change.is_some()) {
            self.data.with(|p| p.items.clone())
        } else {
            self.local.get()
        }
    }

    fn commit(self, next: Vec<ShoppingItem>) {
        if self.latest.now(|p| p.on_items_change.is_none()) {
            self.local.set(next.clone());
        }
        if let Some(cb) = self.latest.now(|p| p.on_items_change.clone()) {
            let _ = cb.call(next);
        }
    }

    fn edit(self, f: impl FnOnce(&mut Vec<ShoppingItem>)) {
        if self.latest.now(|p| p.disabled) {
            return;
        }
        let mut next = gui::untrack(|| self.items());
        f(&mut next);
        self.commit(next);
    }

    fn toggle(self, id: &str, on: bool) {
        self.edit(|v| {
            if let Some(i) = v.iter_mut().find(|i| i.id == id) {
                i.checked = on;
                i.fresh = false;
            }
        });
    }

    fn remove(self, id: &str) {
        self.edit(|v| v.retain(|i| i.id != id));
    }

    fn add_typed(self) {
        let title = self.field.edit.with_untracked(|e| e.text().trim().to_owned());
        if title.is_empty() || self.latest.now(|p| p.disabled) || matches!(self.add.get_untracked(), Pending::Busy(_)) {
            return;
        }
        match self.latest.now(|p| p.on_add.clone()) {
            Some(cb) => {
                let answer = Answer::start(self.add, self.add_attempts, self.added);
                let _ = cb.call((title, answer));
            }
            None => {
                let n = gui::untrack(|| self.items().len());
                self.field.set_text("");
                self.edit(|v| v.push(ShoppingItem::new(format!("added-{n}-{title}"), title)));
            }
        }
    }

    fn buy(self) {
        if self.latest.now(|p| p.disabled) || matches!(self.pending.get_untracked(), Pending::Busy(_)) {
            return;
        }
        let Some(cb) = self.latest.now(|p| p.on_buy.clone()) else {
            return;
        };
        let rest = gui::untrack(|| left(&self.items()).0);
        if rest.is_empty() {
            return;
        }
        self.press.run(|| {
            let reply = ActionReply::start(self.pending, self.attempts);
            let _ = cb.call((rest, reply));
        });
    }
}

/// A shopping list showing `props` (a value, or a closure).
pub fn shopping_list<M>(props: impl IntoValue<ShoppingListProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let pending = Signal::new(Pending::Idle);
        let k = List {
            c,
            data,
            latest,
            local: Signal::new(gui::untrack(|| data.with(|p| p.items.clone()))),
            pending,
            attempts: Signal::new(0),
            press: OnePress::new(move || pending.get()),
            add: Signal::new(Pending::Idle),
            add_attempts: Signal::new(0),
            added: Signal::new(None),
            field: TextField::new(""),
        };
        // The app answered an add with the item: it joins the list and the field empties.
        gui::watch(
            move || k.add.get(),
            move |s: &Pending, _| {
                if matches!(s, Pending::Done(_)) {
                    k.field.set_text("");
                    if let Some(item) = k.added.get_untracked() {
                        k.added.set(None);
                        k.edit(|v| v.push(item));
                    }
                }
            },
        );
        col(12.0)
            .named("shopping-list")
            .role(Role::Region)
            .aria_label(move || Some(data.with(|p| p.title.clone().unwrap_or_else(|| p.labels.title.clone()))))
            .width(pct(100.0))
            .max_width(420.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(header(k))
            .child(gui::component::dynamic_view(
                move || data.with(|p| p.loading),
                move |l: &bool| {
                    if *l {
                        loading(
                            c,
                            "shopping-list-loading",
                            &[(None, 20.0), (None, 20.0), (None, 20.0), (None, 32.0)],
                        )
                        .into_element()
                    } else {
                        col(10.0)
                            .child(rows(k))
                            .child(add_field(k))
                            .child(footer(k))
                            .into_element()
                    }
                },
            ))
    })
    .into_element()
}

fn header(k: List) -> Div {
    let List { c, data, .. } = k;
    let counts = move || {
        let items = k.items();
        (items.iter().filter(|i| i.checked).count(), items.len())
    };
    col(6.0)
        .child(
            row(8.0)
                .justify_content(Justify::Between)
                .child(
                    text_bound(move || data.with(|p| p.title.clone().unwrap_or_else(|| p.labels.title.clone())))
                        .role(Role::Heading)
                        .aria_level(3_usize)
                        .font_weight(600),
                )
                .child(
                    text_bound(move || {
                        let (done, all) = counts();
                        data.with(|p| format!("{done} {} {all} {}", p.labels.of, p.labels.done))
                    })
                    .named("shopping-list-count")
                    .role(Role::Status)
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_muted),
                ),
        )
        .child(meter(
            c,
            "shopping-list-meter",
            move || {
                let (done, all) = counts();
                if all == 0 { 0.0 } else { fnum(done) / fnum(all) }
            },
            move || c.get().status.green.fg,
        ))
}

fn rows(k: List) -> Div {
    let List { c, data, .. } = k;
    let flat = Computed::new(move || {
        let other = data.with(|p| p.labels.other.clone());
        let groups = sections(&k.items(), &other);
        let one = groups.len() <= 1;
        let mut out = Vec::new();
        for (name, items) in groups {
            if !one {
                out.push(ListRow::Section(name));
            }
            out.extend(items.into_iter().map(ListRow::Item));
        }
        out
    });
    col(0.0)
        .child(show(
            move || flat.with(Vec::is_empty),
            move || {
                text_bound(move || data.with(|p| p.labels.empty.clone()))
                    .named("shopping-list-empty")
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(windowed(
            36.0,
            420.0,
            flat,
            |r: &ListRow| match r {
                ListRow::Section(s) => format!("section:{s}"),
                ListRow::Item(i) => i.id.clone(),
                ListRow::None => String::new(),
            },
            move |r| list_row(k, r),
        ))
}

fn list_row(k: List, r: Computed<ListRow>) -> Div {
    let List { c, data, .. } = k;
    let item = move || match r.get() {
        ListRow::Item(i) => i,
        _ => ShoppingItem::default(),
    };
    let section = move || matches!(r.get(), ListRow::Section(_));
    let id = move || item().id;
    let checked = move || item().checked;
    // The strike draws across the name from start to end (200 ms); under reduced motion it is there at once.
    let strike = move || {
        let s = div()
            .aria_hidden(true)
            .position(Position::Absolute)
            .left(0.0)
            .top(pct(50.0))
            .height(1.0)
            .background(move || c.get().fg_muted)
            .width(move || if checked() { pct(100.0) } else { pct(0.0) });
        if motion::reduced() {
            s
        } else {
            s.transition(Properties::WIDTH)
                .duration_ms(200.0)
                .ease(motion::EASE_OUT)
        }
    };
    let view = gui::component::dynamic_view(section, move |is_section: &bool| {
        if *is_section {
            return text_bound(move || match r.get() {
                ListRow::Section(s) => s,
                _ => String::new(),
            })
            .named("shopping-list-section")
            .role(Role::Heading)
            .aria_level(4_usize)
            .padding_top(8.0)
            .text_size(11.0)
            .font_weight(500)
            .text_color(move || c.get().fg_muted)
            .into_element();
        }
        row(10.0)
            .named("shopping-list-item")
            .position(Position::Relative)
            .align_items(Align::Start)
            .padding_y(5.0)
            .padding_left(8.0)
            .child(show(
                move || item().fresh,
                move || {
                    div()
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(4.0)
                        .bottom(4.0)
                        .width(2.0)
                        .radius(999.0)
                        .background(move || c.get().accent)
                },
            ))
            .child(
                checkbox()
                    .checked(move || {
                        if checked() {
                            CheckedState::Checked
                        } else {
                            CheckedState::Unchecked
                        }
                    })
                    .disabled(move || data.with(|p| p.disabled))
                    .on_change(move |on: bool| k.toggle(&gui::untrack(id), on))
                    .class(move |d| {
                        d.named("shopping-list-item-box").aria_label(move || {
                            let i = item();
                            Some(data.with(|p| {
                                if i.fresh {
                                    format!("{} {}, {}", p.labels.got, i.title, p.labels.fresh)
                                } else {
                                    format!("{} {}", p.labels.got, i.title)
                                }
                            }))
                        })
                    }),
            )
            .child(
                col(1.0)
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .child(
                        row(6.0)
                            .child(
                                div()
                                    .position(Position::Relative)
                                    .child(
                                        text_bound(move || item().title)
                                            .text_color(move || if checked() { c.get().fg_muted } else { c.get().fg }),
                                    )
                                    .child(strike()),
                            )
                            .child(
                                text_bound(move || item().amount.unwrap_or_default())
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle),
                            ),
                    )
                    .child(show(
                        move || item().note.is_some(),
                        move || {
                            text_bound(move || item().note.unwrap_or_default())
                                .named("shopping-list-note")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted)
                        },
                    )),
            )
            .child(
                text_bound(move || {
                    data.with(|p| item().price.map(|v| format_price(v, &p.currency)).unwrap_or_default())
                })
                .tabular_nums(true)
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
            )
            .child(
                button(ButtonVariant::Ghost, ButtonSize::IconXs)
                    .named("shopping-list-remove")
                    .aria_label(move || Some(data.with(|p| format!("{} {}", p.labels.remove, item().title))))
                    .disabled(move || data.with(|p| p.disabled))
                    .on_click(move |_| k.remove(&gui::untrack(id)))
                    .child(icon(Icon::X).size(12.0))
                    .into_div(),
            )
            .into_element()
    });
    div().child(view)
}

fn add_field(k: List) -> impl IntoElement {
    let List { c, data, field, .. } = k;
    show(
        move || data.with(|p| p.on_add.is_some()),
        move || {
            col(4.0)
                .child(
                    row(6.0)
                        .height(32.0)
                        .padding_x(8.0)
                        .radius(move || c.get().radius.md)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .child(icon(Icon::Plus).size(14.0).aria_hidden(true))
                        .child(
                            text_input(&field)
                                .named("shopping-list-add")
                                .aria_label(move || Some(data.with(|p| p.labels.add.clone())))
                                .placeholder(move || data.with(|p| p.labels.add.clone()))
                                .placeholder_color(move || Some(c.get().fg_subtle))
                                .disabled(move || data.with(|p| p.disabled))
                                .flex_grow(1.0)
                                .text_size(13.0)
                                .on_key_down(move |ev| {
                                    if ev.is(NamedKey::Enter) && field.edit.with_untracked(|e| e.preedit().is_none()) {
                                        k.add_typed();
                                        true
                                    } else {
                                        false
                                    }
                                }),
                        )
                        .child(show(
                            move || matches!(k.add.get(), Pending::Busy(_)),
                            || shadcn::spinner().size(13.0),
                        )),
                )
                .child(show(
                    move || matches!(k.add.get(), Pending::Failed(_)),
                    move || {
                        error_line(c, "shopping-list-add-error", move || match k.add.get() {
                            Pending::Failed(m) => m,
                            _ => String::new(),
                        })
                    },
                ))
        },
    )
}

fn footer(k: List) -> Div {
    let List { c, data, .. } = k;
    let rest = move || left(&k.items());
    let busy = move || matches!(k.pending.get(), Pending::Busy(_));
    col(8.0)
        .child(
            row(8.0)
                .justify_content(Justify::Between)
                .align_items(Align::Baseline)
                .child(
                    text_bound(move || {
                        let (_, _, stores) = rest();
                        if stores.is_empty() {
                            String::new()
                        } else {
                            data.with(|p| format!("{} {}", p.labels.from, stores.join(", ")))
                        }
                    })
                    .named("shopping-list-stores")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
                )
                .child(
                    row(6.0)
                        .align_items(Align::Baseline)
                        .aria_label(move || {
                            Some(
                                data.with(|p| format!("{} {}", p.labels.estimate, format_price(rest().1, &p.currency))),
                            )
                        })
                        .child(
                            text_bound(move || data.with(|p| p.labels.estimate.clone()))
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                        )
                        .child(
                            rolling("shopping-list-estimate", move || {
                                data.with(|p| format_price(rest().1, &p.currency))
                            })
                            .font_weight(600),
                        ),
                ),
        )
        .child(show(
            move || data.with(|p| p.on_buy.is_some()),
            move || {
                button(ButtonVariant::Default, ButtonSize::Default)
                    .named("shopping-list-buy")
                    .disabled(move || busy() || data.with(|p| p.disabled) || rest().0.is_empty())
                    .on_click(move |_| k.buy())
                    .child(show(busy, || shadcn::spinner().size(14.0)))
                    .child(text_bound(move || {
                        data.with(|p| {
                            if busy() {
                                p.labels.ordering.clone()
                            } else if rest().0.is_empty() {
                                p.labels.all_done.clone()
                            } else {
                                p.labels.buy.clone()
                            }
                        })
                    }))
                    .into_div()
                    .width(pct(100.0))
            },
        ))
        .child(show(
            move || matches!(k.pending.get(), Pending::Done(_)),
            move || {
                done_line(c, "shopping-list-ordered", move || {
                    data.with(|p| p.labels.ordered.clone())
                })
            },
        ))
        .child(show(
            move || matches!(k.pending.get(), Pending::Failed(_)),
            move || {
                error_line(c, "shopping-list-error", move || match k.pending.get() {
                    Pending::Failed(m) => m,
                    _ => String::new(),
                })
            },
        ))
        .animation(rise())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_keep_first_appearance_and_left_sums_the_unticked() {
        let items = vec![
            ShoppingItem::new("a", "Leeks")
                .section(Some("Veg".into()))
                .price(Some(1.2))
                .store(Some("Grocer".into())),
            ShoppingItem::new("b", "Feta")
                .section(Some("Dairy".into()))
                .price(Some(2.5))
                .checked(true),
            ShoppingItem::new("c", "Lemons")
                .section(Some("Veg".into()))
                .price(Some(0.8))
                .store(Some("Market".into())),
        ];
        let s = sections(&items, "Other");
        assert_eq!(
            s.iter().map(|(n, v)| (n.as_str(), v.len())).collect::<Vec<_>>(),
            vec![("Veg", 2), ("Dairy", 1)]
        );
        let (rest, est, stores) = left(&items);
        assert_eq!(rest.len(), 2);
        assert!((est - 2.0).abs() < 1e-9);
        assert_eq!(stores, vec!["Grocer".to_owned(), "Market".to_owned()]);
    }
}
