//! Confusion matrix: a classifier's counts, rows the actual class and columns the predicted one
//! (`matrix[actual][predicted]`). Every cell is tinted on one sequential ramp by its share of the row (of the column
//! under precision), so a row reads the same at any volume; the diagonal carries a hairline ring so correct cells read
//! without colour. Row and column totals carry recall and precision; the largest off diagonal cell is named above
//! the matrix as the confusion to read first, and pressing it drills in. Pressing a cell (or Enter or Space on it)
//! opens the cases behind it in a polite live region; Escape closes them.
//!
//! The matrix is a grid with one tab stop and roving focus: arrows move (mirrored right to left), Home and End go to
//! the row's ends. Every cell is named in full: actual and predicted class, count, share and whether it is correct.
//! No motion: pointing crosshairs the two classes at once.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Callback, Color, Computed, Element, Icon, Key, Live, NamedKey, Role, Signal, Toggled, div, icon, text, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::scores_parts::{OnePress, keys};
use crate::data::group_number;
use crate::data::parts::{chart_color, fl, now, px32};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// What a cell shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ConfusionNormalize {
    /// The count.
    #[default]
    Count,
    /// The share of the actual class (the row).
    Recall,
    /// The share of the predicted class (the column).
    Precision,
}

impl ConfusionNormalize {
    const ALL: [Self; 3] = [Self::Count, Self::Recall, Self::Precision];

    const fn label(self) -> &'static str {
        match self {
            Self::Count => "Counts",
            Self::Recall => "Recall",
            Self::Precision => "Precision",
        }
    }
}

/// One case behind a cell.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ConfusionExample {
    /// Unique id.
    pub id: String,
    /// The case's text.
    pub text: String,
    /// The model's confidence, 0 to 1.
    pub confidence: Option<f64>,
    /// A note on why it went this way.
    pub note: Option<String>,
}

impl ConfusionExample {
    /// Case `id` reading `text`.
    #[must_use]
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            confidence: None,
            note: None,
        }
    }
    setters!(confidence: Option<f64>, note: Option<String>);
}

/// A confusion matrix's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ConfusionMatrixProps {
    /// Class names, the same order for rows and columns.
    pub labels: Vec<String>,
    /// `matrix[actual][predicted]` counts.
    pub matrix: Vec<Vec<u64>>,
    /// The cases behind cells, keyed by `(actual, predicted)`.
    pub examples: Vec<((usize, usize), Vec<ConfusionExample>)>,
    /// What a cell shows, controlled.
    pub normalize: Option<ConfusionNormalize>,
    /// What a cell shows first when the matrix keeps it.
    pub default_normalize: ConfusionNormalize,
    /// Told when the reader picks what cells show.
    pub on_normalize_change: Option<Callback<ConfusionNormalize>>,
    /// The drilled cell, controlled: `Some(None)` is none.
    pub selected: Option<Option<(usize, usize)>>,
    /// The drilled cell first when the matrix keeps it.
    pub default_selected: Option<(usize, usize)>,
    /// Told when the drilled cell changes.
    pub on_selected_change: Option<Callback<Option<(usize, usize)>>>,
    /// A static skeleton at the final size.
    pub loading: bool,
    /// Why the matrix failed to load.
    pub error: Option<String>,
    /// Shows a retry beside the error.
    pub on_retry: Option<Callback<()>>,
    /// What the empty matrix says.
    pub empty_text: Option<String>,
}

impl ConfusionMatrixProps {
    /// A matrix of `labels` and `matrix[actual][predicted]` counts.
    #[must_use]
    pub fn new(labels: Vec<String>, matrix: Vec<Vec<u64>>) -> Self {
        Self {
            labels,
            matrix,
            ..Self::default()
        }
    }
    setters!(
        examples: Vec<((usize, usize), Vec<ConfusionExample>)>,
        default_normalize: ConfusionNormalize,
        default_selected: Option<(usize, usize)>,
        loading: bool,
        error: Option<String>,
        empty_text: Option<String>
    );

    /// Control what cells show.
    #[must_use]
    pub fn normalize(mut self, v: ConfusionNormalize) -> Self {
        self.normalize = Some(v);
        self
    }

    /// Control the drilled cell.
    #[must_use]
    pub fn selected(mut self, v: Option<(usize, usize)>) -> Self {
        self.selected = Some(v);
        self
    }

