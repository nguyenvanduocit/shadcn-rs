//! Cell fill wave interaction.

use super::run_check::{column, note, phase, row};
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, div, text_bound};
use std::{
    collections::{BTreeMap, HashSet},
    time::Duration,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// One column in the result table.
pub struct CellFillColumn {
    /// Stable key.
    pub key: String,
    /// Header.
    pub label: String,
    /// Right-align the values.
    pub align_end: bool,
}
impl CellFillColumn {
    /// Build a left-aligned column.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            align_end: false,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// One pending or filled record.
pub struct CellFillRow {
    /// Stable row id.
    pub id: String,
    /// Row header.
    pub label: String,
    /// Values by column. An absent key and a null value both mean pending.
    pub cells: BTreeMap<String, Option<String>>,
}
impl CellFillRow {
    /// Build a record.
    pub fn new(id: impl Into<String>, label: impl Into<String>, cells: BTreeMap<String, Option<String>>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            cells,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
/// Address of a pending cell.
pub struct CellFillAddress {
    /// Row identity.
    pub row: String,
    /// Column key.
    pub column: String,
}
impl CellFillAddress {
    /// Compose an address without delimiter collisions.
    pub fn new(row: impl Into<String>, column: impl Into<String>) -> Self {
        Self {
            row: row.into(),
            column: column.into(),
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct CellFillWaveProps {
    /// columns setting.
    pub columns: Vec<CellFillColumn>,
    /// rows setting.
    pub rows: Vec<CellFillRow>,
    /// working setting.
    pub working: Option<Vec<CellFillAddress>>,
    /// label setting.
    pub label: String,
}
impl Default for CellFillWaveProps {
    fn default() -> Self {
        Self {
            columns: Default::default(),
            rows: Default::default(),
            working: Default::default(),
            label: "Company".into(),
        }
    }
}
impl CellFillWaveProps {
    setters!(columns: Vec<CellFillColumn>, rows: Vec<CellFillRow>, working: Option<Vec<CellFillAddress>>, label: String);
}

/// Build the cell fill wave.
pub fn cell_fill_wave<M>(props: impl IntoValue<CellFillWaveProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let columns = Computed::new(move || {
            p.with(|x| {
                let mut seen = HashSet::new();
                x.columns
                    .iter()
                    .rev()
                    .filter(|col| seen.insert(col.key.as_str()))
                    .cloned()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
            })
        });
        let rows = Computed::new(move || {
            p.with(|x| {
                let mut seen = HashSet::new();
                x.rows
                    .iter()
                    .rev()
                    .filter(|r| seen.insert(r.id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
            })
        });
        let counts = Computed::new(move || {
            rows.with(|rs| {
                columns.with(|cs| {
                    let mut first = None;
                    let mut done = 0usize;
                    for r in rs {
                        for col in cs {
                            if r.cells.get(&col.key).is_some_and(Option::is_some) {
                                done = done.saturating_add(1);
                            } else if first.is_none() {
                                first = Some(CellFillAddress::new(r.id.clone(), col.key.clone()));
                            }
                        }
                    }
                    (done, rs.len().saturating_mul(cs.len()), first)
                })
            })
        });
        let current = Computed::new(move || {
            p.with(|x| x.working.as_ref().map(|v| v.iter().cloned().collect::<HashSet<_>>()))
                .unwrap_or_else(|| counts.with(|x| x.2.clone().into_iter().collect()))
        });
        let rule = || {
            row()
                .role(Role::Row)
                .gap(0.0)
                .height(40.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
        };
        let width = move || {
            let n = columns.with(Vec::len).saturating_add(1);
            pct(100.0 / crate::generative_ui::parts::fcount(n))
        };
        column()
            .named("cell-fill-wave")
            .gap(6.0)
            .child(
                note(move || {
                    counts.with(|(done, total, _)| {
                        if *total == 0 {
                            "No cells".into()
                        } else if done == total {
                            format!("All {total} cells filled")
                        } else {
                            format!("{done} of {total} cells filled")
                        }
                    })
                })
                .named("cell-fill-wave-count")
                .role(Role::Status)
                .aria_live(gui::Live::Polite),
            )
            .child(super::context_pour::meter(
                || "Cells filled".to_owned(),
                move || counts.with(|(done, total, _)| format!("{done} of {total}")),
                move || {
                    counts.with(|x| {
                        (x.1 > 0).then(|| {
                            crate::generative_ui::parts::fcount(x.0) / crate::generative_ui::parts::fcount(x.1)
                        })
                    })
                },
                move || {
                    counts.with(|x| {
                        if x.1 == 0 {
                            0.0
                        } else {
                            crate::generative_ui::parts::fcount(x.0) / crate::generative_ui::parts::fcount(x.1)
                        }
                    })
                },
                move || c.get().accent,
            ))
            .child(
                column()
                    .role(Role::Table)
                    .aria_label(move || p.with(|x| x.label.clone()))
                    .gap(0.0)
                    .child(
                        rule()
                            .child(
                                div()
                                    .width(width)
                                    .role(Role::ColumnHeader)
                                    .padding_x(8.0)
                                    .child(note(move || p.with(|x| x.label.clone())).font_weight(650)),
                            )
                            .child(each(
                                move || columns.get(),
                                |col| col.key.clone(),
                                move |col| {
                                    div()
                                        .role(Role::ColumnHeader)
                                        .width(width)
                                        .padding_x(8.0)
                                        .child(note(move || col.with_item(|x| x.label.clone())).font_weight(600))
                                },
                            )),
                    )
                    .child(crate::commerce::parts::windowed(
                        40.0,
                        320.0,
                        rows,
                        |r| r.id.clone(),
                        move |record| {
                            rule()
                                .child(
                                    div().role(Role::RowHeader).width(width).padding_x(8.0).child(
                                        text_bound(move || record.with(|r| r.label.clone()))
                                            .font_weight(550)
                                            .truncate(true),
                                    ),
                                )
                                .child(each(
                                    move || columns.get(),
                                    |col| col.key.clone(),
                                    move |col| {
                                        let value = move || {
                                            record.with(|r| col.with_item(|x| r.cells.get(&x.key).cloned().flatten()))
                                        };
                                        let active = move || {
                                            value().is_none()
                                                && current.with(|v| {
                                                    record.with(|r| {
                                                        col.with_item(|x| {
                                                            v.contains(&CellFillAddress::new(
                                                                r.id.clone(),
                                                                x.key.clone(),
                                                            ))
                                                        })
                                                    })
                                                })
                                        };
                                        let (land, land_tick) =
                                            phase(value, Duration::from_millis(900), |_, next| next.is_some());
                                        let scan =
                                            crate::agents::parts::use_now(Duration::from_millis(32), move || {
                                                active() && !crate::motion::reduced()
                                            });
                                        let time = move || {
                                            land.get()
                                                .filter(|_| !crate::motion::reduced())
                                                .map_or(0.9, |at| land_tick.get().saturating_sub(at).as_secs_f32())
                                        };
                                        div()
                                            .named("cell-fill-wave-cell")
                                            .role(Role::Cell)
                                            .width(width)
                                            .height(39.0)
                                            .position(Position::Relative)
                                            .overflow(Overflow::Hidden)
                                            .padding_x(8.0)
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .justify_content(move || {
                                                if col.with_item(|x| x.align_end) {
                                                    Justify::End
                                                } else {
                                                    Justify::Start
                                                }
                                            })
                                            .aria_label(move || {
                                                if active() {
                                                    "Finding value".into()
                                                } else {
                                                    value().unwrap_or_else(|| "Pending".into())
                                                }
                                            })
                                            .border(move || if active() { 1.0 } else { 0.0 })
                                            .border_color(move || c.get().accent)
                                            .child(show(
                                                move || value().is_none(),
                                                move || {
                                                    div()
                                                        .aria_hidden(true)
                                                        .height(5.0)
                                                        .width(pct(54.0))
                                                        .radius(move || c.get().radius.sm)
                                                        .background(move || c.get().inset)
                                                },
                                            ))
                                            .child(show(active, move || {
                                                div()
                                                    .aria_hidden(true)
                                                    .inert(true)
                                                    .position(Position::Absolute)
                                                    .bottom(3.0)
                                                    .width(pct(23.0))
                                                    .height(2.0)
                                                    .left(move || {
                                                        if crate::motion::reduced() {
                                                            return pct(38.0);
                                                        }
                                                        let phase = f64::from(scan.get().subsec_millis()) / 1_000.0;
                                                        pct(77.0 * crate::generative_ui::parts::narrow(phase))
                                                    })
                                                    .background(move || c.get().accent)
                                            }))
                                            .child(show(
                                                move || value().is_some(),
                                                move || {
                                                    div()
                                                        .width(pct(100.0))
                                                        .child(
                                                            div()
                                                                .aria_hidden(true)
                                                                .inert(true)
                                                                .position(Position::Absolute)
                                                                .top(0.0)
                                                                .bottom(0.0)
                                                                .left(0.0)
                                                                .right(0.0)
                                                                .background(move || c.get().status.blue.bg)
                                                                .opacity(move || (1.0 - time() / 0.9).clamp(0.0, 1.0)),
                                                        )
                                                        .child(
                                                            text_bound(move || value().unwrap_or_default())
                                                                .truncate(true)
                                                                .text_align(move || {
                                                                    if col.with_item(|x| x.align_end) {
                                                                        TextAlign::Right
                                                                    } else {
                                                                        TextAlign::Left
                                                                    }
                                                                })
                                                                .translate_y(move || {
                                                                    gui::style::Calc::px(
                                                                        7.0 * (1.0 - (time() / 0.42).clamp(0.0, 1.0)),
                                                                    )
                                                                }),
                                                        )
                                                },
                                            ))
                                    },
                                ))
                        },
                    )),
            )
            .into_element()
    })
    .into_element()
}
