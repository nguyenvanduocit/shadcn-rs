//! Table: shadcn's table parts in chatcn's surface, readable at any width. Columns are as wide as their cells need
//! (auto table layout, D352): a wide table scrolls sideways, a long one scrolls under a header that stays at its
//! top, numeric columns align right, and Copy (Markdown, CSV or TSV) and Expand (the table in a dialog) sit over it.
//!
//! Rows are keyed by index: a streamed row arriving mounts that row alone, and a cell still being written changes
//! its own binding. The frame is a region labelled by the caption, else "Table" (chatcn's `section`); the table in
//! it takes focus to scroll by keys.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Div, Element, Icon, Role, Signal, Span, Sticky, div, icon, span, text_spans};
use shadcn::{ButtonSize, ButtonVariant, MenuItem, button, table_body_each, table_cell, table_head, table_row};

use crate::content::glyphs;
use crate::hooks::copy::use_copy;
use crate::primitives::dialog::{DialogSize, dialog};
use crate::primitives::menu::{menu, menu_content, menu_item, menu_trigger};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A table's cells as text.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TableData {
    /// The column headings.
    pub headers: Vec<String>,
    /// The rows, each a cell per heading (missing cells are empty, extra ones dropped).
    pub rows: Vec<Vec<String>>,
}

impl TableData {
    /// A table of `headers` and `rows`.
    #[must_use]
    pub fn new(
        headers: impl IntoIterator<Item = impl Into<String>>,
        rows: impl IntoIterator<Item = impl IntoIterator<Item = impl Into<String>>>,
    ) -> Self {
        Self {
            headers: headers.into_iter().map(Into::into).collect(),
            rows: rows
                .into_iter()
                .map(|r| r.into_iter().map(Into::into).collect())
                .collect(),
        }
    }

    /// The cell at `row`, `column`; empty when missing.
    #[must_use]
    pub fn cell(&self, row: usize, column: usize) -> &str {
        self.rows
            .get(row)
            .and_then(|r| r.get(column))
            .map_or("", String::as_str)
    }

    /// Whether `column` holds prose: a body cell longer than 24 characters once trimmed (chatcn's `min-w-48`
    /// column).
    #[must_use]
    pub fn prose(&self, column: usize) -> bool {
        self.rows
            .iter()
            .filter_map(|r| r.get(column))
            .any(|c| c.trim().chars().nth(24).is_some())
    }

    /// Whether `column` holds numbers (every non-empty body cell starts with a digit, a sign or a currency mark).
    #[must_use]
    pub fn numeric(&self, column: usize) -> bool {
        let mut cells = self
            .rows
            .iter()
            .filter_map(|r| r.get(column))
            .filter(|c| !c.trim().is_empty());
        let mut any = false;
        let all = cells.all(|c| {
            any = true;
            c.trim()
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_digit() || matches!(ch, '-' | '+' | '$' | '€' | '£' | '.' | '~'))
        });
        any && all
    }

    /// The table in `format`.
    #[must_use]
    pub fn export(&self, format: TableFormat) -> String {
        let width = self.headers.len();
        let row = |cells: &[String]| -> Vec<String> {
            (0..width).map(|i| cells.get(i).cloned().unwrap_or_default()).collect()
        };
        let mut lines = Vec::with_capacity(self.rows.len().saturating_add(2));
        match format {
            TableFormat::Markdown => {
                let line = |cells: Vec<String>| {
                    format!(
                        "| {} |",
                        cells
                            .iter()
                            .map(|c| c.replace('|', "\\|"))
                            .collect::<Vec<_>>()
                            .join(" | ")
                    )
                };
                lines.push(line(row(&self.headers)));
                lines.push(format!("|{}|", vec![" --- "; width].join("|")));
                lines.extend(self.rows.iter().map(|r| line(row(r))));
            }
            TableFormat::Csv => {
                let quote = |c: &String| {
                    if c.contains([',', '"', '\n']) {
                        format!("\"{}\"", c.replace('"', "\"\""))
                    } else {
                        c.clone()
                    }
                };
                lines.push(row(&self.headers).iter().map(quote).collect::<Vec<_>>().join(","));
                lines.extend(
                    self.rows
                        .iter()
                        .map(|r| row(r).iter().map(quote).collect::<Vec<_>>().join(",")),
                );
            }
            TableFormat::Tsv => {
                let clean = |c: &String| c.replace(['\t', '\n'], " ");
                lines.push(row(&self.headers).iter().map(clean).collect::<Vec<_>>().join("\t"));
                lines.extend(
                    self.rows
                        .iter()
                        .map(|r| row(r).iter().map(clean).collect::<Vec<_>>().join("\t")),
                );
            }
        }
        lines.join("\n")
    }
}