    /// Tell `f` what cells show when the reader picks it.
    #[must_use]
    pub fn on_normalize_change(mut self, f: impl Fn(ConfusionNormalize) + 'static) -> Self {
        self.on_normalize_change = Some(Callback::new(f));
        self
    }

    /// Tell `f` the drilled cell when it changes.
    #[must_use]
    pub fn on_selected_change(mut self, f: impl Fn(Option<(usize, usize)>) + 'static) -> Self {
        self.on_selected_change = Some(Callback::new(f));
        self
    }

    /// Show a retry beside the error, calling `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The number of classes.
    #[must_use]
    pub fn size(&self) -> usize {
        self.labels.len()
    }

    /// The count at `(actual, predicted)`.
    #[must_use]
    pub fn at(&self, a: usize, p: usize) -> u64 {
        self.matrix.get(a).and_then(|r| r.get(p)).copied().unwrap_or(0)
    }

    /// Cases of actual class `a`.
    #[must_use]
    pub fn row_total(&self, a: usize) -> u64 {
        (0..self.size()).map(|p| self.at(a, p)).sum()
    }

    /// Cases predicted as `p`.
    #[must_use]
    pub fn column_total(&self, p: usize) -> u64 {
        (0..self.size()).map(|a| self.at(a, p)).sum()
    }

    /// Every case.
    #[must_use]
    pub fn total(&self) -> u64 {
        (0..self.size()).map(|a| self.row_total(a)).sum()
    }

    /// Correct cases over every case, if there are any.
    #[must_use]
    pub fn accuracy(&self) -> Option<f64> {
        let t = self.total();
        (t > 0).then(|| u64f((0..self.size()).map(|i| self.at(i, i)).sum()) / u64f(t))
    }

    /// The largest off diagonal cell with any cases: the confusion to read first.
    #[must_use]
    pub fn most_confused(&self) -> Option<(usize, usize)> {
        let mut best: Option<(usize, usize, u64)> = None;
        for a in 0..self.size() {
            for p in 0..self.size() {
                let n = self.at(a, p);
                if a != p && n > 0 && best.is_none_or(|b| n > b.2) {
                    best = Some((a, p, n));
                }
            }
        }
        best.map(|(a, p, _)| (a, p))
    }

    /// The cell's share under `norm`: of its row (count and recall) or of its column (precision).
    fn share(&self, a: usize, p: usize, norm: ConfusionNormalize) -> Option<f64> {
        let whole = match norm {
            ConfusionNormalize::Precision => self.column_total(p),
            _ => self.row_total(a),
        };
        (whole > 0).then(|| u64f(self.at(a, p)) / u64f(whole))
    }

    fn label(&self, i: usize) -> String {
        self.labels.get(i).cloned().unwrap_or_default()
    }

    fn examples_of(&self, cell: (usize, usize)) -> Vec<ConfusionExample> {
        self.examples
            .iter()
            .find(|(k, _)| *k == cell)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }

    /// The full name of a cell.
    fn spoken(&self, a: usize, p: usize, norm: ConfusionNormalize) -> String {
        let n = self.at(a, p);
        let share = self
            .share(a, p, norm)
            .map(pct_text)
            .unwrap_or_else(|| "no cases".to_owned());
        let of = if norm == ConfusionNormalize::Precision {
            "of predicted"
        } else {
            "of actual"
        };
        format!(
            "Actual {}, predicted {}: {} {}, {share} {of}, {}",
            self.label(a),
            self.label(p),
            group_number(u64f(n), 0),
            if n == 1 { "case" } else { "cases" },
            if a == p { "correct" } else { "incorrect" }
        )
    }
}

/// A count as a float.
fn u64f(n: u64) -> f64 {
    u32::try_from(n).map_or_else(|_| fl(usize::try_from(n).unwrap_or(usize::MAX)), f64::from)
}

/// A share as a percent: `80.9%`, `82%`.
fn pct_text(v: f64) -> String {
    let p = v * 100.0;
    if (p - p.round()).abs() < 0.05 {
        format!("{p:.0}%")
    } else {
        format!("{p:.1}%")
    }
}

/// The tint of a share on the ramp from the card to the first chart colour.
fn tint(t: &ChatcnTokens, share: f64) -> Color {
    let k = px32(share.clamp(0.0, 1.0));
    if share <= 0.0 {
        t.fill
    } else {
        t.card.mix_oklab(chart_color(t, 1), 0.08 + 0.62 * k)
    }
}

