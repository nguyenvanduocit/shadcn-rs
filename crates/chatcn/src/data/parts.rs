//! Pieces the Data elements share: the chart palette and tones, how amounts read, a picture of figures laid out
//! from the chart's size, the chart card (caption, headline, readout, table switch, loading, empty and error), and a
//! windowed table that builds only the rows in view.

use std::rc::Rc;

use gui::chunk::{Drawing, Picture};
use gui::component::show;
use gui::list::{ListRow, ListState, virtual_each};
use gui::prelude::*;
use gui::{
    Bounds, Color, Computed, Div, Drawn, Figure, Icon, Live, Role, Signal, div, drawing, icon, text, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::theme::{ChatcnHandle, ChatcnTokens};

/// The chart palette (`--chatcn-chart-1` to `-6`), light scheme.
const LIGHT: [u32; 6] = [
    0x001a_73d5,
    0x00d9_8b09,
    0x0000_9675,
    0x00c1_3b9f,
    0x00de_602f,
    0x0077_56c0,
];
/// The chart palette, dark scheme.
const DARK: [u32; 6] = [
    0x0051_a2f8,
    0x00f3_af49,
    0x004b_c39f,
    0x00ed_74bd,
    0x00f7_8955,
    0x00b2_8fef,
];

/// Palette colour `n` (1 to 6, wrapping) in the scheme of `t`.
#[must_use]
pub(crate) fn chart_color(t: &ChatcnTokens, n: usize) -> Color {
    let i = n.saturating_sub(1) % 6;
    let set = if t.dark { DARK } else { LIGHT };
    Color::hex(set.get(i).copied().unwrap_or(0))
}

/// What an amount means, for its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DataTone {
    /// A good outcome: green.
    Good,
    /// A bad outcome: red.
    Bad,
    /// One to watch: amber.
    Warn,
    /// No judgement: gray.
    #[default]
    Neutral,
}

/// The colour of `tone`.
#[must_use]
pub(crate) fn tone_color(t: &ChatcnTokens, tone: DataTone) -> Color {
    match tone {
        DataTone::Good => t.status.green.fg,
        DataTone::Bad => t.status.red.fg,
        DataTone::Warn => t.status.amber.fg,
        DataTone::Neutral => t.gray.get(600),
    }
}

/// How an amount reads.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum DataValueFormat {
    /// Grouped, with up to two decimals: `1,380`, `52.48`.
    #[default]
    Number,
    /// Whole and grouped: `1,380`.
    Integer,
    /// Fixed decimals: `52.480`.
    Decimal(u8),
    /// A fraction as a percent: `0.71` reads `71%`.
    Percent,
    /// Money in an ISO 4217 code, with its minor units: `$9,840.00`.
    Currency(String),
    /// Short: `9.8K`, `1.2M`.
    Compact,
}

