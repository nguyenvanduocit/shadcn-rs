//! The data page: a table over 100,000 customers, sorted by any column,
//! filtered by a search, its rows windowed; a click on a row opens a dialog
//! with that customer.

use std::rc::Rc;

use gui::component::show;
use gui::list::{Columns, ListState, Width};
use gui::prelude::*;
use gui::{Computed, Element, ElementKey, Signal, TextField, div, text, text_bound};
use shadcn::{
    BadgeVariant, ButtonSize, ButtonVariant, badge, button, dialog, input, table_cell, table_head, table_header,
    table_row_on, table_virtual, theme,
};

use super::frame;

/// How many customers the table holds.
pub const ROWS: u32 = 100_000;

/// A row's height, the window's estimate.
const ROW_H: f32 = 37.0;

const FIRST: [&str; 16] = [
    "Olivia", "Liam", "Emma", "Noah", "Ava", "Elijah", "Sophia", "James", "Mia", "Lucas", "Amelia", "Mateo", "Harper",
    "Ethan", "Evelyn", "Kai",
];
const LAST: [&str; 16] = [
    "Smith", "Nguyen", "Garcia", "Kim", "Martin", "Lee", "Brown", "Tanaka", "Silva", "Novak", "Cohen", "Patel",
    "Rossi", "Dubois", "Moreau", "Ivanova",
];

/// A customer's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Active,
    Pending,
    Paused,
}

impl Status {
    const ALL: [Self; 3] = [Self::Active, Self::Pending, Self::Paused];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Pending => "Pending",
            Self::Paused => "Paused",
        }
    }

    const fn variant(self) -> BadgeVariant {
        match self {
            Self::Active => BadgeVariant::Default,
            Self::Pending => BadgeVariant::Secondary,
            Self::Paused => BadgeVariant::Outline,
        }
    }
}

/// One customer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Customer {
    pub id: u32,
    pub name: String,
    pub email: String,
    /// What they spent, in cents.
    pub spent: u64,
    pub status: Status,
    /// Name and email in lower case, what the filter matches.
    search: String,
}

/// The `i`-th of a fixed pseudo-random sequence (a 64-bit LCG step and
/// a xorshift of it): the same table on every run.
fn mix(i: u32) -> u64 {
    let x = u64::from(i)
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    x ^ (x >> 29)
}

fn pick<T: Copy>(of: &[T], n: u64) -> Option<T> {
    let len = u64::try_from(of.len()).ok()?;
    of.get(usize::try_from(n.checked_rem(len)?).ok()?).copied()
}

/// The customer with id `id`.
pub fn customer(id: u32) -> Customer {
    let r = mix(id);
    let first = pick(&FIRST, r).unwrap_or("Ada");
    let last = pick(&LAST, r >> 8).unwrap_or("Lovelace");
    let status = pick(&Status::ALL, r >> 16).unwrap_or(Status::Active);
    let spent = (r >> 24).checked_rem(1_000_000).unwrap_or(0);
    let name = format!("{first} {last}");
    let email = format!("{}.{}{id}@example.com", first.to_lowercase(), last.to_lowercase());
    let search = format!("{} {}", name.to_lowercase(), email);
    Customer {
        id,
        name,
        email,
        spent,
        status,
        search,
    }
}

/// `$1,234.56` for `cents`.
pub fn money(cents: u64) -> String {
    let dollars = cents.checked_div(100).unwrap_or(0);
    let rest = cents.checked_rem(100).unwrap_or(0);
    let digits = dollars.to_string();
    let mut grouped = String::new();
    let n = digits.len();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && n.saturating_sub(i).checked_rem(3) == Some(0) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("${grouped}.{rest:02}")
}

/// A column the table sorts by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Id,
    Name,
    Email,
    Spent,
    Status,
}