/// Selects a cell `(actual, predicted)`, or none.
type Select = Rc<dyn Fn(Option<(usize, usize)>)>;

/// A confusion matrix of `props` (a value or a closure; every field may change while mounted).
pub fn confusion_matrix<M>(props: impl IntoValue<ConfusionMatrixProps, M>) -> Element {
    let source = Rc::new(props.into_value());
    once::component(move || {
        let c = use_chatcn();
        let src = source.clone();
        let data = Computed::new(move || crate::read(&src));
        let own_norm = Signal::new(gui::untracked(|| data.with(|p| p.default_normalize)));
        let norm = Computed::new(move || data.with(|p| p.normalize).unwrap_or_else(|| own_norm.get()));
        let own_sel = Signal::new(gui::untracked(|| data.with(|p| p.default_selected)));
        let selected = Computed::new(move || {
            let n = data.with(ConfusionMatrixProps::size);
            data.with(|p| p.selected)
                .unwrap_or_else(|| own_sel.get())
                .filter(|(a, p)| *a < n && *p < n)
        });
        // An uncontrolled drill follows its classes by name when the labels change, and goes when they are gone.
        let names = Signal::new(gui::untracked(|| data.with(|p| p.labels.clone())));
        let _ = gui::watch(
            move || data.with(|p| p.labels.clone()),
            move |labels, _| {
                let before = names.get_untracked();
                if let Some((a, p)) = own_sel.get_untracked() {
                    let find = |i: usize| before.get(i).and_then(|n| labels.iter().position(|l| l == n));
                    own_sel.set(find(a).zip(find(p)));
                }
                names.set(labels.clone());
            },
        );
        let active: Signal<Option<(usize, usize)>> = Signal::new(None);
        let hover: Signal<Option<(usize, usize)>> = Signal::new(None);
        let s2 = source.clone();
        let select: Select = Rc::new(move |v| {
            let p = now(&s2);
            if p.selected.is_none() {
                own_sel.set(v);
            }
            if let Some(f) = p.on_selected_change {
                let _ = f.call(v);
            }
        });
        let s3 = source.clone();
        let pick_norm: Rc<dyn Fn(ConfusionNormalize)> = Rc::new(move |v| {
            let p = now(&s3);
            if p.normalize.is_none() {
                own_norm.set(v);
            }
            if let Some(f) = p.on_normalize_change {
                let _ = f.call(v);
            }
        });
        let state = move || {
            data.with(|p| {
                if p.loading {
                    0
                } else if p.error.is_some() {
                    1
                } else if p.size() == 0 || p.total() == 0 {
                    2
                } else {
                    3
                }
            })
        };
        let s4 = source;
        let sel2 = select.clone();
        div()
            .named("confusion-matrix")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(14.0)
            .width(pct(100.0))
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Between)
                    .flex_wrap(true)
                    .gap(12.0)
                    .child(
                        div()
                            .named("confusion-matrix-summary")
                            .display(Display::Flex)
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                            .child(
                                text_bound(move || {
                                    if state() == 3 {
                                        data.with(|p| p.accuracy().map(|a| format!("{} accuracy", pct_text(a))))
                                            .unwrap_or_default()
                                    } else {
                                        "Confusion matrix".to_owned()
                                    }
                                })
                                .font_weight(600)
                                .text_color(move || c.get().fg),
                            )
                            .child(text_bound(move || {
                                if state() == 3 {
                                    data.with(|p| {
                                        format!(" on {} cases, {} classes", group_number(u64f(p.total()), 0), p.size())
                                    })
                                } else {
                                    String::new()
                                }
                            })),
                    )
                    .child(norm_control(c, norm, pick_norm, move || state() != 3)),
            )
            .child(show(
                move || state() == 3 && data.with(|p| p.most_confused().is_some()),
                move || {
                    let select = sel2.clone();
                    let i = Interaction::new();
                    div()
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .gap(4.0)
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted)
                        .child(text("Most confused:"))
                        .child(
                            text_bound(move || {
                                data.with(|p| {
                                    p.most_confused()
                                        .map(|(a, b)| format!("{} read as {}", p.label(a), p.label(b)))
                                        .unwrap_or_default()
                                })
                            })
                            .named("confusion-matrix-most-confused")
                            .interaction(i)
                            .role(Role::Button)
                            .focusable()
                            .cursor(Cursor::Pointer)
                            .underline(true)
                            .text_color(move || c.get().fg)
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| {
                                let m = gui::untracked(|| data.with(ConfusionMatrixProps::most_confused));
                                select(m);
                            }),
                        )
                        .child(text_bound(move || {
                            data.with(|p| {
                                p.most_confused()
                                    .map(|(a, b)| {
                                        let n = p.at(a, b);
                                        format!(
                                            "({} cases, {} of {})",
                                            group_number(u64f(n), 0),
                                            p.share(a, b, ConfusionNormalize::Recall)
                                                .map(pct_text)
                                                .unwrap_or_default(),
                                            p.label(a)
                                        )
                                    })
                                    .unwrap_or_default()
                            })
                        }))
                },
            ))
            .child(show(move || state() == 0, move || skeleton(c, data)).or_else(move || {
                let s4 = s4.clone();
                let select = select.clone();
                show(move || state() == 1, move || error_block(c, data, s4.clone())).or_else(move || {
                    let select = select.clone();
                    show(
                        move || state() == 2,
                        move || {
                            div()
                                .named("confusion-matrix-empty")
                                .display(Display::Flex)
                                .justify_content(Justify::Center)
                                .padding(36.0)
                                .radius(move || c.get().radius.xl)
                                .background(move || c.get().card)
                                .text_size(13.0)
                                .text_color(move || c.get().fg_muted)
                                .child(text_bound(move || {
                                    data.with(|p| p.empty_text.clone()).unwrap_or_else(|| {
                                        "No predictions yet. Score a labeled set to fill the matrix.".to_owned()
                                    })
                                }))
                        },
                    )
                    .or_else(move || matrix(c, data, norm, selected, active, hover, select.clone()))
                })
            }))
            .into_element()
    })
    .into_element()
}

