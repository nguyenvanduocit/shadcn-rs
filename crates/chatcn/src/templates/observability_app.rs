//! Inspect traces, understand spend, and follow firing rules back to their evidence.
use super::parts::Source;
use super::parts::{
    TemplateAccount, TemplateLayout, action, alert, button_label, col, duration_ms, heading, loading, pane, quiet,
    rail, row, shell, status, view_links, windowed,
};
use crate::observability::*;
use gui::Element;
use gui::component::once::component;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Div, FocusHandle, NamedKey, Role, Signal};
/// Workspace views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ObsView {
    /// The traces case.
    #[default]
    Traces,
    /// The usage case.
    Usage,
    /// The errors case.
    Errors,
    /// The alerts case.
    Alerts,
}
/// Filter for the trace list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ObsTraceFilter {
    /// The all case.
    #[default]
    All,
    /// The failed case.
    Failed,
    /// The running case.
    Running,
}
/// Rule state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ObsAlertState {
    /// The healthy case.
    #[default]
    Healthy,
    /// The firing case.
    Firing,
    /// The muted case.
    Muted,
}
/// A trace and all its recorded spans.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ObsTrace {
    /// Stable identifier.
    pub id: String,
    /// The name for this record.
    pub name: String,
    /// The input for this record.
    pub input: String,
    /// The user for this record.
    pub user: String,
    /// The release for this record.
    pub release: String,
    /// The status for this record.
    pub status: SpanStatus,
    /// The duration ms for this record.
    pub duration_ms: f64,
    /// The tokens for this record.
    pub tokens: u64,
    /// The cost for this record.
    pub cost: f64,
    /// The started at for this record.
    pub started_at: Option<std::time::Duration>,
    /// The at ms for this record.
    pub at_ms: u64,
    /// The live for this record.
    pub live: bool,
    /// The spans for this record.
    pub spans: Vec<TraceSpan>,
}
impl Default for ObsTrace {
    fn default() -> Self {
        Self {
            id: Default::default(),
            name: Default::default(),
            input: Default::default(),
            user: Default::default(),
            release: Default::default(),
            status: Default::default(),
            duration_ms: Default::default(),
            tokens: Default::default(),
            cost: Default::default(),
            started_at: Default::default(),
            at_ms: Default::default(),
            live: Default::default(),
            spans: Default::default(),
        }
    }
}
impl ObsTrace {
    setters!(id: String, name: String, input: String, user: String, release: String, status: SpanStatus, duration_ms: f64, tokens: u64, cost: f64, started_at: Option<std::time::Duration>, at_ms: u64, live: bool, spans: Vec<TraceSpan>);
}
/// An alert rule and the traces that fired it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ObsAlert {
    /// Stable identifier.
    pub id: String,
    /// The name for this record.
    pub name: String,
    /// The reading for this record.
    pub reading: String,
    /// The channel for this record.
    pub channel: String,
    /// The state for this record.
    pub state: ObsAlertState,
    /// The trace ids for this record.
    pub trace_ids: Vec<String>,
}
impl Default for ObsAlert {
    fn default() -> Self {
        Self {
            id: Default::default(),
            name: Default::default(),
            reading: Default::default(),
            channel: Default::default(),
            state: Default::default(),
            trace_ids: Default::default(),
        }
    }
}
impl ObsAlert {
    setters!(id: String, name: String, reading: String, channel: String, state: ObsAlertState, trace_ids: Vec<String>);
}
/// One firing interval.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ObsIncident {
    /// Stable identifier.
    pub id: String,
    /// Display title.
    pub title: String,
    /// The started ms for this record.
    pub started_ms: u64,
    /// The resolved ms for this record.
    pub resolved_ms: Option<u64>,
    /// The trace id for this record.
    pub trace_id: Option<String>,
}
impl Default for ObsIncident {
    fn default() -> Self {
        Self {
            id: Default::default(),
            title: Default::default(),
            started_ms: Default::default(),
            resolved_ms: Default::default(),
            trace_id: Default::default(),
        }
    }
}
impl ObsIncident {
    setters!(id: String, title: String, started_ms: u64, resolved_ms: Option<u64>, trace_id: Option<String>);
}
/// Usage, latency and budget data for the dashboard.
#[derive(Clone)]
#[non_exhaustive]
pub struct ObsUsageData {
    /// The costs for this record.
    pub costs: Vec<CostRecord>,
    /// The latency for this record.
    pub latency: Vec<LatencySample>,
    /// The tokens for this record.
    pub tokens: Vec<TokenUsage>,
    /// The routing for this record.
    pub routing: Vec<RoutingFlow>,
    /// The uptime for this record.
    pub uptime: Vec<UptimeDay>,
    /// The budget for this record.
    pub budget: Option<BudgetGuardProps>,
    /// The requests for this record.
    pub requests: u64,
    /// The failures for this record.
    pub failures: u64,
    /// The total tokens for this record.
    pub total_tokens: u64,
}
impl Default for ObsUsageData {
    fn default() -> Self {
        Self {
            costs: Default::default(),
            latency: Default::default(),
            tokens: Default::default(),
            routing: Default::default(),
            uptime: Default::default(),
            budget: Default::default(),
            requests: Default::default(),
            failures: Default::default(),
            total_tokens: Default::default(),
        }
    }
}
impl ObsUsageData {
    setters!(costs: Vec<CostRecord>, latency: Vec<LatencySample>, tokens: Vec<TokenUsage>, routing: Vec<RoutingFlow>, uptime: Vec<UptimeDay>, budget: Option<BudgetGuardProps>, requests: u64, failures: u64, total_tokens: u64);
}
/// Inputs for [`observability_app`].
#[derive(Clone)]
#[non_exhaustive]
pub struct ObservabilityAppProps {
    /// The project for this configuration.
    pub project: String,
    /// The environment for this configuration.
    pub environment: String,
    /// The traces for this configuration.
    pub traces: Vec<ObsTrace>,
    /// The usage for this configuration.
    pub usage: ObsUsageData,
    /// The error groups for this configuration.
    pub error_groups: Vec<ErrorGroup>,
    /// The logs for this configuration.
    pub logs: Vec<LogLine>,
    /// The log status for this configuration.
    pub log_status: LogStatus,
    /// The alerts for this configuration.
    pub alerts: Vec<ObsAlert>,
    /// The incidents for this configuration.
    pub incidents: Vec<ObsIncident>,
    /// Initial view when uncontrolled.
    pub default_view: ObsView,
    /// Initial trace id when uncontrolled.
    pub default_trace_id: Option<String>,
    /// Initial span id when uncontrolled.
    pub default_span_id: Option<String>,
    /// Initial filter when uncontrolled.
    pub default_filter: ObsTraceFilter,
    /// Initial pause at cap when uncontrolled.
    pub default_pause_at_cap: bool,
    /// Whether data is loading.
    pub loading: bool,
    /// The account for this configuration.
    pub account: TemplateAccount,
    /// The now for this configuration.
    pub now: Option<u64>,
    /// The layout for this configuration.
    pub layout: TemplateLayout,
    /// Callback invoked for error status change.
    pub on_error_status_change: Option<gui::Callback<(String, ErrorGroupStatus)>>,
    /// Callback invoked for mute rule.
    pub on_mute_rule: Option<gui::Callback<(String, bool)>>,
    /// Callback invoked for pause at cap change.
    pub on_pause_at_cap_change: Option<gui::Callback<bool>>,
    /// Callback invoked for reconnect.
    pub on_reconnect: Option<gui::Callback<()>>,
}
impl Default for ObservabilityAppProps {
    fn default() -> Self {
        Self {
            project: "Observability".into(),
            environment: "Production".into(),
            traces: Default::default(),
            usage: Default::default(),
            error_groups: Default::default(),
            logs: Default::default(),
            log_status: Default::default(),
            alerts: Default::default(),
            incidents: Default::default(),
            default_view: Default::default(),
            default_trace_id: Default::default(),
            default_span_id: Default::default(),
            default_filter: Default::default(),
            default_pause_at_cap: true,
            loading: Default::default(),
            account: Default::default(),
            now: Default::default(),
            layout: Default::default(),
            on_error_status_change: Default::default(),
            on_mute_rule: Default::default(),
            on_pause_at_cap_change: Default::default(),
            on_reconnect: Default::default(),
        }
    }
}
impl ObservabilityAppProps {
    setters!(project: String, environment: String, traces: Vec<ObsTrace>, usage: ObsUsageData, error_groups: Vec<ErrorGroup>, logs: Vec<LogLine>, log_status: LogStatus, alerts: Vec<ObsAlert>, incidents: Vec<ObsIncident>, default_view: ObsView, default_trace_id: Option<String>, default_span_id: Option<String>, default_filter: ObsTraceFilter, default_pause_at_cap: bool, loading: bool, account: TemplateAccount, now: Option<u64>, layout: TemplateLayout);
    /// Set the handler.
    #[must_use]
    pub fn on_error_status_change(mut self, handler: impl Fn((String, ErrorGroupStatus)) + 'static) -> Self {
        self.on_error_status_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_mute_rule(mut self, handler: impl Fn((String, bool)) + 'static) -> Self {
        self.on_mute_rule = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_pause_at_cap_change(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_pause_at_cap_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_reconnect(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_reconnect = Some(gui::Callback::new(move |()| handler()));
        self
    }
}
/// Build the observability app.
pub fn observability_app<M>(props: impl IntoValue<ObservabilityAppProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let source = Source::new(props);

        let c = crate::use_chatcn();
        let view = Signal::new(source.now(|p| p.default_view));
        let trace_id = Signal::new(source.now(|p| p.default_trace_id.clone()));
        let span_id = Signal::new(source.now(|p| p.default_span_id.clone()));
        let side_open = Signal::new(span_id.with_untracked(Option::is_some));
        let filter = Signal::new(source.now(|p| p.default_filter));
        let paused = Signal::new(source.now(|p| p.default_pause_at_cap));
        let query = Signal::new(String::new());
        let notices = Signal::new(String::new());
        let muted = Signal::new(std::collections::BTreeMap::<String, bool>::new());
        let resolved = Signal::new(std::collections::BTreeMap::<String, ErrorGroupStatus>::new());
        let focus = FocusHandle::new();
        let data = Computed::new(move || source.read(|p| p.traces.clone()));
        let trace = Computed::new(move || {
            trace_id.with(|id| data.with(|p| p.iter().find(|r| Some(&r.id) == id.as_ref()).cloned()))
        });
        let trace_row = move || trace.get().unwrap_or_default();
        let busy = move || source.read(|p| p.loading);
        let go = move |v| {
            view.set(v);
            side_open.set(false);
            span_id.set(None);
        };
        let open = move |id: String| {
            if !data.with_untracked(|traces| traces.iter().any(|t| t.id == id)) {
                return;
            }
            trace_id.set(Some(id));
            go(ObsView::Traces);
        };
        let back = move || {
            if side_open.get_untracked() {
                side_open.set(false);
                span_id.set(None);
            } else {
                trace_id.set(None);
            }
        };
        let results = Computed::new(move || {
            data.with(|rows| {
                let q = query.get().to_lowercase();
                rows.iter()
                    .filter(|r| {
                        let status = match filter.get() {
                            ObsTraceFilter::All => true,
                            ObsTraceFilter::Failed => r.status == SpanStatus::Error,
                            ObsTraceFilter::Running => r.live || r.status == SpanStatus::Running,
                        };
                        status
                            && (q.is_empty()
                                || [&r.name, &r.id, &r.input, &r.user, &r.release]
                                    .iter()
                                    .any(|v| v.to_lowercase().contains(&q)))
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
        });
        let rules = Computed::new(move || {
            source.read(|p| {
                let mut rows = p.alerts.clone();
                for row in &mut rows {
                    if muted.with(|m| m.get(&row.id).copied()).unwrap_or(false) {
                        row.state = ObsAlertState::Muted;
                    }
                }
                rows.sort_by_key(|r| r.state != ObsAlertState::Firing);
                rows
            })
        });
        let firing =
            Computed::new(move || rules.with(|r| r.iter().filter(|r| r.state == ObsAlertState::Firing).count()));
        let incidents = Computed::new(move || source.read(|p| p.incidents.clone()));
        let toolbar = rail(
            "observability-rail",
            move || source.read(|p| p.project.clone()),
            move || source.read(|p| p.environment.clone()),
            move || source.read(|p| p.account.clone()),
        )
        .child(view_links(&OBS_TABS, view, go))
        .child(quiet(c, move || {
            source.read(|p| {
                p.usage.budget.as_ref().map_or_else(String::new, |b| {
                    format!("{} of {} this month", format_usd(b.spent), format_usd(b.cap))
                })
            })
        }));
        let body = pane("observability-app")
            .on_window_key(move |e| {
                if e.is(NamedKey::Escape)
                    && view.get_untracked() == ObsView::Traces
                    && trace.with_untracked(Option::is_some)
                {
                    back();
                    true
                } else {
                    false
                }
            })
            .child(
                heading(1, move || match view.get() {
                    ObsView::Traces => trace.with(|t| t.as_ref().map_or_else(|| "Traces".into(), |t| t.name.clone())),
                    ObsView::Usage => "Usage".into(),
                    ObsView::Errors => "Errors".into(),
                    ObsView::Alerts => "Alerts".into(),
                })
                .focusable()
                .track_focus(focus),
            )
            .child(show(
                move || firing.get() > 0 && view.get() != ObsView::Alerts,
                move || {
                    row(8.0)
                        .role(Role::Status)
                        .child(quiet(c, move || format!("{} firing alerts", firing.get())))
                        .child(action("observability-open-alerts", "View firing rules", move || {
                            go(ObsView::Alerts)
                        }))
                },
            ))
            .child(status(move || notices.get()))
            .child(loading(busy, "observability data", move || {
                dynamic_view(
                    move || view.get(),
                    move |v| match v {
                        ObsView::Traces => col(8.0)
                            .child(show(
                                move || trace.with(Option::is_none),
                                move || {
                                    col(8.0)
                                        .child(
                                            shadcn::input()
                                                .model(query)
                                                .named("observability-trace-search")
                                                .placeholder("Search traces, inputs, users or releases")
                                                .map(|i| i.aria_label("Search traces")),
                                        )
                                        .child(crate::observability::parts::segmented(
                                            c,
                                            "observability-filter",
                                            "Trace status",
                                            vec![
                                                ("All", ObsTraceFilter::All),
                                                ("Failed", ObsTraceFilter::Failed),
                                                ("Running", ObsTraceFilter::Running),
                                            ],
                                            move || filter.get(),
                                            move |f| filter.set(f),
                                        ))
                                        .child(show(
                                            move || results.with(Vec::is_empty),
                                            move || {
                                                status(move || {
                                                    if data.with(Vec::is_empty) {
                                                        "No traces yet. Send a trace from an instrumented run.".into()
                                                    } else {
                                                        "No traces match the filter.".into()
                                                    }
                                                })
                                            },
                                        ))
                                        .child(windowed(
                                            68.0,
                                            420.0,
                                            results,
                                            |t| t.id.clone(),
                                            move |t| {
                                                col(5.0)
                                                    .child(
                                                        button_label(
                                                            "observability-open-trace",
                                                            move || t.with(|t| t.name.clone()),
                                                            move || open(t.with_untracked(|t| t.id.clone())),
                                                        )
                                                        .aria_label(move || {
                                                            Some(t.with(|t| {
                                                                format!(
                                                                    "{}, {}, {}, {}",
                                                                    t.name,
                                                                    t.status.label(),
                                                                    format_span_ms(t.duration_ms),
                                                                    age(source.read(|p| p.now), t.at_ms)
                                                                )
                                                            }))
                                                        })
                                                        .on_key_down(move |e| {
                                                            let offset = if e.is(NamedKey::ArrowDown) {
                                                                1_i32
                                                            } else if e.is(NamedKey::ArrowUp) {
                                                                -1
                                                            } else {
                                                                return false;
                                                            };
                                                            let id = t.with_untracked(|t| t.id.clone());
                                                            if let Some(id) = results
                                                                .with_untracked(|v| neighbor(v, &id, offset, |t| &t.id))
                                                            {
                                                                open(id);
                                                                return true;
                                                            }
                                                            false
                                                        }),
                                                    )
                                                    .child(quiet(c, move || {
                                                        t.with(|t| {
                                                            format!(
                                                                "{} · {} · {} tokens · {}",
                                                                t.status.label(),
                                                                format_span_ms(t.duration_ms),
                                                                t.tokens,
                                                                format_usd(t.cost)
                                                            )
                                                        })
                                                    }))
                                                    .child(quiet(c, move || t.with(|t| t.input.clone())))
                                            },
                                        ))
                                },
                            ))
                            .child(show(
                                move || trace.with(Option::is_some),
                                move || {
                                    col(8.0)
                                        .child(action("observability-back", "Back to traces", move || {
                                            side_open.set(false);
                                            span_id.set(None);
                                            trace_id.set(None);
                                        }))
                                        .child(quiet(c, move || {
                                            trace.with(|t| {
                                                t.as_ref().map_or_else(String::new, |t| {
                                                    format!("{} · {} · {}", t.status.label(), t.user, t.release)
                                                })
                                            })
                                        }))
                                        .child(gui::text_bound(move || {
                                            trace.with(|t| t.as_ref().map_or_else(String::new, |t| t.input.clone()))
                                        }))
                                        .child(
                                            trace_waterfall(move || {
                                                let t = trace_row();
                                                TraceWaterfallProps::default()
                                                    .spans(t.spans)
                                                    .live(t.live)
                                                    .started_at(t.started_at)
                                                    .max_height(335.0)
                                            })
                                            .selected_id_model(span_id)
                                            .on_select(move |id: Option<String>| side_open.set(id.is_some())),
                                        )
                                },
                            ))
                            .into_element(),
                        ObsView::Usage => usage(source, paused, open, notices).into_element(),
                        ObsView::Errors => col(10.0)
                            .child(error_groups(move || {
                                let mut groups = source.read(|p| p.error_groups.clone());
                                for group in &mut groups {
                                    if let Some(value) = resolved.with(|v| v.get(&group.id).copied()) {
                                        group.status = value;
                                    }
                                }
                                ErrorGroupsProps::default()
                                    .groups(groups)
                                    .now(source.read(|p| p.now))
                                    .on_open_trace(open)
                                    .on_status_change(move |id, s| {
                                        if let Some(f) = source.now(|p| p.on_error_status_change.clone()) {
                                            f.call((id.clone(), s));
                                        }
                                        resolved.update(|m| {
                                            m.insert(id, s);
                                        });
                                        notices.set("Error group updated".into());
                                    })
                            }))
                            .child(log_tail(move || {
                                source
                                    .read(|p| {
                                        LogTailProps::default()
                                            .lines(p.logs.clone())
                                            .status(p.log_status)
                                            .height(210.0)
                                    })
                                    .on_reconnect(move || {
                                        if let Some(f) = source.now(|p| p.on_reconnect.clone()) {
                                            f.call(());
                                        }
                                    })
                            }))
                            .into_element(),
                        ObsView::Alerts => col(10.0)
                            .child(heading(2, || "Alert rules".into()))
                            .child(show(
                                move || rules.with(Vec::is_empty),
                                move || status(|| "No alert rules yet".into()),
                            ))
                            .child(windowed(
                                68.0,
                                280.0,
                                rules,
                                |r| r.id.clone(),
                                move |r| {
                                    col(5.0)
                                        .child(heading(2, move || r.with(|r| r.name.clone())))
                                        .child(quiet(c, move || {
                                            r.with(|r| format!("{:?} · {} · {}", r.state, r.reading, r.channel))
                                        }))
                                        .child(
                                            row(5.0)
                                                .child(
                                                    shadcn::switch()
                                                        .checked(move || r.with(|r| r.state == ObsAlertState::Muted))
                                                        .class(move |d| {
                                                            d.aria_label(move || {
                                                                Some(r.with(|r| format!("Mute {}", r.name)))
                                                            })
                                                        })
                                                        .on_change(move |on| {
                                                            let id = r.with_untracked(|r| r.id.clone());
                                                            muted.update(|m| {
                                                                m.insert(id.clone(), on);
                                                            });
                                                            if let Some(f) = source.now(|p| p.on_mute_rule.clone()) {
                                                                f.call((id, on));
                                                            }
                                                            notices.set(if on {
                                                                "Alert muted".into()
                                                            } else {
                                                                "Alert unmuted".into()
                                                            });
                                                        }),
                                                )
                                                .child(show(
                                                    move || {
                                                        r.with(|r| {
                                                            r.state == ObsAlertState::Firing && !r.trace_ids.is_empty()
                                                        })
                                                    },
                                                    move || {
                                                        action(
                                                            "observability-alert-trace",
                                                            "Open firing trace",
                                                            move || {
                                                                if let Some(id) =
                                                                    r.with_untracked(|r| r.trace_ids.first().cloned())
                                                                {
                                                                    open(id);
                                                                }
                                                            },
                                                        )
                                                    },
                                                )),
                                        )
                                },
                            ))
                            .child(heading(2, || "Incidents".into()))
                            .child(windowed(
                                54.0,
                                240.0,
                                incidents,
                                |r| r.id.clone(),
                                move |r| {
                                    col(4.0)
                                        .child(quiet(c, move || {
                                            r.with(|r| {
                                                let now = source.read(|p| p.now).unwrap_or_else(|| {
                                                    duration_ms(
                                                        gui::clock::wall_time()
                                                            .duration_since(std::time::UNIX_EPOCH)
                                                            .unwrap_or_default(),
                                                    )
                                                });
                                                let length = r.resolved_ms.unwrap_or(now).saturating_sub(r.started_ms);
                                                format!(
                                                    "{} · {} s · {}",
                                                    r.title,
                                                    length / 1000,
                                                    if r.resolved_ms.is_some() { "Resolved" } else { "Ongoing" }
                                                )
                                            })
                                        }))
                                        .child(show(
                                            move || r.with(|r| r.trace_id.is_some()),
                                            move || {
                                                action(
                                                    "observability-incident-trace",
                                                    "Open incident trace",
                                                    move || {
                                                        if let Some(id) = r.with_untracked(|r| r.trace_id.clone()) {
                                                            open(id);
                                                        }
                                                    },
                                                )
                                            },
                                        ))
                                },
                            ))
                            .into_element(),
                    },
                )
                .into_element()
            }));
        let panel = pane("observability-span-panel").child(span_detail(move || {
            let selected = span_id.with(|id| {
                trace.with(|t| {
                    t.as_ref()
                        .and_then(|t| t.spans.iter().rev().find(|s| id.as_ref() == Some(&s.id)))
                        .cloned()
                })
            });
            SpanDetailProps::default()
                .span(selected)
                .variant(SpanDetailVariant::Plain)
                .max_height(440.0)
                .on_close(move || {
                    side_open.set(false);
                    span_id.set(None);
                })
        }));
        shell(
            move || source.read(|p| p.layout),
            focus,
            toolbar,
            body,
            Some(("Span detail", side_open, panel)),
            &[
                ("Return to traces", "Escape", "Traces"),
                ("Open selected span", "Enter", "Traces"),
            ],
        )
    })
    .into_element()
}

const OBS_TABS: [(ObsView, &str, &str); 4] = [
    (ObsView::Traces, "observability-traces", "Traces"),
    (ObsView::Usage, "observability-usage", "Usage"),
    (ObsView::Errors, "observability-errors", "Errors"),
    (ObsView::Alerts, "observability-alerts", "Alerts"),
];
fn age(now: Option<u64>, start: u64) -> String {
    let millis = now.unwrap_or_else(|| {
        duration_ms(
            gui::clock::wall_time()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default(),
        )
    });
    let elapsed = millis.saturating_sub(start) / 1000;
    if elapsed < 60 {
        format!("{elapsed} seconds ago")
    } else {
        format!("{} minutes ago", elapsed / 60)
    }
}
fn neighbor<T>(rows: &[T], id: &str, offset: i32, key: impl Fn(&T) -> &str) -> Option<String> {
    let i = rows.iter().position(|r| key(r) == id)?;
    let next = if offset < 0 {
        i.checked_sub(1)?
    } else {
        i.checked_add(1)?
    };
    rows.get(next).map(|r| key(r).to_owned())
}
fn usage(
    source: Source<ObservabilityAppProps>,
    paused: Signal<bool>,
    open: impl Fn(String) + Copy + 'static,
    notices: Signal<String>,
) -> Div {
    let c = crate::use_chatcn();
    col(12.0)
        .child(quiet(c, move || {
            source.read(|p| {
                format!(
                    "{} requests · {} failures · {} tokens",
                    p.usage.requests, p.usage.failures, p.usage.total_tokens
                )
            })
        }))
        .child(show(
            move || source.read(|p| p.usage.budget.is_some()),
            move || {
                budget_guard(move || {
                    source
                        .read(|p| p.usage.budget.clone())
                        .unwrap_or_else(|| BudgetGuardProps::new(0.0, 0.0, 1, 1))
                })
                .pause_at_cap_model(paused)
                .on_pause_at_cap_change(move |on: bool| {
                    if let Some(f) = source.now(|p| p.on_pause_at_cap_change.clone()) {
                        f.call(on);
                    }
                    notices.set(if on {
                        "Pause at cap enabled".into()
                    } else {
                        "Pause at cap disabled".into()
                    });
                })
            },
        ))
        .child(cost_explorer(move || {
            source.read(|p| CostExplorerProps::new(p.usage.costs.clone()).height(180.0))
        }))
        .child(latency_histogram(move || {
            source
                .read(|p| LatencyHistogramProps::new(p.usage.latency.clone()).height(160.0))
                .on_open(open)
        }))
        .child(token_breakdown_chart(move || {
            source.read(|p| TokenBreakdownChartProps::new(p.usage.tokens.clone()).height(145.0))
        }))
        .child(model_routing_flow(move || {
            source.read(|p| {
                ModelRoutingFlowProps::default()
                    .flows(p.usage.routing.clone())
                    .height(165.0)
            })
        }))
        .child(uptime_strip(move || {
            source.read(|p| UptimeStripProps::new(p.environment.clone(), p.usage.uptime.clone()))
        }))
}