impl Column {
    const ALL: [Self; 5] = [Self::Id, Self::Name, Self::Email, Self::Spent, Self::Status];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Id => "ID",
            Self::Name => "Name",
            Self::Email => "Email",
            Self::Spent => "Spent",
            Self::Status => "Status",
        }
    }

    fn order(self, a: &Customer, b: &Customer) -> std::cmp::Ordering {
        match self {
            Self::Id => a.id.cmp(&b.id),
            Self::Name => a.name.cmp(&b.name),
            Self::Email => a.email.cmp(&b.email),
            Self::Spent => a.spent.cmp(&b.spent),
            Self::Status => a.status.cmp(&b.status),
        }
        .then(a.id.cmp(&b.id))
    }
}

/// The order the table is in: a column and its direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub column: Column,
    pub ascending: bool,
}

/// The ids shown, in order: those whose name or email holds `query`
/// (any case), sorted by `sort`.
pub fn shown(all: &[Customer], query: &str, sort: Sort) -> Vec<u32> {
    let query = query.trim().to_lowercase();
    let mut picked = Vec::with_capacity(all.len());
    picked.extend(all.iter().filter(|c| c.search.contains(&query)));
    picked.sort_unstable_by(|a, b| {
        let o = sort.column.order(a, b);
        if sort.ascending { o } else { o.reverse() }
    });
    picked.into_iter().map(|c| c.id).collect()
}

/// The columns: ID, Name, Email, Spent, Status. A virtual table lays its
/// rows out on a column model (D468 A5).
fn columns() -> Columns {
    Columns::new([
        Width::Px(72.0),
        Width::Fr(1.0),
        Width::Fr(2.0),
        Width::Px(100.0),
        Width::Px(88.0),
    ])
}