/// `v` grouped by commas with `decimals` places.
#[must_use]
pub fn group_number(v: f64, decimals: usize) -> String {
    if !v.is_finite() {
        return "–".to_owned();
    }
    let s = format!("{:.*}", decimals, v.abs());
    let (whole, frac) = s.split_once('.').map_or((s.as_str(), None), |(w, f)| (w, Some(f)));
    let mut out = String::new();
    if v < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') {
        out.push('-');
    }
    let n = whole.len();
    for (i, ch) in whole.chars().enumerate() {
        if i > 0 && n.saturating_sub(i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if let Some(f) = frac {
        out.push('.');
        out.push_str(f);
    }
    out
}

/// The minor units of an ISO 4217 currency, and its symbol and whether it follows the figure.
fn currency_of(code: &str) -> (usize, String, bool) {
    match code.to_ascii_uppercase().as_str() {
        "USD" => (2, "$".to_owned(), false),
        "EUR" => (2, "€".to_owned(), false),
        "GBP" => (2, "£".to_owned(), false),
        "JPY" => (0, "¥".to_owned(), false),
        "KRW" => (0, "₩".to_owned(), false),
        "VND" => (0, "\u{a0}₫".to_owned(), true),
        "BHD" | "KWD" | "OMR" | "JOD" | "TND" | "IQD" | "LYD" => (3, format!("\u{a0}{code}"), true),
        other => (2, format!("\u{a0}{other}"), true),
    }
}

/// `v` as `format` reads it, with `unit` after it when there is one (`1,380 chats`).
#[must_use]
pub fn format_amount(v: f64, format: &DataValueFormat, unit: &str) -> String {
    let n = match format {
        DataValueFormat::Number => {
            let d = if (v - v.round()).abs() < 1e-9 { 0 } else { 2 };
            group_number(v, d)
        }
        DataValueFormat::Integer => group_number(v.round(), 0),
        DataValueFormat::Decimal(d) => group_number(v, usize::from(*d)),
        DataValueFormat::Percent => {
            let p = v * 100.0;
            if (p - p.round()).abs() < 0.05 {
                format!("{}%", group_number(p, 0))
            } else {
                format!("{}%", group_number(p, 1))
            }
        }
        DataValueFormat::Currency(code) => {
            let (minor, sym, after) = currency_of(code);
            let body = group_number(v.abs(), minor);
            let sign = if v < 0.0 { "-" } else { "" };
            if after {
                format!("{sign}{body}{sym}")
            } else {
                format!("{sign}{sym}{body}")
            }
        }
        DataValueFormat::Compact => compact(v),
    };
    if unit.is_empty() || matches!(format, DataValueFormat::Currency(_) | DataValueFormat::Percent) {
        n
    } else {
        format!("{n}\u{a0}{unit}")
    }
}

/// `v` short: `980`, `9.8K`, `12K`, `1.2M`, `3.4B`.
#[must_use]
pub fn compact(v: f64) -> String {
    let a = v.abs();
    let (d, s) = if a >= 1e9 {
        (1e9, "B")
    } else if a >= 1e6 {
        (1e6, "M")
    } else if a >= 1e3 {
        (1e3, "K")
    } else {
        return group_number(v, if (v - v.round()).abs() < 1e-9 { 0 } else { 1 });
    };
    let x = v / d;
    if x.abs() >= 10.0 {
        format!("{x:.0}{s}")
    } else {
        format!("{x:.1}{s}")
    }
}

/// A share of a whole as a percent, one decimal under ten: `4.2%`, `38%`.
#[must_use]
pub fn format_share(part: f64, whole: f64) -> String {
    if whole <= 0.0 || !part.is_finite() || !whole.is_finite() {
        return "–".to_owned();
    }
    let p = part / whole * 100.0;
    if p.abs() < 10.0 {
        format!("{p:.1}%")
    } else {
        format!("{p:.0}%")
    }
}

/// A count as a float, exact up to 2^53.
#[must_use]
pub(crate) fn fl(n: usize) -> f64 {
    u32::try_from(n).map_or_else(|_| f64::from(u32::MAX), f64::from)
}

/// A float as a drawn length.
#[expect(
    clippy::cast_possible_truncation,
    clippy::as_conversions,
    reason = "a data value narrowed to a drawn length"
)]
#[must_use]
pub(crate) fn px32(x: f64) -> f32 {
    x as f32
}

/// The index `v` falls in when `0..n` covers `0..span`, clamped.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::as_conversions,
    reason = "a clamped, non-negative position as an index"
)]
#[must_use]
pub(crate) fn slot(v: f32, span: f32, n: usize) -> Option<usize> {
    if n == 0 || span <= 0.0 || !v.is_finite() || v < 0.0 || v > span {
        return None;
    }
    let i = (v / span * px32(fl(n))).floor().max(0.0) as usize;
    Some(i.min(n.saturating_sub(1)))
}

/// Figures already laid out in a node's content box, drawn at its origin.
#[derive(Debug, PartialEq)]
pub(crate) struct Figs(pub(crate) Vec<Figure>);

impl Picture for Figs {
    fn draw(&self, area: Bounds, _scale: f32, _key: u64, out: &mut Vec<gui::scene::Item>) {
        for f in &self.0 {
            out.push(gui::scene::Item::Path {
                origin: (area.x, area.y),
                path: f.path.clone(),
                style: f.style.clone(),
            });
        }
    }
}

