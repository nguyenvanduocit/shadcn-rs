//! The question as asked and the narrower searches an agent ran to answer it: where each ran, how many results
//! came back and which failed, so a thin answer can be traced to a thin search. The header is a disclosure button;
//! a failed search says so in words.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Element, Icon, Model, Role, div, icon, text_bound};

use crate::theme::use_chatcn;

/// Where a search is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SubQueryStatus {
    /// Still running.
    Running,
    /// Answered.
    #[default]
    Done,
    /// Failed.
    Failed,
}

/// One search the agent ran.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SubQuery {
    /// Unique id.
    pub id: String,
    /// The search text.
    pub query: String,
    /// Where it ran.
    pub source: Option<String>,
    /// Its state.
    pub status: SubQueryStatus,
    /// How many results came back.
    pub results: Option<usize>,
}

impl SubQuery {
    /// A finished search.
    #[must_use]
    pub fn new(id: impl Into<String>, query: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            query: query.into(),
            source: None,
            status: SubQueryStatus::Done,
            results: None,
        }
    }
    setters!(source: Option<String>, status: SubQueryStatus, results: Option<usize>);
}

/// The question and its searches.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct QueryRewriteProps {
    /// The question as asked.
    pub original: String,
    /// The searches run for it.
    pub queries: Vec<SubQuery>,
}

impl QueryRewriteProps {
    /// A question and its searches.
    #[must_use]
    pub fn new(original: impl Into<String>, queries: Vec<SubQuery>) -> Self {
        Self {
            original: original.into(),
            queries,
        }
    }
    setters!(original: String, queries: Vec<SubQuery>);
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The header's summary: `4 queries, 10 results` (with the failures and running searches said).
fn summary(p: &QueryRewriteProps) -> (String, String) {
    let total: usize = p.queries.iter().filter_map(|q| q.results).sum();
    let failed = p.queries.iter().filter(|q| q.status == SubQueryStatus::Failed).count();
    let running = p.queries.iter().filter(|q| q.status == SubQueryStatus::Running).count();
    let mut rest = format!(", {}", plural(total, "result", "results"));
    if failed > 0 {
        rest.push_str(&format!(", {failed} failed"));
    }
    if running > 0 {
        rest.push_str(&format!(", {running} running"));
    }
    (plural(p.queries.len(), "query", "queries"), rest)
}

fn detail(q: &SubQuery) -> String {
    let what = match q.status {
        SubQueryStatus::Failed => "failed".to_owned(),
        SubQueryStatus::Running => "searching".to_owned(),
        SubQueryStatus::Done => q.results.map_or_else(String::new, |n| plural(n, "result", "results")),
    };
    match (&q.source, what.is_empty()) {
        (Some(s), false) => format!("{s}, {what}"),
        (Some(s), true) => s.clone(),
        (None, _) => what,
    }
}

/// The searches behind an answer; see [`query_rewrite`].
#[must_use]
pub struct QueryRewrite {
    props: Value<QueryRewriteProps>,
    open: Bind<bool>,
}

/// Show the question and the searches run to answer it.
pub fn query_rewrite<M>(props: impl IntoValue<QueryRewriteProps, M>) -> QueryRewrite {
    QueryRewrite {
        props: props.into_value(),
        open: Bind::default_value(true),
    }
}

impl QueryRewrite {
    /// Bind the disclosure.
    pub fn open(mut self, model: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(model);
        self
    }
    /// Open at mount (default true), kept by the element.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }
    /// Hear the disclosure change.
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.open = self.open.on_change(f);
        self
    }
}

impl IntoElement for QueryRewrite {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let c = use_chatcn();
            let open = once::use_model(self.open);
            let shown = move || open.get().unwrap_or_default();
            let i = Interaction::new();
            div()
                .named("query-rewrite")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(
                    div()
                        .named("query-rewrite-header")
                        .interaction(i)
                        .role(Role::Button)
                        .focusable()
                        .aria_expanded(move || Some(shown()))
                        .aria_label(move || {
                            Some(data.with(|p| {
                                let (a, b) = summary(p);
                                format!("Searched for {a}{b}")
                            }))
                        })
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .align_self(Align::Start)
                        .gap(6.0)
                        .icon_size(13.0)
                        .radius(move || c.get().radius.xs)
                        .cursor(Cursor::Pointer)
                        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| open.set(!shown()))
                        .child(icon(Icon::Search).aria_hidden(true))
                        .child(
                            text_bound(move || "Searched for ".to_owned())
                                .text_size(13.0)
                                .aria_hidden(true),
                        )
                        .child(
                            text_bound(move || data.with(|p| summary(p).0))
                                .named("query-rewrite-count")
                                .text_size(13.0)
                                .font_weight(500)
                                .text_color(move || c.get().fg)
                                .aria_hidden(true),
                        )
                        .child(
                            text_bound(move || data.with(|p| summary(p).1))
                                .text_size(13.0)
                                .aria_hidden(true),
                        )
                        .child(
                            div()
                                .display(Display::Flex)
                                .rotate(move || if shown() { 180.0 } else { 0.0 })
                                .transition(Properties::TRANSFORM)
                                .duration_ms(crate::motion::DISCLOSE * 1000.0)
                                .child(icon(Icon::ChevronDown).aria_hidden(true)),
                        ),
                )
                .child(show(shown, move || {
                    div()
                        .named("query-rewrite-body")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .margin_left(6.0)
                        .padding_left(12.0)
                        .border_left(1.0)
                        .border_color(move || c.get().border)
                        .animation(crate::motion::fade_in(crate::motion::DISCLOSE))
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(4.0)
                                .child(
                                    text_bound(|| "Asked:".to_owned())
                                        .text_size(13.0)
                                        .text_color(move || c.get().fg_subtle),
                                )
                                .child(
                                    text_bound(move || data.with(|p| p.original.clone()))
                                        .named("query-rewrite-original")
                                        .text_size(13.0),
                                ),
                        )
                        .child(each(
                            move || data.with(|p| p.queries.clone()),
                            |q| q.id.clone(),
                            move |row| {
                                let status = Computed::new(move || row.with_item(|q| q.status));
                                div()
                                    .named("query-rewrite-query")
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .icon_size(13.0)
                                    .child(dynamic_view(
                                        move || status.get(),
                                        move |s: &SubQueryStatus| match s {
                                            SubQueryStatus::Running => shadcn::spinner().size(13.0).into_element(),
                                            SubQueryStatus::Done => icon(Icon::Check)
                                                .aria_hidden(true)
                                                .text_color(move || c.get().fg_subtle)
                                                .into_element(),
                                            SubQueryStatus::Failed => icon(Icon::CircleX)
                                                .aria_hidden(true)
                                                .text_color(move || c.get().status.red.fg)
                                                .into_element(),
                                        },
                                    ))
                                    .child(
                                        text_bound(move || row.with_item(|q| q.query.clone()))
                                            .font_family(move || c.mono())
                                            .text_size(13.0)
                                            .text_color(move || {
                                                if status.get() == SubQueryStatus::Failed {
                                                    c.get().fg_muted
                                                } else {
                                                    c.get().fg
                                                }
                                            }),
                                    )
                                    .child(
                                        text_bound(move || row.with_item(detail))
                                            .named("query-rewrite-detail")
                                            .text_size(11.0)
                                            .text_color(move || {
                                                if status.get() == SubQueryStatus::Failed {
                                                    c.get().status.red.fg
                                                } else {
                                                    c.get().fg_subtle
                                                }
                                            }),
                                    )
                            },
                        ))
                }))
                .into_element()
        })
        .into_element()
    }
}
