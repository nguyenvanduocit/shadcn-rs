//! Sheet widget for an app response.

use super::widget_skeletons::{action, card, column, heading, line, row, toggle};
use crate::agents::parts::Latest;
use crate::commerce::parts::windowed;
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Computed, Element};
use gui::{Role, TextField};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetWidgetRow {
    /// id value.
    pub id: String,
    /// cells value.
    pub cells: std::collections::BTreeMap<String, String>,
}
impl SheetWidgetRow {
    setters!(id: String, cells: std::collections::BTreeMap<String, String>);
}

/// Data for the widget.
#[derive(Clone, Debug, Default)]
pub struct SheetWidgetColumn {
    /// id value.
    pub id: String,
    /// header value.
    pub header: String,
    /// kind value.
    pub kind: SheetWidgetCellKind,
    /// compute value.
    pub compute: Option<SheetWidgetCompute>,
    /// total value.
    pub total: bool,
    /// width value.
    pub width: Option<f32>,
}
impl SheetWidgetColumn {
    setters!(id: String, header: String, kind: SheetWidgetCellKind, compute: Option<SheetWidgetCompute>, total: bool, width: Option<f32>);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetWidgetChange {
    /// row id value.
    pub row_id: String,
    /// column id value.
    pub column_id: String,
    /// from value.
    pub from: Option<String>,
    /// to value.
    pub to: Option<String>,
}
impl SheetWidgetChange {
    setters!(row_id: String, column_id: String, from: Option<String>, to: Option<String>);
}
type SheetSubmit = (Vec<SheetWidgetChange>, Vec<SheetWidgetRow>);

/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SheetWidgetProps {
    /// title setting.
    pub title: String,
    /// columns setting.
    pub columns: Vec<SheetWidgetColumn>,
    /// default rows setting.
    pub default_rows: Vec<SheetWidgetRow>,
    /// base rows setting.
    pub base_rows: Option<Vec<SheetWidgetRow>>,
    /// currency setting.
    pub currency: String,
    /// locale setting.
    pub locale: String,
    /// formulas setting.
    pub formulas: bool,
    /// addable setting.
    pub addable: bool,
    /// on rows change setting.
    pub on_rows_change: Option<Callback<Vec<SheetWidgetRow>, ()>>,
    /// on submit setting.
    pub on_submit: Option<Callback<SheetSubmit, ()>>,
    /// submit label setting.
    pub submit_label: String,
    /// undo label setting.
    pub undo_label: String,
}
impl Default for SheetWidgetProps {
    fn default() -> Self {
        Self {
            title: "Worksheet".to_owned(),
            columns: Default::default(),
            default_rows: Default::default(),
            base_rows: Default::default(),
            currency: "USD".to_owned(),
            locale: "en".to_owned(),
            formulas: Default::default(),
            addable: Default::default(),
            on_rows_change: None,
            on_submit: None,
            submit_label: "Send changes".to_owned(),
            undo_label: "Undo all".to_owned(),
        }
    }
}
impl SheetWidgetProps {
    setters!(title: String, columns: Vec<SheetWidgetColumn>, default_rows: Vec<SheetWidgetRow>, base_rows: Option<Vec<SheetWidgetRow>>, currency: String, locale: String, formulas: bool, addable: bool, submit_label: String, undo_label: String);
    /// Install the on rows change handler.
    #[must_use]
    pub fn on_rows_change(mut self, f: impl Fn(Vec<SheetWidgetRow>) + 'static) -> Self {
        self.on_rows_change = Some(Callback::new(f));
        self
    }
    /// Install the on submit handler.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn((Vec<SheetWidgetChange>, Vec<SheetWidgetRow>)) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }
}

/// A pure calculation of a display cell from its row.
#[derive(Clone)]
pub struct SheetWidgetCompute(std::rc::Rc<dyn Fn(&SheetWidgetRow) -> String>);

impl SheetWidgetCompute {
    /// Create a calculation that depends only on the row it is given.
    pub fn new(f: impl Fn(&SheetWidgetRow) -> String + 'static) -> Self {
        Self(std::rc::Rc::new(f))
    }
}

impl std::fmt::Debug for SheetWidgetCompute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SheetWidgetCompute")
    }
}