/// A node drawing what `make` lays out: a signal `make` reads records this node alone again.
#[must_use]
pub(crate) fn canvas(make: impl Fn() -> Vec<Figure> + 'static) -> Drawn {
    drawing(move || Drawing::new(Figs(make())))
}

/// A filled path.
#[must_use]
pub(crate) fn fill(path: gui::PathBuilder, c: Color) -> Figure {
    path.fill(c)
}

/// A stroked path, round caps, dashed when `dash` is given.
#[must_use]
pub(crate) fn stroke(path: gui::PathBuilder, c: Color, width: f32, dash: Option<&[f32]>) -> Figure {
    let mut s = gui::Stroke::round(width);
    s.dash = dash.map(|a| gui::Dash::default().array(a.to_vec()));
    Figure::new(path.build(), gui::PathStyle::stroke(gui::scene::Gradient::Solid(c), s))
}

/// A path filled with a left-to-right gradient from `a` at `x0` to `b` at `x1`.
#[must_use]
pub(crate) fn fill_across(path: gui::PathBuilder, x0: f32, x1: f32, a: Color, b: Color) -> Figure {
    let paint = gui::scene::Gradient::Linear {
        start: (x0, 0.0),
        end: (x1, 0.0),
        stops: std::sync::Arc::from([(0.0, a), (1.0, b)]),
    };
    Figure::new(path.build(), gui::PathStyle::fill(paint))
}

/// A rounded rectangle.
#[must_use]
pub(crate) fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> gui::PathBuilder {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    gui::Path::rounded_rect(
        Bounds {
            x,
            y,
            width: w.max(0.0),
            height: h.max(0.0),
        },
        gui::Corners::all(r),
    )
}

/// A table as text: headers, which columns align to the end, and rows of cells.
#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct TextTable {
    pub(crate) head: Vec<String>,
    pub(crate) end: Vec<bool>,
    pub(crate) rows: Vec<Vec<String>>,
}

/// A table of `table`'s rows that builds only those in view, `max` px tall at most (its rows' height below
/// that): real rows and cells, row and column headers, the whole count for a screen reader. Call in a setup.
#[must_use]
pub(crate) fn text_table(name: &'static str, c: ChatcnHandle, table: Computed<Rc<TextTable>>, max: f32) -> Div {
    let state = ListState::new(30.0);
    state.fit_rows(Some(max));
    let cols = move || table.with(|t| t.head.len()).max(1);
    let tracks = move || gui::style::Tracks::repeat(cols(), gui::Track::Fr(1.0));
    let cell = move |text: Div, col: usize, header: bool| {
        text.padding_x(10.0)
            .padding_y(6.0)
            .min_width(0.0)
            .text_size(12.0)
            .tabular_nums(true)
            .text_align(move || {
                if table.with(|t| t.end.get(col).copied().unwrap_or(false)) {
                    TextAlign::Right
                } else {
                    TextAlign::Left
                }
            })
            .text_color(move || if header { c.get().fg_muted } else { c.get().fg })
            .font_weight(if header { 500 } else { 400 })
    };
    let head = div()
        .role(Role::Row)
        .display(Display::Grid)
        .grid_columns(tracks)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .children((0..8).map(move |col| {
            show(
                move || table.with(|t| col < t.head.len()),
                move || {
                    cell(
                        div().role(Role::ColumnHeader).child(text_bound(move || {
                            table.with(|t| t.head.get(col).cloned().unwrap_or_default())
                        })),
                        col,
                        true,
                    )
                },
            )
        }));
    let body = virtual_each(
        &state,
        move || table.with(|t| u64::try_from(t.rows.len()).unwrap_or(u64::MAX)),
        |i| i,
        move |row: ListRow| {
            let at = move || usize::try_from(row.index()).unwrap_or(usize::MAX);
            div()
                .role(Role::Row)
                .display(Display::Grid)
                .grid_columns(tracks)
                .border_bottom(1.0)
                .border_color(move || c.get().border.opacity(0.5))
                .children((0..8).map(move |col| {
                    show(
                        move || table.with(|t| col < t.head.len()),
                        move || {
                            cell(
                                div()
                                    .role(if col == 0 { Role::RowHeader } else { Role::Cell })
                                    .child(text_bound(move || {
                                        table.with(|t| {
                                            t.rows.get(at()).and_then(|r| r.get(col)).cloned().unwrap_or_default()
                                        })
                                    })),
                                col,
                                false,
                            )
                        },
                    )
                }))
        },
    );
    div()
        .named(name)
        .role(Role::Table)
        .aria_row_count(move || table.with(|t| t.rows.len().saturating_add(1)))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .child(head)
        .child(body)
}