/// What Copy puts on the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableFormat {
    /// A Markdown table.
    Markdown,
    /// Comma-separated values.
    Csv,
    /// Tab-separated values: pastes into a spreadsheet.
    Tsv,
}

impl TableFormat {
    /// Every format, in menu order.
    pub const ALL: [Self; 3] = [Self::Markdown, Self::Csv, Self::Tsv];

    /// Its menu label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Markdown => "Copy as Markdown",
            Self::Csv => "Copy as CSV",
            Self::Tsv => "Copy as TSV",
        }
    }
}

/// How a cell's text is drawn: plain by default; Markdown passes its inline renderer.
pub type CellRenderer = Rc<dyn Fn(ChatcnHandle, &str) -> Vec<Span>>;

/// What a table shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct TableProps {
    /// The cells.
    pub data: Value<TableData>,
    /// The region's label and the expanded view's title.
    pub caption: Value<Option<String>>,
    /// The body's largest height before it scrolls; 400 by default.
    pub max_height: Value<f32>,
    /// No Copy or Expand.
    pub hide_actions: Value<bool>,
    /// Hears every copy: the format and the text.
    pub on_copy: Option<Callback<(TableFormat, String)>>,
    /// Draws a cell's text.
    pub cell: Option<CellRenderer>,
}

impl Default for TableProps {
    fn default() -> Self {
        Self {
            data: Value::Fixed(TableData::default()),
            caption: Value::Fixed(None),
            max_height: Value::Fixed(400.0),
            hide_actions: Value::Fixed(false),
            on_copy: None,
            cell: None,
        }
    }
}

impl TableProps {
    value_setters!(
        /// Set [`data`](Self::data): a value or a closure.
        data: TableData,
        /// Set [`caption`](Self::caption): a value or a closure.
        caption: Option<String>,
        /// Set [`max_height`](Self::max_height): a value or a closure.
        max_height: f32,
        /// Set [`hide_actions`](Self::hide_actions): a value or a closure.
        hide_actions: bool,
    );

    /// Set [`on_copy`](Self::on_copy): `f(format, text)`.
    #[must_use]
    pub fn on_copy(mut self, f: impl Fn(TableFormat, String) + 'static) -> Self {
        self.on_copy = Some(Callback::new(move |(format, text)| f(format, text)));
        self
    }

    /// Set [`cell`](Self::cell).
    #[must_use]
    pub fn cell(mut self, f: impl Fn(ChatcnHandle, &str) -> Vec<Span> + 'static) -> Self {
        self.cell = Some(Rc::new(f));
        self
    }
}

/// A table: an instance that keeps its expanded view.
#[must_use]
pub fn table(props: TableProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let data = gui::Computed::new({
            let d = props.data.clone();
            move || crate::read(&d)
        });
        let expanded = Signal::new(false);
        let hide = props.hide_actions.clone();
        let caption = props.caption.clone();
        let title = move || crate::read(&caption).unwrap_or_else(|| "Table".to_owned());
        let max = props.max_height.clone();
        let full = props.clone();
        let full_title = title.clone();
        div()
            .named("table")
            .position(Position::Relative)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(6.0)
            .min_width(0.0)
            .child(show(move || !crate::read(&hide), {
                let props = props.clone();
                move || actions(c, data, props.on_copy.clone(), expanded)
            }))
            .child(grid(c, data, props.cell, title, move || crate::read(&max)))
            .child(
                dialog(DialogSize::Full, gui::text_bound(full_title.clone()), move |p| {
                    p.named("table-expanded")
                        .child(grid(c, data, full.cell.clone(), full_title, || 640.0))
                })
                .open(expanded),
            )
    })
    .into_element()
}

/// Copy (a menu of formats) and Expand, over the table's top right.
fn actions(
    c: ChatcnHandle,
    data: gui::Computed<TableData>,
    on_copy: Option<Callback<(TableFormat, String)>>,
    expanded: Signal<bool>,
) -> Div {
    let copier = use_copy();
    let items = TableFormat::ALL.map(|format| {
        let on_copy = on_copy.clone();
        menu_item(format.label(), MenuItem::default())
            .on_select(move |_| {
                let text = data.with_untracked(|d| d.export(format));
                copier.copy(text.clone());
                if let Some(f) = &on_copy {
                    let _ = f.call((format, text));
                }
            })
            .child(format.label())
    });
    let mut content = menu_content();
    for item in items {
        content = content.child(item);
    }
    div()
        .named("table-actions")
        .display(Display::Flex)
        .justify_content(Justify::End)
        .gap(2.0)
        .child(
            menu()
                .child(menu_trigger(
                    button(ButtonVariant::Ghost, ButtonSize::IconXs)
                        .named("table-copy")
                        .into_div()
                        .aria_label(move || Some(if copier.copied() { "Copied" } else { "Copy table" }.to_owned()))
                        .text_color(move || c.get().fg_subtle)
                        .child(dynamic_view(
                            move || copier.copied(),
                            |copied| icon(if *copied { Icon::Check } else { Icon::Copy }).size(14.0),
                        )),
                ))
                .child(content),
        )
        .child(
            button(ButtonVariant::Ghost, ButtonSize::IconXs)
                .named("table-expand")
                .into_div()
                .aria_label("Expand table".to_owned())
                .text_color(move || c.get().fg_subtle)
                .child(icon(glyphs::maximize()).size(14.0))
                .on_click(move |_| expanded.set(true)),
        )
}