/// Counts, Recall, Precision as a segmented control; quiet while there is no matrix.
fn norm_control(
    c: ChatcnHandle,
    norm: Computed<ConfusionNormalize>,
    pick: Rc<dyn Fn(ConfusionNormalize)>,
    quiet: impl Fn() -> bool + Copy + 'static,
) -> gui::Div {
    div()
        .named("confusion-matrix-normalize")
        .role(Role::RadioGroup)
        .aria_label("Show")
        .display(Display::Flex)
        .gap(2.0)
        .padding(2.0)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().fill)
        .opacity(move || if quiet() { 0.6 } else { 1.0 })
        .children(ConfusionNormalize::ALL.into_iter().map(move |n| {
            let i = Interaction::new();
            let pick = pick.clone();
            let on = move || norm.get() == n;
            div()
                .named("confusion-matrix-normalize-option")
                .interaction(i)
                .role(Role::RadioButton)
                .focusable()
                .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
                .aria_label(n.label())
                .padding_x(10.0)
                .height(26.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .radius(move || c.get().radius.md)
                .text_size(12.0)
                .font_weight(500)
                .cursor(Cursor::Pointer)
                .text_color(move || if on() { c.get().fg } else { c.get().fg_muted })
                .background(move || on().then(|| c.get().bg))
                .border(1.0)
                .border_color(move || if on() { c.get().border } else { Color::TRANSPARENT })
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| pick(n))
                .child(text(n.label()))
        }))
}

const LABEL_W: f32 = 112.0;
const TOTAL_W: f32 = 72.0;
const CELL_H: f32 = 44.0;

/// The static skeleton: a four by four grid at the final cell size, still.
fn skeleton(c: ChatcnHandle, data: Computed<ConfusionMatrixProps>) -> gui::Div {
    let n = move || data.with(ConfusionMatrixProps::size).clamp(2, 8);
    div()
        .named("confusion-matrix-loading")
        .role(Role::ProgressIndicator)
        .aria_label("Loading")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .padding_left(LABEL_W)
        .padding_right(TOTAL_W)
        .child(each(
            move || (0..n()).map(|i| u32::try_from(i).unwrap_or(0)).collect::<Vec<_>>(),
            |i| *i,
            move |_| {
                div().display(Display::Flex).gap(4.0).child(each(
                    move || (0..n()).map(|i| u32::try_from(i).unwrap_or(0)).collect::<Vec<_>>(),
                    |i| *i,
                    move |_| {
                        div()
                            .flex_grow(1.0)
                            .flex_basis(0.0)
                            .height(CELL_H)
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().fill)
                    },
                ))
            },
        ))
}