/// What the chart card shows around a plot.
pub(crate) struct Card {
    /// The names of the card and its parts.
    pub(crate) name: Names,
    pub(crate) c: ChatcnHandle,
    pub(crate) title: Rc<dyn Fn() -> String>,
    pub(crate) description: Rc<dyn Fn() -> String>,
    /// The large figure and the words after it, or none.
    pub(crate) headline: Rc<dyn Fn() -> Option<(String, String)>>,
    pub(crate) loading: Rc<dyn Fn() -> bool>,
    pub(crate) error: Rc<dyn Fn() -> Option<String>>,
    /// Whether a retry handler is there now.
    pub(crate) can_retry: Rc<dyn Fn() -> bool>,
    /// Call the retry handler the props hold now.
    pub(crate) retry: Rc<dyn Fn()>,
    pub(crate) empty: Rc<dyn Fn() -> bool>,
    pub(crate) empty_text: Rc<dyn Fn() -> String>,
    /// What is pointed at or focused, in words, or the hint.
    pub(crate) readout: Rc<dyn Fn() -> String>,
    pub(crate) table: Computed<Rc<TextTable>>,
    /// The plot's height while loading, so loading keeps the final height.
    pub(crate) height: Rc<dyn Fn() -> f32>,
}

/// The names of a chart card's parts: `<element>-<part>`.
#[derive(Clone, Copy)]
pub(crate) struct Names {
    pub(crate) root: &'static str,
    pub(crate) title: &'static str,
    pub(crate) toggle: &'static str,
    pub(crate) headline: &'static str,
    pub(crate) readout: &'static str,
    pub(crate) loading: &'static str,
    pub(crate) error: &'static str,
    pub(crate) retry: &'static str,
    pub(crate) empty: &'static str,
    pub(crate) table: &'static str,
    pub(crate) sr_table: &'static str,
}

/// The [`Names`] of element `$n`.
macro_rules! names {
    ($n:literal) => {
        $crate::data::parts::Names {
            root: $n,
            title: concat!($n, "-title"),
            toggle: concat!($n, "-table-toggle"),
            headline: concat!($n, "-headline"),
            readout: concat!($n, "-readout"),
            loading: concat!($n, "-loading"),
            error: concat!($n, "-error"),
            retry: concat!($n, "-retry"),
            empty: concat!($n, "-empty"),
            table: concat!($n, "-table"),
            sr_table: concat!($n, "-sr-table"),
        }
    };
}