/// The bordered table: chatcn's `section` (`overflow-auto`, at most `max_height` tall) and its `<table>` in one
/// box, which scrolls on both axes under a header that stays at its top.
fn grid(
    c: ChatcnHandle,
    data: gui::Computed<TableData>,
    cell: Option<CellRenderer>,
    label: impl Fn() -> String + 'static,
    max_height: impl Fn() -> f32 + 'static,
) -> Div {
    let max_height = Rc::new(max_height);
    div()
        .named("table-frame")
        .role(Role::ScrollView)
        .aria_label(move || Some(label()))
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().card)
        .overflow(Overflow::Hidden)
        .child(dynamic_view(
            move || data.with(|d| d.headers.len()),
            move |columns| {
                let max_height = Rc::clone(&max_height);
                body(c, data, *columns, cell.clone(), move || max_height())
            },
        ))
}

/// The table proper (chatcn `registry/ui/table.tsx` v0.2.0): auto layout, so a column is as wide as its cells need
/// and a long word (an inline-code identifier) widens its column and scrolls the table sideways instead of painting
/// into the next column (#1174). `th`: `h-9 px-3 text-13 font-medium whitespace-nowrap`, sticky at the top. `td`:
/// `px-3 py-2.5 align-top tabular-nums text-pretty min-w-24`, `min-w-48` in a prose column; numbers align right.
fn body(
    c: ChatcnHandle,
    data: gui::Computed<TableData>,
    columns: usize,
    cell: Option<CellRenderer>,
    max_height: impl Fn() -> f32 + 'static,
) -> Div {
    let render: CellRenderer = cell.unwrap_or_else(|| Rc::new(|_, s: &str| vec![span(s.to_owned())]));
    let numeric = move |i: usize| data.with(|d| d.numeric(i));
    let align = move |i: usize| if numeric(i) { TextAlign::Right } else { TextAlign::Left };
    let min_width = move |i: usize| if data.with(|d| d.prose(i)) { 192.0 } else { 96.0 };
    let header = table_row(false)
        .named("table-header-row")
        .border_color(move || c.get().border)
        .children((0..columns).map(move |i| {
            table_head(gui::text_bound(move || {
                data.with(|d| d.headers.get(i).cloned().unwrap_or_default())
            }))
            .text_size(13.0)
            .font_weight(500)
            .text_color(move || c.get().fg_muted)
            .height(36.0)
            .padding_x(12.0)
            .text_align(move || align(i))
        }));
    let rows = table_body_each(
        move || data.with(|d| (0..d.rows.len()).collect::<Vec<_>>()),
        |i| *i,
        move |row| {
            let r = row.key();
            let render = Rc::clone(&render);
            table_row(false)
                .named("table-row")
                .border_color(move || c.get().border)
                .children((0..columns).map(move |i| {
                    let render = Rc::clone(&render);
                    table_cell(text_spans(move || data.with(|d| render(c, d.cell(r, i)))).text_align(move || align(i)))
                        .justify_content(Justify::Start)
                        .nowrap(false)
                        .min_width(move || Length::Px(min_width(i)))
                        .padding_x(12.0)
                        .padding_y(10.0)
                        .text_size(14.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg)
                }))
        },
    );
    shadcn::table()
        .named("table-scroll")
        .focusable()
        .overflow_y(Overflow::Scroll)
        .max_height(move || Length::Px(max_height()))
        .mask(ScrollFade::new(Axis::Horizontal))
        .child(
            shadcn::table_header([header])
                .sticky(Sticky::top(0.0))
                .background(move || c.get().bg_subtle),
        )
        .child(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_quote_what_needs_quoting() {
        let d = TableData::new(["Route", "p50"], [["/api, v2", "96 ms"], ["/x", "4"]]);
        assert_eq!(d.export(TableFormat::Csv), "Route,p50\n\"/api, v2\",96 ms\n/x,4");
        assert_eq!(d.export(TableFormat::Tsv), "Route\tp50\n/api, v2\t96 ms\n/x\t4");
        assert!(
            d.export(TableFormat::Markdown)
                .starts_with("| Route | p50 |\n| --- | --- |")
        );
        assert!(d.numeric(1));
        assert!(!d.numeric(0));
    }
}