fn error_block(
    c: ChatcnHandle,
    data: Computed<ConfusionMatrixProps>,
    source: Rc<gui::value::Value<ConfusionMatrixProps>>,
) -> gui::Div {
    // One retry per error: the next press waits until the error or loading changes.
    let retry = OnePress::new(move || data.with(|p| (p.error.clone(), p.loading)));
    div()
        .named("confusion-matrix-error")
        .role(Role::Alert)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .gap(10.0)
        .padding(32.0)
        .radius(move || c.get().radius.xl)
        .background(move || c.get().card)
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
        .child(
            div()
                .icon_size(16.0)
                .text_color(move || c.get().status.red.fg)
                .child(icon(Icon::CircleAlert).aria_hidden(true)),
        )
        .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())))
        .child(show(
            move || data.with(|p| p.on_retry.is_some()),
            move || {
                let source = source.clone();
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("confusion-matrix-retry")
                    .child(icon(Icon::RotateCw).aria_hidden(true))
                    .child("Run again")
                    .disabled(move || retry.held())
                    .on_click(move |_| {
                        retry.run(|| {
                            if let Some(f) = now(&source).on_retry {
                                let _ = f.call(());
                            }
                        });
                    })
            },
        ))
}

fn matrix(
    c: ChatcnHandle,
    data: Computed<ConfusionMatrixProps>,
    norm: Computed<ConfusionNormalize>,
    selected: Computed<Option<(usize, usize)>>,
    active: Signal<Option<(usize, usize)>>,
    hover: Signal<Option<(usize, usize)>>,
    select: Select,
) -> gui::Div {
    let direction = ::primitives::direction::use_direction(None);
    let class_keys = move || data.with(|p| keys(p.labels.iter().map(String::as_str)));
    // The class a row or column of key `k` is now.
    let index_of = move |k: &(String, u32)| class_keys_index(data, k);
    let lit = move |i: usize, col: bool| {
        let pick = |x: Option<(usize, usize)>| x.map(|(a, p)| if col { p } else { a });
        pick(hover.get()) == Some(i) || pick(active.get()) == Some(i) || pick(selected.get()) == Some(i)
    };
    let n = move || data.with(ConfusionMatrixProps::size);
    let sel_key = select.clone();
    let keys_handler = move |e: &gui::KeyEvent| -> bool {
        let size = gui::untracked(n);
        if size == 0 {
            return false;
        }
        let rtl = gui::untracked(|| direction.get()) == gui::Direction::Rtl;
        let cur = active.get_untracked();
        let (a, p) = cur.unwrap_or((0, 0));
        let last = size.saturating_sub(1);
        let (left, right) = if rtl { (1_isize, -1_isize) } else { (-1, 1) };
        let next = match &e.key {
            Key::Named(NamedKey::ArrowLeft) => (a, p.saturating_add_signed(left).min(last)),
            Key::Named(NamedKey::ArrowRight) => (a, p.saturating_add_signed(right).min(last)),
            Key::Named(NamedKey::ArrowUp) => (a.saturating_sub(1), p),
            Key::Named(NamedKey::ArrowDown) => (a.saturating_add(1).min(last), p),
            Key::Named(NamedKey::Home) => (a, 0),
            Key::Named(NamedKey::End) => (a, last),
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                let cell = cur.unwrap_or((0, 0));
                let open = gui::untracked(|| selected.get()) == Some(cell);
                sel_key(if open { None } else { Some(cell) });
                active.set(Some(cell));
                return true;
            }
            Key::Named(NamedKey::Escape) => {
                if gui::untracked(|| selected.get()).is_none() {
                    return false;
                }
                sel_key(None);
                return true;
            }
            _ => return false,
        };
        active.set(Some(if cur.is_none() { (a, p) } else { next }));
        true
    };
    let grid_i = Interaction::new();
    let _ = gui::watch(
        move || grid_i.focused(),
        move |&on, _| {
            if on && active.get_untracked().is_none() {
                active.set(Some(gui::untracked(|| selected.get()).unwrap_or((0, 0))));
            } else if !on {
                active.set(None);
            }
        },
    );
    let col_head = move |k: (String, u32)| {
        let k2 = k.clone();
        let at = Computed::new(move || index_of(&k2));
        let i = move || at.get();
        div()
            .role(Role::ColumnHeader)
            .flex_grow(1.0)
            .flex_basis(0.0)
            .min_width(0.0)
            .text_align(TextAlign::Center)
            .text_size(12.0)
            .line_clamp(1)
            .font_weight(move || if lit(i(), true) { 600 } else { 400 })
            .text_color(move || if lit(i(), true) { c.get().fg } else { c.get().fg_muted })
            .child(text(k.0))
    };
    let total_line = move |top: String, bottom: String, strong: bool| {
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .align_items(Align::Center)
            .gap(2.0)
            .tabular_nums(true)
            .child(
                text(top)
                    .text_size(13.0)
                    .font_weight(if strong { 600 } else { 400 })
                    .text_color(move || c.get().fg),
            )
            .child(text(bottom).text_size(11.5).text_color(move || c.get().fg_muted))
    };
    let sel_cells = select.clone();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .child(
            div()
                .named("confusion-matrix-grid")
                .interaction(grid_i)
                .role(Role::Grid)
                .focusable()
                .aria_label(move || {
                    Some(match active.get() {
                        Some((a, p)) => data.with(|d| d.spoken(a, p, norm.get())),
                        None => "Confusion matrix".to_owned(),
                    })
                })
                .aria_row_count(move || n().saturating_add(2))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .radius(move || c.get().radius.md)
                .ring(move || {
                    grid_i
                        .focus_visible()
                        .then(|| Ring::new(2.0, c.get().accent).offset(4.0))
                })
                .on_key_down(keys_handler)
                .on_hover(move |on| {
                    if !on {
                        hover.set(None);
                    }
                })
                // Column headers.
                .child(
                    div()
                        .role(Role::Row)
                        .display(Display::Flex)
                        .align_items(Align::End)
                        .gap(4.0)
                        .child(
                            div()
                                .width(LABEL_W)
                                .flex_shrink(0.0)
                                .text_size(11.5)
                                .text_color(move || c.get().fg_muted)
                                .child(text("Actual ↓"))
                                .child(text("Predicted →")),
                        )
                        .child(div().flex_grow(1.0).display(Display::Flex).gap(4.0).child(each(
                            class_keys,
                            Clone::clone,
                            move |row| col_head(row.key()),
                        )))
                        .child(
                            text("Total, recall")
                                .role(Role::ColumnHeader)
                                .width(TOTAL_W)
                                .flex_shrink(0.0)
                                .text_align(TextAlign::Right)
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                        ),
                )
                // Body rows.
                .child(each(class_keys, Clone::clone, move |row| {
                    let k = row.key();
                    let k2 = k.clone();
                    let row_at = Computed::new(move || index_of(&k2));
                    let a = move || row_at.get();
                    let select = sel_cells.clone();
                    div()
                        .role(Role::Row)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .child(
                            text(k.0)
                                .role(Role::RowHeader)
                                .width(LABEL_W)
                                .flex_shrink(0.0)
                                .line_clamp(1)
                                .text_size(12.5)
                                .font_weight(move || if lit(a(), false) { 600 } else { 400 })
                                .text_color(move || if lit(a(), false) { c.get().fg } else { c.get().fg_muted }),
                        )
                        .child(div().flex_grow(1.0).display(Display::Flex).gap(4.0).child(each(
                            class_keys,
                            Clone::clone,
                            move |col| {
                                let kp = col.key();
                                let col_at = Computed::new(move || index_of(&kp));
                                let p = move || col_at.get();
                                let cell = move || (a(), p());
                                let select = select.clone();
                                let share = move || data.with(|d| d.share(a(), p(), norm.get()));
                                div()
                                    .named("confusion-matrix-cell")
                                    .role(Role::Cell)
                                    .aria_label(move || Some(data.with(|d| d.spoken(a(), p(), norm.get()))))
                                    .aria_selected(move || Some(selected.get() == Some(cell())))
                                    .flex_grow(1.0)
                                    .flex_basis(0.0)
                                    .min_width(0.0)
                                    .height(CELL_H)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .justify_content(Justify::Center)
                                    .radius(move || c.get().radius.md)
                                    .cursor(Cursor::Pointer)
                                    .text_size(13.0)
                                    .tabular_nums(true)
                                    .background(move || {
                                        let t = c.get();
                                        Some(tint(&t, share().unwrap_or(0.0)))
                                    })
                                    .border(move || if a() == p() { 1.0 } else { 0.0 })
                                    .border_color(move || c.get().fg.opacity(0.25))
                                    .ring(move || {
                                        let t = c.get();
                                        let on = active.get() == Some(cell()) && grid_i.focused();
                                        let picked = selected.get() == Some(cell()) || hover.get() == Some(cell());
                                        (on || picked).then(|| {
                                            Ring::new(if on { 2.0 } else { 1.5 }, if on { t.accent } else { t.fg })
                                        })
                                    })
                                    .text_color(move || {
                                        let t = c.get();
                                        if data.with(|d| d.at(a(), p())) == 0 {
                                            t.fg_faint
                                        } else {
                                            t.fg
                                        }
                                    })
                                    .on_pointer_move(move |_| {
                                        if hover.get_untracked() != Some(cell()) {
                                            hover.set(Some(cell()));
                                        }
                                    })
                                    .on_click(move |_| {
                                        let me = cell();
                                        let open = gui::untracked(|| selected.get()) == Some(me);
                                        active.set(Some(me));
                                        select(if open { None } else { Some(me) });
                                    })
                                    .child(text_bound(move || {
                                        data.with(|d| match norm.get() {
                                            ConfusionNormalize::Count => group_number(u64f(d.at(a(), p())), 0),
                                            n => d.share(a(), p(), n).map(pct_text).unwrap_or_else(|| "–".to_owned()),
                                        })
                                    }))
                            },
                        )))
                        .child(
                            div()
                                .role(Role::Cell)
                                .width(TOTAL_W)
                                .flex_shrink(0.0)
                                .display(Display::Flex)
                                .justify_content(Justify::End)
                                .child(gui::component::dynamic_view(
                                    move || {
                                        data.with(|d| {
                                            (
                                                d.row_total(a()),
                                                d.share(a(), a(), ConfusionNormalize::Recall).map(f64::to_bits),
                                            )
                                        })
                                    },
                                    move |(t, r)| {
                                        total_line(
                                            group_number(u64f(*t), 0),
                                            r.map(|r| pct_text(f64::from_bits(r))).unwrap_or_else(|| "–".to_owned()),
                                            false,
                                        )
                                    },
                                )),
                        )
                }))
                // Column totals.
                .child(
                    div()
                        .named("confusion-matrix-totals")
                        .role(Role::Row)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .padding_top(4.0)
                        .child(
                            text("Total, precision")
                                .role(Role::RowHeader)
                                .width(LABEL_W)
                                .flex_shrink(0.0)
                                .text_size(11.5)
                                .text_color(move || c.get().fg_muted),
                        )
                        .child(div().flex_grow(1.0).display(Display::Flex).gap(4.0).child(each(
                            class_keys,
                            Clone::clone,
                            move |col| {
                                let kp = col.key();
                                let col_at = Computed::new(move || index_of(&kp));
                                let p = move || col_at.get();
                                div()
                                    .role(Role::Cell)
                                    .flex_grow(1.0)
                                    .flex_basis(0.0)
                                    .min_width(0.0)
                                    .child(gui::component::dynamic_view(
                                        move || {
                                            data.with(|d| {
                                                (
                                                    d.column_total(p()),
                                                    d.share(p(), p(), ConfusionNormalize::Precision).map(f64::to_bits),
                                                )
                                            })
                                        },
                                        move |(t, r)| {
                                            total_line(
                                                group_number(u64f(*t), 0),
                                                r.map(|r| pct_text(f64::from_bits(r)))
                                                    .unwrap_or_else(|| "–".to_owned()),
                                                false,
                                            )
                                        },
                                    ))
                            },
                        )))
                        .child(
                            div()
                                .role(Role::Cell)
                                .width(TOTAL_W)
                                .flex_shrink(0.0)
                                .display(Display::Flex)
                                .justify_content(Justify::End)
                                .child(gui::component::dynamic_view(
                                    move || data.with(|d| (d.total(), d.accuracy().map(f64::to_bits))),
                                    move |(t, r)| {
                                        total_line(
                                            group_number(u64f(*t), 0),
                                            r.map(|r| pct_text(f64::from_bits(r))).unwrap_or_else(|| "–".to_owned()),
                                            true,
                                        )
                                    },
                                )),
                        ),
                ),
        )
        .child(drill(c, data, selected, select))
}