/// The chart card around `plot` (built each time it shows) with `legend` under the headline. Call in a setup.
#[must_use]
pub(crate) fn chart_card(card: Card, legend: Option<Div>, plot: impl Fn() -> Div + 'static) -> Div {
    let Card {
        name,
        c,
        title,
        description,
        headline,
        loading,
        error,
        can_retry,
        retry,
        empty,
        empty_text,
        readout,
        table,
        height,
    } = card;
    let tabled = Signal::new(false);
    let toggle_i = Interaction::new();
    let (l1, l2) = (loading.clone(), loading);
    let (e1, e2, e3) = (error.clone(), error.clone(), error);
    let (m1, m2) = (empty.clone(), empty);
    let (h1, h2, h3) = (headline.clone(), headline.clone(), headline);
    let (d1, d2) = (description.clone(), description);
    let t1 = title.clone();
    let r1 = readout;
    let summary_table = table;
    let state = move || {
        if l1() {
            0
        } else if e1().is_some() {
            1
        } else if m1() {
            2
        } else {
            3
        }
    };
    let state = Rc::new(state);
    let (s1, s2, s3, s4) = (state.clone(), state.clone(), state.clone(), state);
    let plot = Rc::new(plot);
    div()
        .named(name.root)
        .role(Role::Figure)
        .aria_label(move || Some(t1()).filter(|t| !t.is_empty()))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .width(pct(100.0))
        .min_width(0.0)
        .padding(16.0)
        .radius(move || c.get().radius.xl)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(8.0)
                .child(
                    div()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .child(
                            text_bound(move || title())
                                .named(name.title)
                                .text_size(14.0)
                                .font_weight(600)
                                .text_color(move || c.get().fg),
                        )
                        .child(show(
                            move || !d1().is_empty(),
                            move || {
                                let d = d2.clone();
                                text_bound(move || d())
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg_muted)
                            },
                        )),
                )
                .child(show(
                    move || s1() == 3,
                    move || {
                        div()
                            .named(name.toggle)
                            .interaction(toggle_i)
                            .role(Role::Button)
                            .focusable()
                            .aria_label(move || Some(if tabled.get() { "Show chart" } else { "Show table" }.to_owned()))
                            .aria_pressed(move || {
                                Some(if tabled.get() {
                                    gui::Toggled::True
                                } else {
                                    gui::Toggled::False
                                })
                            })
                            .size(28.0)
                            .hit_slop(8.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .radius(move || c.get().radius.md)
                            .icon_size(16.0)
                            .cursor(Cursor::Pointer)
                            .text_color(move || if tabled.get() { c.get().fg } else { c.get().fg_muted })
                            .background(move || {
                                if tabled.get() {
                                    Some(c.get().fill_active)
                                } else {
                                    toggle_i.hovered().then(|| c.get().fill_hover)
                                }
                            })
                            .ring(move || toggle_i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| tabled.update(|t| *t = !*t))
                            .child(icon(Icon::Table).aria_hidden(true))
                    },
                )),
        )
        .child(show(
            move || h1().is_some() && s2() != 0,
            move || {
                let (a, b) = (h2.clone(), h3.clone());
                div()
                    .named(name.headline)
                    .display(Display::Flex)
                    .align_items(Align::Baseline)
                    .flex_wrap(true)
                    .gap(8.0)
                    .child(
                        text_bound(move || a().map(|h| h.0).unwrap_or_default())
                            .text_size(28.0)
                            .font_weight(600)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg),
                    )
                    .child(
                        text_bound(move || b().map(|h| h.1).unwrap_or_default())
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted),
                    )
            },
        ))
        .when_some(legend, |d, legend| d.child(legend))
        .child(
            text_bound(move || if s3() == 3 { r1() } else { String::new() })
                .named(name.readout)
                .role(Role::Status)
                .aria_live(Live::Polite)
                .min_height(16.0)
                .text_size(12.0)
                .tabular_nums(true)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            show(
                move || l2(),
                move || {
                    let h = height.clone();
                    shadcn::skeleton()
                        .named(name.loading)
                        .aria_label("Loading")
                        .role(Role::ProgressIndicator)
                        .width(pct(100.0))
                        .height(move || h())
                },
            )
            .or_else(move || {
                let (e3, retry, can_retry, plot) = (e3.clone(), retry.clone(), can_retry.clone(), plot.clone());
                let (m2, empty_text) = (m2.clone(), empty_text.clone());
                let e4 = e2.clone();
                show(
                    move || e4().is_some(),
                    move || error_block(name, c, e3.clone(), can_retry.clone(), retry.clone()),
                )
                .or_else(move || {
                    let (empty_text, plot) = (empty_text.clone(), plot.clone());
                    show(
                        {
                            let m2 = m2.clone();
                            move || m2()
                        },
                        move || {
                            let t = empty_text.clone();
                            div()
                                .named(name.empty)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center)
                                .min_height(120.0)
                                .text_size(13.0)
                                .text_color(move || c.get().fg_muted)
                                .child(text_bound(move || t()))
                        },
                    )
                    .or_else(move || {
                        let plot = plot.clone();
                        show(
                            move || tabled.get(),
                            move || text_table(name.table, c, summary_table, 320.0),
                        )
                        .or_else(move || plot())
                    })
                })
            }),
        )
        .child(show(
            move || s4() == 3 && !tabled.get(),
            move || {
                // A screen reader's table, always there beside the image.
                div()
                    .position(Position::Absolute)
                    .size(1.0)
                    .overflow(Overflow::Hidden)
                    .opacity(0.0)
                    .pass_through()
                    .child(text_table(name.sr_table, c, summary_table, 240.0))
            },
        ))
}

