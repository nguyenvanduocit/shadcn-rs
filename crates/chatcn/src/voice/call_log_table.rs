//! Search, sort and export a host-provided call ledger.
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::element::SortDirection;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, div, text, text_bound};
use gui::{Computed, Role, Signal};
use shadcn::{ButtonSize, ButtonVariant, button};
use shadcn::{MessageScrollerProps, message_scroller, message_scroller_provider};

/// A call entry. Caller text should already be masked by the application.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallLogEntry {
    /// Stable call id.
    pub id: String,
    /// Masked caller name or number.
    pub caller: String,
    /// Agent name.
    pub agent: String,
    /// Start date or timestamp supplied by the host.
    pub started_at: String,
    /// Duration in seconds.
    pub duration_s: u64,
    /// Outcome text.
    pub outcome: String,
    /// Cost in major currency units.
    pub cost: f64,
    /// Sentiment score from -1 to 1.
    pub sentiment: Option<f64>,
    /// Response latency in milliseconds.
    pub latency_ms: Option<u64>,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct CallLogTableProps {
    /// Calls.
    pub calls: Value<Vec<CallLogEntry>>,
    /// On open.
    pub on_open: Option<Callback<String>>,
    /// Currency.
    pub currency: Value<String>,
    /// Locale.
    pub locale: Value<String>,
    /// Export name.
    pub export_name: Value<String>,
    /// On export.
    pub on_export: Option<Callback<(String, String)>>,
}

impl Default for CallLogTableProps {
    fn default() -> Self {
        Self {
            calls: Value::Fixed(Vec::new()),
            on_open: None,
            currency: Value::Fixed("USD".to_owned()),
            locale: Value::Fixed("en-US".to_owned()),
            export_name: Value::Fixed("calls".to_owned()),
            on_export: None,
        }
    }
}

impl CallLogTableProps {
    /// Bind calls to a value or getter.
    pub fn calls<M>(mut self, value: impl IntoValue<Vec<CallLogEntry>, M>) -> Self {
        self.calls = value.into_value();
        self
    }

    /// Register the open handler.
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::from(f));
        self
    }

    /// Bind currency to a value or getter.
    pub fn currency<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.currency = value.into_value();
        self
    }

    /// Bind locale to a value or getter.
    pub fn locale<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.locale = value.into_value();
        self
    }

    /// Bind export name to a value or getter.
    pub fn export_name<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.export_name = value.into_value();
        self
    }

    /// Register the export handler.
    pub fn on_export(mut self, f: impl Fn((String, String)) + 'static) -> Self {
        self.on_export = Some(Callback::from(f));
        self
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    Caller,
    Agent,
    Start,
    Duration,
    Outcome,
    Sentiment,
    Latency,
    Cost,
}
const COLUMNS: [(Column, &str); 8] = [
    (Column::Caller, "Caller"),
    (Column::Agent, "Agent"),
    (Column::Start, "Started"),
    (Column::Duration, "Duration"),
    (Column::Outcome, "Outcome"),
    (Column::Sentiment, "Sentiment"),
    (Column::Latency, "Latency"),
    (Column::Cost, "Cost"),
];

fn cell(column: Column, row: &CallLogEntry, currency: &str) -> String {
    match column {
        Column::Caller => row.caller.clone(),
        Column::Agent => row.agent.clone(),
        Column::Start => row.started_at.clone(),
        Column::Outcome => row.outcome.clone(),
        Column::Duration => super::transcript::timestamp(row.duration_s.saturating_mul(1000)),
        Column::Sentiment => match row.sentiment.filter(|v| v.is_finite()) {
            Some(v) if v < -0.3 => "Negative",
            Some(v) if v > 0.3 => "Positive",
            Some(_) => "Neutral",
            None => "Unknown",
        }
        .into(),
        Column::Latency => row.latency_ms.map_or_else(|| "Unknown".into(), |v| format!("{v} ms")),
        Column::Cost => {
            if row.cost.is_finite() {
                format!("{currency} {:.2}", row.cost)
            } else {
                "Unknown".into()
            }
        }
    }
}

fn csv(rows: &[CallLogEntry], currency: &str) -> String {
    let mut data = String::from("Caller,Agent,Started,Duration,Outcome,Sentiment,Latency,Cost\r\n");
    for row in rows {
        for (i, (column, _)) in COLUMNS.into_iter().enumerate() {
            if i > 0 {
                data.push(',');
            }
            let value = cell(column, row, currency);
            data.push('"');
            if value.trim_start().starts_with(['=', '+', '-', '@']) {
                data.push('\'');
            }
            data.push_str(&value.replace('"', "\"\""));
            data.push('"');
        }
        data.push_str("\r\n");
    }
    data
}