impl PartialEq for SheetWidgetCompute {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Representation of an editable cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetWidgetCellKind {
    /// Arbitrary text.
    #[default]
    Text,
    /// A finite number.
    Number,
    /// A number displayed in the sheet currency.
    Currency,
}

/// Build the sheet widget.
pub fn sheet_widget<M>(props: impl IntoValue<SheetWidgetProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let rows = Signal::new(gui::untrack(|| p.with(|p| p.default_rows.clone())));
        let baseline = move || p.with(|p| p.base_rows.as_ref().unwrap_or(&p.default_rows).clone());
        let editor = Signal::new(None::<(String, String)>);
        let focus = Signal::new(None::<(String, String)>);
        let error = Signal::new(None::<String>);
        let draft = TextField::new("");
        let next = Signal::new(0_u64);
        let report = move |data: Vec<SheetWidgetRow>| {
            rows.set(data.clone());
            if let Some(f) = source.now(|p| p.on_rows_change.clone()) {
                let _ = f.call(data);
            }
        };
        let submit_guard = crate::evals::scores_parts::OnePress::new(move || rows.get());
        let changes = move || {
            let base = baseline();
            let rows = rows.get();
            p.with(|p| {
                rows.iter()
                    .flat_map(|r| {
                        let previous = base.iter().find(|b| b.id == r.id);
                        p.columns.iter().filter(|c| c.compute.is_none()).filter_map(move |col| {
                            let from = previous.and_then(|r| r.cells.get(&col.id)).cloned();
                            let to = r.cells.get(&col.id).cloned();
                            (from != to).then(|| SheetWidgetChange {
                                row_id: r.id.clone(),
                                column_id: col.id.clone(),
                                from,
                                to,
                            })
                        })
                    })
                    .collect::<Vec<_>>()
            })
        };
        let change = move |row: &str, col: &str, value: String| -> bool {
            let columns = source.now(|p| p.columns.clone());
            let Some(column) = columns.iter().find(|c| c.id == col && c.compute.is_none()) else {
                return false;
            };
            let mut next = rows.get_untracked();
            let Some(row) = next.iter_mut().find(|r| r.id == row) else {
                return false;
            };
            let value = if value.trim().is_empty() {
                None
            } else if column.kind != SheetWidgetCellKind::Text {
                let parsed = match value.trim().strip_prefix('=').filter(|_| source.now(|p| p.formulas)) {
                    Some(formula) => crate::generative_ui::evaluate_formula(formula, &Default::default()).ok(),
                    None => value.trim().parse::<f64>().ok(),
                };
                let Some(number) = parsed.filter(|n| n.is_finite()) else {
                    error.set(Some("Enter a valid number".into()));
                    return false;
                };
                Some(number.to_string())
            } else {
                Some(value)
            };
            if let Some(value) = value {
                row.cells.insert(col.to_owned(), value);
            } else {
                row.cells.remove(col);
            }
            report(next);
            error.set(None);
            true
        };
        let begin = move |r: String, c: String, replace: Option<String>| {
            if !p.with(|p| p.columns.iter().any(|col| col.id == c && col.compute.is_none())) {
                return;
            }
            let initial = replace
                .or_else(|| {
                    rows.with_untracked(|rows| {
                        rows.iter()
                            .find(|row| row.id == r)
                            .and_then(|row| row.cells.get(&c))
                            .cloned()
                    })
                })
                .unwrap_or_default();
            draft.set_text(initial);
            error.set(None);
            editor.set(Some((r, c)));
            draft.focus.focus();
        };
        let navigate = move |cell: (String, String), key: NamedKey, backwards: bool, corners: bool| {
            let rows = rows.get_untracked();
            let ids = p.with(|p| p.columns.iter().map(|c| c.id.clone()).collect::<Vec<_>>());
            let r = rows.iter().position(|r| r.id == cell.0).unwrap_or_default();
            let c = ids.iter().position(|id| *id == cell.1).unwrap_or_default();
            let (r, c) = match key {
                NamedKey::ArrowUp => (r.saturating_sub(1), c),
                NamedKey::Enter if backwards => (r.saturating_sub(1), c),
                NamedKey::ArrowDown | NamedKey::Enter => (r.saturating_add(1).min(rows.len().saturating_sub(1)), c),
                NamedKey::ArrowLeft => (r, c.saturating_sub(1)),
                NamedKey::ArrowRight => (r, c.saturating_add(1).min(ids.len().saturating_sub(1))),
                NamedKey::Home => (if corners { 0 } else { r }, 0),
                NamedKey::End => (
                    if corners { rows.len().saturating_sub(1) } else { r },
                    ids.len().saturating_sub(1),
                ),
                NamedKey::Tab if backwards && c == 0 => (r.saturating_sub(1), ids.len().saturating_sub(1)),
                NamedKey::Tab if backwards => (r, c.saturating_sub(1)),
                NamedKey::Tab if c.saturating_add(1) >= ids.len() => {
                    (r.saturating_add(1).min(rows.len().saturating_sub(1)), 0)
                }
                NamedKey::Tab => (r, c.saturating_add(1)),
                _ => return,
            };
            if let Some((r, c)) = rows.get(r).zip(ids.get(c)) {
                focus.set(Some((r.id.clone(), c.clone())));
            }
        };
        let value = move |row: SheetWidgetRow, col: &SheetWidgetColumn| {
            if let Some(calc) = &col.compute {
                return (calc.0)(&row);
            }
            row.cells.get(&col.id).cloned().unwrap_or_default()
        };
        card("sheet-widget")
            .child(heading(move || p.with(|p| p.title.clone())))
            .child(
                column()
                    .role(Role::Grid)
                    .aria_label(move || p.with(|p| p.title.clone()))
                    .child(row().role(Role::Row).child(each(
                        move || p.with(|p| p.columns.clone()),
                        |c| c.id.clone(),
                        |item| {
                            heading(move || {
                                item.with_item(|c| {
                                    if c.compute.is_some() {
                                        format!("ƒ {}", c.header)
                                    } else {
                                        c.header.clone()
                                    }
                                })
                            })
                            .role(Role::ColumnHeader)
                        },
                    )))
                    .child(windowed(
                        38.0,
                        320.0,
                        Computed::new(move || rows.get()),
                        |r| r.id.clone(),
                        move |item| {
                            row().role(Role::Row).child(each(
                                move || p.with(|p| p.columns.clone()),
                                |c| c.id.clone(),
                                move |col| {
                                    let pair = Signal::new((item.with_untracked(|r| r.id.clone()), col.key()));
                                    let current = col;
                                    let row_item = item;
                                    let width = col;
                                    let handle = gui::FocusHandle::new();
                                    let _restore = gui::watch(
                                        move || focus.get().as_ref() == Some(&pair.get()),
                                        move |on, _| {
                                            if *on {
                                                handle.focus();
                                            }
                                        },
                                    );
                                    toggle(
                                        "sheet-widget-cell",
                                        move || {
                                            let words = col.with_item(|c| {
                                                let v = value(row_item.get(), c);
                                                if c.kind == SheetWidgetCellKind::Currency {
                                                    v.parse::<f64>().ok().map_or(v, |n| {
                                                        p.with(|p| {
                                                            crate::generative_ui::parts::format_money(n, &p.currency)
                                                        })
                                                    })
                                                } else {
                                                    v
                                                }
                                            });
                                            if words.is_empty() { "—".into() } else { words }
                                        },
                                        move || focus.get().as_ref() == Some(&pair.get()),
                                        move || {
                                            let (r, c) = pair.get_untracked();
                                            focus.set(Some((r.clone(), c.clone())));
                                            begin(r, c, None);
                                        },
                                    )
                                    .track_focus(handle)
                                    .role(Role::Cell)
                                    .tab_stop(move || {
                                        focus.get().as_ref().map_or_else(
                                            || {
                                                rows.with(|r| {
                                                    r.first().is_some_and(|r| r.id == pair.with(|p| p.0.clone()))
                                                }) && p.with(|p| {
                                                    p.columns
                                                        .first()
                                                        .is_some_and(|c| c.id == pair.with(|p| p.1.clone()))
                                                })
                                            },
                                            |key| pair.with(|pair| pair == key),
                                        )
                                    })
                                    .width(move || width.with_item(|c| c.width.unwrap_or(120.0)).max(40.0))
                                    .aria_label(move || current.with_item(|c| c.header.clone()))
                                    .on_key_down(move |event| {
                                        let (r, c) = pair.get_untracked();
                                        match &event.key {
                                            Key::Named(NamedKey::F2 | NamedKey::Enter) => begin(r, c, None),
                                            Key::Named(NamedKey::Delete) => {
                                                change(&r, &c, String::new());
                                            }
                                            Key::Named(
                                                k @ (NamedKey::ArrowUp
                                                | NamedKey::ArrowDown
                                                | NamedKey::ArrowLeft
                                                | NamedKey::ArrowRight
                                                | NamedKey::Home
                                                | NamedKey::End),
                                            ) => navigate((r, c), *k, event.modifiers.shift, event.modifiers.control),
                                            Key::Character(_)
                                                if !event.modifiers.command
                                                    && !event.modifiers.control
                                                    && !event.modifiers.alt =>
                                            {
                                                let Some(text) = event.text.clone() else {
                                                    return false;
                                                };
                                                begin(r, c, Some(text));
                                            }
                                            _ => return false,
                                        }
                                        true
                                    })
                                },
                            ))
                        },
                    ))
                    .child(row().child(each(
                        move || p.with(|p| p.columns.iter().filter(|c| c.total).cloned().collect::<Vec<_>>()),
                        |c| c.id.clone(),
                        move |col| {
                            line(move || {
                                col.with_item(|c| {
                                    let total = rows.with(|rows| {
                                        rows.iter()
                                            .cloned()
                                            .filter_map(|r| value(r, c).parse::<f64>().ok())
                                            .sum::<f64>()
                                    });
                                    format!("{} total: {total}", c.header)
                                })
                            })
                        },
                    ))),
            )
            .child(show(
                move || editor.get().is_some(),
                move || {
                    shadcn::input()
                        .named("sheet-widget-editor")
                        .field(draft)
                        .map(move |input| {
                            input.on_key_down(move |event| {
                                let Some((row, col)) = editor.get_untracked() else {
                                    return false;
                                };
                                match event.key {
                                    Key::Named(NamedKey::Escape) => {
                                        editor.set(None);
                                        error.set(None);
                                        focus.set(Some((row, col)));
                                    }
                                    Key::Named(key @ (NamedKey::Enter | NamedKey::Tab))
                                        if draft.edit.with_untracked(|e| e.preedit().is_none()) =>
                                    {
                                        if change(&row, &col, draft.text()) {
                                            editor.set(None);
                                            navigate((row, col), key, event.modifiers.shift, false);
                                        }
                                    }
                                    _ => return false,
                                }
                                true
                            })
                        })
                },
            ))
            .child(super::widget_skeletons::status("sheet-widget-error", move || {
                error.get()
            }))
            .child(show(
                move || p.with(|p| p.addable),
                move || {
                    action(
                        "sheet-widget-add",
                        || "Add row".into(),
                        move || {
                            let mut data = rows.get_untracked();
                            let id = loop {
                                let n = next.get_untracked();
                                next.set(n.wrapping_add(1));
                                let id = format!("sheet-row-{n}");
                                if !data.iter().any(|r| r.id == id) && !baseline().iter().any(|r| r.id == id) {
                                    break id;
                                }
                            };
                            data.push(SheetWidgetRow::default().id(id));
                            report(data);
                        },
                    )
                },
            ))
            .child(show(
                move || p.with(|p| p.on_submit.is_some()) && !changes().is_empty(),
                move || {
                    row()
                        .child(line(move || format!("{} changed cells", changes().len())))
                        .child(action(
                            "sheet-widget-undo",
                            move || p.with(|p| p.undo_label.clone()),
                            move || report(baseline()),
                        ))
                        .child(action(
                            "sheet-widget-submit",
                            move || p.with(|p| p.submit_label.clone()),
                            move || {
                                let changes = changes();
                                if !changes.is_empty()
                                    && let Some(f) = source.now(|p| p.on_submit.clone())
                                    && submit_guard.take()
                                {
                                    let _ = f.call((changes, rows.get_untracked()));
                                }
                            },
                        ))
                },
            ))
            .into_element()
    })
    .into_element()
}

impl PartialEq for SheetWidgetColumn {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.header == other.header
            && self.kind == other.kind
            && self.compute == other.compute
            && self.total == other.total
            && self.width.map(f32::to_bits) == other.width.map(f32::to_bits)
    }
}

impl Eq for SheetWidgetColumn {}