/// Why it failed, and Retry when there is a handler.
fn error_block(
    name: Names,
    c: ChatcnHandle,
    error: Rc<dyn Fn() -> Option<String>>,
    can_retry: Rc<dyn Fn() -> bool>,
    retry: Rc<dyn Fn()>,
) -> Div {
    div()
        .named(name.error)
        .role(Role::Alert)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .gap(10.0)
        .min_height(120.0)
        .padding(16.0)
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .icon_size(14.0)
                .text_color(move || c.get().status.red.fg)
                .child(icon(Icon::CircleAlert).aria_hidden(true))
                .child(text_bound(move || error().unwrap_or_default())),
        )
        .child(show(
            move || can_retry(),
            move || {
                let retry = retry.clone();
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named(name.retry)
                    .child("Retry")
                    .on_click(move |_| retry())
            },
        ))
}

/// A colour a legend names: a palette colour (1 to 6) or a tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Swatch {
    Palette(usize),
    Tone(DataTone),
    /// A step (0 to 100) of the ramp from the card toward a palette colour.
    Ramp(usize, u8),
    /// A dashed or quiet series: the muted ink.
    Muted,
}

/// The colour of `s`.
#[must_use]
pub(crate) fn swatch_color(t: &ChatcnTokens, s: Swatch) -> Color {
    match s {
        Swatch::Palette(n) => chart_color(t, n),
        Swatch::Tone(tone) => tone_color(t, tone),
        Swatch::Ramp(n, k) => t
            .card
            .mix_oklab(chart_color(t, n), 0.12 + 0.88 * f32::from(k.min(100)) / 100.0),
        Swatch::Muted => t.fg_subtle,
    }
}

/// A legend of swatches and names, then a quiet hint.
#[must_use]
pub(crate) fn legend(c: ChatcnHandle, items: impl Fn() -> Vec<(String, Swatch)> + 'static, hint: &'static str) -> Div {
    let items = Computed::new(items);
    div()
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .gap(12.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(gui::component::each(
            move || items.get(),
            |(l, _)| l.clone(),
            move |row| {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(
                        div()
                            .size(8.0)
                            .radius(2.0)
                            .background(move || row.with_item(|(_, s)| swatch_color(&c.get(), *s))),
                    )
                    .child(text_bound(move || row.with_item(|(l, _)| l.clone())))
            },
        ))
        .child(text(hint).text_color(move || c.get().fg_subtle))
}

/// A keyboard and pointer walker over `n` items: the active one, moved by keys, cleared by Escape.
#[derive(Clone, Copy)]
pub(crate) struct Walk {
    pub(crate) active: Signal<Option<usize>>,
}

impl Walk {
    pub(crate) fn new() -> Self {
        Self {
            active: Signal::new(None),
        }
    }

    /// Handle the walk keys of a one-axis chart: arrows step, Home/End go to the ends, Escape clears.
    pub(crate) fn key(self, e: &gui::KeyEvent, n: usize, from: usize) -> bool {
        self.key_in(e, 0, n, from)
    }

    /// [`Self::key`] over the items `a..b`, starting at `from` when none is active.
    pub(crate) fn key_in(self, e: &gui::KeyEvent, a: usize, b: usize, from: usize) -> bool {
        use gui::{Key, NamedKey};
        if b <= a {
            return false;
        }
        let last = b.saturating_sub(1);
        let cur = self.active.get_untracked().filter(|i| (a..b).contains(i));
        let step = |d: isize| {
            Some(match cur {
                None => from.clamp(a, last),
                Some(i) => i.saturating_add_signed(d).clamp(a, last),
            })
        };
        let next = match &e.key {
            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => step(1),
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => step(-1),
            Key::Named(NamedKey::Home) => Some(a),
            Key::Named(NamedKey::End) => Some(last),
            Key::Named(NamedKey::Escape) if cur.is_some() => None,
            _ => return false,
        };
        self.active.set(next);
        true
    }
}

/// The plot box: focusable, an image named by `summary`, with a focus ring; the size it was laid out at goes to
/// `size`.
#[must_use]
pub(crate) fn plot_box(
    name: &'static str,
    c: ChatcnHandle,
    size: Signal<(f32, f32)>,
    summary: impl Fn() -> String + 'static,
    i: Interaction,
) -> Div {
    div()
        .named(name)
        .interaction(i)
        .role(Role::Image)
        .focusable()
        .aria_label(move || Some(summary()))
        .position(Position::Relative)
        .width(pct(100.0))
        .radius(move || c.get().radius.md)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            let (w, h) = size.get_untracked();
            if (w - b.width).abs() > 0.5 || (h - b.height).abs() > 0.5 {
                size.set((b.width, b.height));
            }
        })
}