/// The class index row `k` stands for now.
fn class_keys_index(data: Computed<ConfusionMatrixProps>, k: &(String, u32)) -> usize {
    data.with(|p| {
        p.labels
            .iter()
            .enumerate()
            .filter(|(_, l)| **l == k.0)
            .nth(usize::try_from(k.1).unwrap_or(usize::MAX))
            .map_or(usize::MAX, |(i, _)| i)
    })
}

/// The cases behind the drilled cell: a polite live region with a close button.
fn drill(
    c: ChatcnHandle,
    data: Computed<ConfusionMatrixProps>,
    selected: Computed<Option<(usize, usize)>>,
    select: Select,
) -> gui::Div {
    let cases = Computed::new(move || {
        selected
            .get()
            .map(|cell| data.with(|p| p.examples_of(cell)))
            .unwrap_or_default()
    });
    div()
        .named("confusion-matrix-drill-region")
        .role(Role::Region)
        .aria_label("Cases behind the cell")
        .aria_live(Live::Polite)
        .child(show(
            move || selected.get().is_some(),
            move || {
                let select = select.clone();
                div()
                    .named("confusion-matrix-drill")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .border_top(1.0)
                    .border_color(move || c.get().border)
                    .padding_top(12.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Between)
                            .gap(8.0)
                            .child(
                                div()
                                    .named("confusion-matrix-drill-title")
                                    .display(Display::Flex)
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg_muted)
                                    .child(
                                        text_bound(move || {
                                            selected
                                                .get()
                                                .map(|(a, p)| {
                                                    let n = data.with(|d| d.at(a, p));
                                                    format!(
                                                        "{} {}",
                                                        group_number(u64f(n), 0),
                                                        if n == 1 { "case" } else { "cases" }
                                                    )
                                                })
                                                .unwrap_or_default()
                                        })
                                        .font_weight(600)
                                        .text_color(move || c.get().fg),
                                    )
                                    .child(text_bound(move || {
                                        selected
                                            .get()
                                            .map(|(a, p)| {
                                                let shown = cases.with(Vec::len);
                                                data.with(|d| {
                                                    format!(
                                                        " labeled {}, predicted {}, showing {shown}",
                                                        d.label(a),
                                                        d.label(p)
                                                    )
                                                })
                                            })
                                            .unwrap_or_default()
                                    })),
                            )
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                    .named("confusion-matrix-close")
                                    .aria_label("Close the cases")
                                    .child(icon(Icon::X).aria_hidden(true))
                                    .on_click(move |_| select(None)),
                            ),
                    )
                    .child(each(
                        move || cases.with(|v| keys(v.iter().map(|e| e.id.as_str()))),
                        Clone::clone,
                        move |row| {
                            let k = row.key();
                            let e = Computed::new(move || {
                                cases.with(|v| {
                                    super::scores_parts::by_key(v, &k, |e| e.id.as_str())
                                        .cloned()
                                        .unwrap_or_default()
                                })
                            });
                            div()
                                .named("confusion-matrix-case")
                                .display(Display::Flex)
                                .justify_content(Justify::Between)
                                .gap(12.0)
                                .padding_y(10.0)
                                .border_bottom(1.0)
                                .border_color(move || c.get().border.opacity(0.6))
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .gap(3.0)
                                        .min_width(0.0)
                                        .child(
                                            text_bound(move || e.with(|e| e.text.clone()))
                                                .text_size(13.0)
                                                .text_color(move || c.get().fg),
                                        )
                                        .child(show(
                                            move || e.with(|e| e.note.is_some()),
                                            move || {
                                                text_bound(move || e.with(|e| e.note.clone().unwrap_or_default()))
                                                    .text_size(12.0)
                                                    .text_color(move || c.get().fg_muted)
                                            },
                                        )),
                                )
                                .child(show(
                                    move || e.with(|e| e.confidence.is_some()),
                                    move || {
                                        text_bound(move || {
                                            e.with(|e| {
                                                e.confidence
                                                    .map(|v| format!("{:.0}% sure", v * 100.0))
                                                    .unwrap_or_default()
                                            })
                                        })
                                        .flex_shrink(0.0)
                                        .text_size(12.0)
                                        .tabular_nums(true)
                                        .text_color(move || c.get().fg_muted)
                                    },
                                ))
                        },
                    ))
                    .child(show(
                        move || cases.with(Vec::is_empty),
                        move || {
                            text("No cases were attached to this cell.")
                                .padding_y(10.0)
                                .text_size(13.0)
                                .text_color(move || c.get().fg_muted)
                        },
                    ))
            },
        ))
}