pub fn body(rows: u32) -> Element {
    let all: Rc<Vec<Customer>> = Rc::new((0..rows).map(customer).collect());
    let filter = TextField::new("");
    let sort = Signal::labeled(
        "data sort",
        Sort {
            column: Column::Id,
            ascending: true,
        },
    );
    let view = {
        let all = Rc::clone(&all);
        Computed::new(move || Rc::new(shown(&all, &filter.text(), sort.get())))
    };
    let picked = Signal::labeled("picked customer", None::<u32>);
    let open = Signal::labeled("customer dialog", false);
    let list = ListState::new(ROW_H);
    let columns = columns();

    let head = table_row_on(
        &columns,
        false,
        Column::ALL.map(|c| {
            // The header says the sort (`aria-sort`); its button sorts by it.
            table_head(sort_button(c, sort, list)).aria_sort(move || {
                let s = sort.get();
                (s.column == c).then_some(if s.ascending {
                    gui::element::SortDirection::Ascending
                } else {
                    gui::element::SortDirection::Descending
                })
            })
        }),
    );
    let id_at = move |p: u64| -> Option<u32> { view.with(|v| v.get(usize::try_from(p).ok()?).copied()) };
    let total = rows;
    let rows = {
        let all = Rc::clone(&all);
        shadcn::table_body_virtual(
            &list,
            move || view.with(|v| u64::try_from(v.len()).unwrap_or(0)),
            // A row is keyed by its customer: a sort moves rows, it builds none.
            move |p| -> ElementKey { id_at(p).map_or(u64::MAX, u64::from) },
            move |row| {
                let id = u32::try_from(row.key()).unwrap_or(0);
                let c = all
                    .get(usize::try_from(id).unwrap_or(usize::MAX))
                    .cloned()
                    .unwrap_or_else(|| customer(id));
                data_row(&columns, &c).on_click(move |_| {
                    picked.set(Some(id));
                    open.set(true);
                })
            },
        )
        .named("data-body")
        .flex(Flex::grow(1.0))
        .min_height(0.0)
    };
    let t = theme();
    let count = text_bound(move || {
        let n = view.with(|v| v.len());
        format!("{n} of {total} customers")
    })
    .named("data-count")
    .text_color(t.muted_foreground);
    let toolbar = div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .child(
            input()
                .named("filter")
                .field(filter)
                .placeholder("Filter by name or email...")
                .max_width(320.0),
        )
        .child(count);
    let empty = show(
        move || view.with(|v| v.is_empty()),
        || {
            div()
                .named("data-empty")
                .padding(24.0)
                .text_color(theme().muted_foreground)
                .child("No customers match.")
        },
    );
    let grid = table_virtual()
        .named("data-table")
        .flex(Flex::grow(1.0))
        .min_height(0.0)
        .border(1.0)
        .border_color(t.border)
        .radius(8.0)
        .child(table_header([head]))
        .child(empty)
        .child(rows);
    let selected = Computed::new(move || picked.get().map(customer));
    let dialog = dialog(
        text_bound(move || {
            picked
                .get()
                .map_or_else(|| "No customer".to_owned(), |id| customer(id).name)
        }),
        |p| {
            p.description(text_bound(move || {
                picked.get().map_or_else(String::new, |id| format!("Customer #{id}"))
            }))
            .named("customer-dialog")
            .max_width(440.0)
            .child(details(selected))
            .footer(|f| {
                f.close(
                    button(ButtonVariant::Outline, ButtonSize::Default)
                        .named("dialog-close")
                        .child("Close"),
                )
            })
        },
    )
    .open(open);
    frame(
        "Customers",
        "Every customer, sorted and filtered as you like.",
        div()
            .flex(Flex::grow(1.0))
            .min_height(360.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(toolbar)
            .child(grid)
            .child(dialog),
    )
    .into_element()
}

/// A column's heading: a button that sorts by it, ascending first, then
/// the other way.
fn sort_button(column: Column, sort: Signal<Sort>, list: ListState) -> impl IntoElement {
    button(ButtonVariant::Ghost, ButtonSize::Sm)
        .named("sort")
        .margin_left(-8.0)
        .on_click(move |_| {
            let now = sort.get_untracked();
            let ascending = !(now.column == column && now.ascending);
            sort.set(Sort { column, ascending });
            list.scroll_to_row(0);
        })
        .child(text_bound(move || {
            let s = sort.get();
            let arrow = match (s.column == column, s.ascending) {
                (false, _) => "",
                (true, true) => " ↑",
                (true, false) => " ↓",
            };
            format!("{}{arrow}", column.title())
        }))
}

fn data_row(columns: &Columns, c: &Customer) -> shadcn::TableRow {
    table_row_on(
        columns,
        false,
        [
            table_cell(text(format!("#{}", c.id))).font_family(FontFamily::GEIST_MONO),
            table_cell(text(c.name.clone())),
            table_cell(text(c.email.clone())),
            table_cell(text(money(c.spent))),
            table_cell(badge(c.status.variant()).child(c.status.label())),
        ],
    )
    .named("data-row")
}

fn details(selected: Computed<Option<Customer>>) -> Element {
    let t = theme();
    let line = |label: &str, value: fn(&Customer) -> String| {
        div()
            .display(Display::Flex)
            .justify_content(Justify::Between)
            .gap(16.0)
            .child(text(label).text_color(t.muted_foreground))
            .child(text_bound(move || {
                selected.with(|c| c.as_ref().map_or_else(String::new, value))
            }))
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
        .child(
            div()
                .named("customer-details")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(line("Email", |c| c.email.clone()))
                .child(line("Spent", |c| money(c.spent)))
                .child(line("Status", |c| c.status.label().to_owned())),
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_groups_thousands() {
        assert_eq!(money(0), "$0.00");
        assert_eq!(money(123_456), "$1,234.56");
        assert_eq!(money(99_999_999), "$999,999.99");
    }

    #[test]
    fn the_table_is_the_same_every_run() {
        assert_eq!(customer(42), customer(42));
        assert_ne!(customer(1).email, customer(2).email);
    }
}