/// Run `f` each time `i` takes focus (by Tab or pointer), so the chart can read out its first item.
pub(crate) fn on_focus(i: Interaction, f: impl Fn() + 'static) {
    let _ = gui::watch(
        move || i.focused(),
        move |&on, _| {
            if on {
                f();
            }
        },
    );
}

/// A text label placed absolutely at `(x, y)` (its left top), with `nowrap`.
#[must_use]
pub(crate) fn label_at(x: impl Fn() -> f32 + 'static, y: impl Fn() -> f32 + 'static) -> Div {
    div()
        .position(Position::Absolute)
        .left(x)
        .top(y)
        .nowrap(true)
        .pass_through()
}

/// The handler the props give now, read untracked at call time (never kept from setup).
pub(crate) fn now<T: Clone>(v: &gui::value::Value<T>) -> T {
    gui::untracked(|| crate::read(v))
}

/// A large figure under a chart's title and the words after it (`71%`, `answered by AI`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ChartHeadline {
    /// The figure.
    pub value: String,
    /// What it counts.
    pub caption: String,
}

impl ChartHeadline {
    /// `value` with `caption` after it.
    #[must_use]
    pub fn new(value: impl Into<String>, caption: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            caption: caption.into(),
        }
    }
}

/// The caption and states every Data chart takes.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ChartCommon {
    /// The title.
    pub title: String,
    /// A line under it.
    pub description: String,
    /// The large figure: `None` takes the chart's own default, `Some(None)` hides it.
    pub headline: Option<Option<ChartHeadline>>,
    /// What an amount counts (`chats`).
    pub unit: String,
    /// How amounts read.
    pub value_format: DataValueFormat,
    /// The plot's height, px; `None` takes the chart's default.
    pub height: Option<f32>,
    /// Skeleton at the final height.
    pub loading: bool,
    /// Why the data failed to load.
    pub error: Option<String>,
    /// Shows Retry beside the error.
    pub on_retry: Option<gui::Callback<()>>,
    /// What the empty chart says (`No data`).
    pub empty_text: Option<String>,
}

/// Props that carry a [`ChartCommon`].
pub(crate) trait Charted: Clone + PartialEq + 'static {
    fn chart(&self) -> &ChartCommon;
}