/// Mount the call ledger. When no export handler is supplied, Export copies CSV to the clipboard.
pub fn call_log_table(p: CallLogTableProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let query = Signal::new(String::new());
        let outcome = Signal::new(None::<String>);
        let sort = Signal::new((Column::Start, false));
        let (data, filters, export, currency) = (p.calls.clone(), p.calls.clone(), p.clone(), p.currency.clone());
        let copy = crate::hooks::use_copy();
        let rows = Computed::new(move || {
            let q = query.get().trim().to_lowercase();
            let o = outcome.get();
            let (col, asc) = sort.get();
            let mut rows = read(&data);
            rows.retain(|r| {
                o.as_ref().is_none_or(|o| r.outcome == *o)
                    && (r.caller.to_lowercase().contains(&q) || r.agent.to_lowercase().contains(&q))
            });
            rows.sort_by(|a, b| {
                let order = match col {
                    Column::Cost => a.cost.total_cmp(&b.cost),
                    Column::Duration => a.duration_s.cmp(&b.duration_s),
                    Column::Latency => a.latency_ms.cmp(&b.latency_ms),
                    Column::Sentiment => match (a.sentiment, b.sentiment) {
                        (Some(a), Some(b)) => a.total_cmp(&b),
                        (a, b) => a.is_some().cmp(&b.is_some()),
                    },
                    _ => cell(col, a, "").cmp(&cell(col, b, "")),
                };
                if asc { order } else { order.reverse() }
            });
            rows
        });
        let on_open = p.on_open;
        div()
            .named("call-log-table")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(
                div()
                    .display(Display::Flex)
                    .gap(6.0)
                    .child(
                        shadcn::input()
                            .model(query)
                            .placeholder("Search calls".to_owned())
                            .named("call-log-table-search"),
                    )
                    .child(shadcn::select(outcome, move |cx| {
                        let filters = filters.clone();
                        vec![
                            cx.value("All outcomes"),
                            cx.content_layout(move |_, slots| {
                                slots.each(
                                    move || {
                                        read(&filters)
                                            .into_iter()
                                            .map(|r| r.outcome)
                                            .collect::<std::collections::BTreeSet<_>>()
                                            .into_iter()
                                            .collect()
                                    },
                                    String::clone,
                                    |cx, slots, r| {
                                        let k = r.key();
                                        slots.push(cx.item(k.clone(), k).finish());
                                    },
                                );
                            })
                            .finish(),
                        ]
                    }))
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .child(text("Clear filter"))
                            .on_click(move |_| outcome.set(None)),
                    )
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("call-log-table-export")
                            .child(text("Export CSV"))
                            .on_click(move |_| {
                                let contents = rows.with_untracked(|r| csv(r, &read(&export.currency)));
                                if let Some(f) = &export.on_export {
                                    f.call((format!("{}.csv", read(&export.export_name)), contents));
                                } else {
                                    copy.copy(contents);
                                }
                            }),
                    ),
            )
            .child(
                div()
                    .role(Role::Table)
                    .aria_label(Some("Call log".into()))
                    .child(
                        div()
                            .role(Role::Row)
                            .display(Display::Flex)
                            .children(COLUMNS.map(|(col, label)| {
                                div()
                                    .role(Role::ColumnHeader)
                                    .width(86.0)
                                    .aria_sort(move || {
                                        let (picked, asc) = sort.get();
                                        (picked == col).then_some(if asc {
                                            SortDirection::Ascending
                                        } else {
                                            SortDirection::Descending
                                        })
                                    })
                                    .child(
                                        button(ButtonVariant::Ghost, ButtonSize::Xs)
                                            .child(text(label))
                                            .on_click(move |_| {
                                                let (picked, asc) = sort.get_untracked();
                                                sort.set((col, picked != col || !asc));
                                            }),
                                    )
                            })),
                    )
                    .child(gui::component::show(
                        move || rows.with(Vec::is_empty),
                        || text("No calls"),
                    ))
                    .child(message_scroller_provider(
                        MessageScrollerProps::default(),
                        move |scroller| {
                            message_scroller().height(220.0).child(scroller.viewport(
                                move || rows.get(),
                                |row: &CallLogEntry| (&row.id, false),
                                move |_, row| {
                                    let open = on_open.clone();
                                    div()
                                        .role(Role::Row)
                                        .display(Display::Flex)
                                        .border_bottom(1.0)
                                        .border_color(move || c.get().border)
                                        .children(COLUMNS.map(|(col, _)| {
                                            let currency = currency.clone();
                                            let caption = move || row.with(|row| cell(col, row, &read(&currency)));
                                            div().role(Role::Cell).width(86.0).padding(4.0).child(
                                                if col == Column::Caller {
                                                    if let Some(f) = open.clone() {
                                                        button(ButtonVariant::Ghost, ButtonSize::Xs)
                                                            .child(text_bound(caption))
                                                            .on_click(move |_| {
                                                                f.call(row.with_untracked(|r| r.id.clone()));
                                                            })
                                                            .into_element()
                                                    } else {
                                                        text_bound(caption).into_element()
                                                    }
                                                } else {
                                                    text_bound(caption).into_element()
                                                },
                                            )
                                        }))
                                },
                            ))
                        },
                    )),
            )
    })
    .into_element()
}