/// Setters of the [`ChartCommon`] fields on a props type with a `chart` field.
macro_rules! common_setters {
    () => {
        /// Set the title.
        #[must_use]
        pub fn title(mut self, v: impl Into<String>) -> Self {
            self.chart.title = v.into();
            self
        }
        /// Set the line under the title.
        #[must_use]
        pub fn description(mut self, v: impl Into<String>) -> Self {
            self.chart.description = v.into();
            self
        }
        /// Set the large figure (`None` hides it).
        #[must_use]
        pub fn headline(mut self, v: Option<$crate::data::ChartHeadline>) -> Self {
            self.chart.headline = Some(v);
            self
        }
        /// Set what an amount counts.
        #[must_use]
        pub fn unit(mut self, v: impl Into<String>) -> Self {
            self.chart.unit = v.into();
            self
        }
        /// Set how amounts read.
        #[must_use]
        pub fn value_format(mut self, v: $crate::data::DataValueFormat) -> Self {
            self.chart.value_format = v;
            self
        }
        /// Set the plot's height, px.
        #[must_use]
        pub fn height(mut self, v: f32) -> Self {
            self.chart.height = Some(v);
            self
        }
        /// Show the skeleton.
        #[must_use]
        pub fn loading(mut self, v: bool) -> Self {
            self.chart.loading = v;
            self
        }
        /// Set why the data failed to load.
        #[must_use]
        pub fn error(mut self, v: Option<String>) -> Self {
            self.chart.error = v;
            self
        }
        /// Show Retry beside the error, calling `f`.
        #[must_use]
        pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
            self.chart.on_retry = Some(gui::Callback::new(move |()| f()));
            self
        }
        /// Set what the empty chart says.
        #[must_use]
        pub fn empty_text(mut self, v: impl Into<String>) -> Self {
            self.chart.empty_text = Some(v.into());
            self
        }
    };
}

type Headline<P> = Rc<dyn Fn(&P) -> Option<(String, String)>>;

/// What a chart gives its card beyond its common props.
pub(crate) struct CardOf<P> {
    pub(crate) name: Names,
    pub(crate) height: f32,
    pub(crate) empty: fn(&P) -> bool,
    pub(crate) headline: Headline<P>,
    pub(crate) readout: Rc<dyn Fn() -> String>,
    /// The table of every row; it may read signals (the histogram's chosen bin width), so it stays in step with the
    /// plot.
    pub(crate) table: Rc<dyn Fn(&P) -> TextTable>,
}

/// The [`Card`] of props `data` (whose source is `source`, read at call time for the retry handler).
pub(crate) fn card_of<P: Charted>(
    c: ChatcnHandle,
    data: Computed<P>,
    source: Rc<gui::value::Value<P>>,
    of: CardOf<P>,
) -> Card {
    let CardOf {
        name,
        height,
        empty,
        headline,
        readout,
        table,
    } = of;
    Card {
        name,
        c,
        title: Rc::new(move || data.with(|p| p.chart().title.clone())),
        description: Rc::new(move || data.with(|p| p.chart().description.clone())),
        headline: Rc::new(move || {
            data.with(|p| match &p.chart().headline {
                Some(Some(h)) => Some((h.value.clone(), h.caption.clone())),
                Some(None) => None,
                None => headline(p),
            })
        }),
        loading: Rc::new(move || data.with(|p| p.chart().loading)),
        error: Rc::new(move || data.with(|p| p.chart().error.clone())),
        can_retry: Rc::new(move || data.with(|p| p.chart().on_retry.is_some())),
        retry: Rc::new(move || {
            if let Some(f) = now(&source).chart().on_retry.clone() {
                let _ = f.call(());
            }
        }),
        empty: Rc::new(move || data.with(empty)),
        empty_text: Rc::new(move || {
            data.with(|p| p.chart().empty_text.clone().unwrap_or_else(|| "No data yet".to_owned()))
        }),
        readout,
        table: Computed::new(move || Rc::new(data.with(|p| table(p)))),
        height: Rc::new(move || data.with(|p| p.chart().height.unwrap_or(height))),
    }
}

/// A plot drawing in over `seconds` once (it appears drawn under reduced motion).
pub(crate) fn draw_in(d: Div, seconds: f32) -> Div {
    if crate::motion::reduced() {
        d
    } else {
        d.animation(crate::motion::fade_in(seconds))
    }
}
