//! A research thread with derived plans, searches, reports and sources.
use super::chatbot::{
    BlockChatActions, BlockPrompt, BlockSlot, ChatSlots, ChatbotHeader, ChatbotProps, chat_surface, column, control,
    row, title_of,
};
use crate::agents::{Source, SourcesProps, ToolRenderers};
use crate::composer::{ComposerMode, ModeChipsProps, ModeSwitcherProps, mode_chips, mode_placeholder, mode_switcher};
use crate::conversation::Suggestion;
use crate::research::{
    ReportBlock, ReportSection, ReportSource, ResearchActivity, ResearchActivityKind, ResearchCurrent, ResearchPhase,
    ResearchPlanStep, ResearchProgressProps, ResearchReportProps, ResearchStatus, ResearchStepStatus, SearchResult,
    SearchResultsProps, research_progress, research_report, search_results,
};
use crate::workspace::{resizable_group, resizable_handle, resizable_panel};
use crate::{ChatcnMessage, ChatcnPart, Json, StreamStatus, ToolDisplayState};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Icon, Signal};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{MessageScrollerDefaultScrollPosition, MessageScrollerProps, message_scroller, message_scroller_provider};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
    time::Duration,
};

/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ResearchView {
    /// Search.
    #[default]
    Search,
    /// Report.
    Report,
    /// Sources.
    Sources,
}
/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ResearchToolKind {
    /// Search.
    #[default]
    Search,
    /// Read.
    Read,
}
/// A single query and its streamed matches.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResearchSearch {
    /// Tool call id.
    pub id: String,
    /// Current query and matches.
    pub result: SearchResultsProps,
}
/// Override individual derived panels without replacing the conversation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResearchState {
    /// Progress and plan override.
    pub progress: Option<ResearchProgressProps>,
    /// Search queries in display order.
    pub searches: Option<Vec<ResearchSearch>>,
    /// Report override, including any citations.
    pub report: Option<ResearchReportProps>,
    /// Source list override.
    pub sources: Option<Vec<ReportSource>>,
    /// URLs read to completion.
    pub read_urls: Option<BTreeSet<String>>,
    /// URLs cited by the report.
    pub cited_urls: Option<BTreeSet<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SourceFilter {
    All,
    Found,
    Read,
    Cited,
}
/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct ResearchAgentProps {
    /// Messages.
    pub messages: Value<Vec<ChatcnMessage>>,
    /// Status.
    pub status: Value<StreamStatus>,
    /// Error.
    pub error: Value<Option<String>>,
    /// Actions.
    pub actions: BlockChatActions,
    /// On send.
    pub on_send: Option<Callback<(String, Vec<String>)>>,
    /// Research.
    pub research: Value<ResearchState>,
    /// Title.
    pub title: Value<Option<String>>,
    /// Header actions.
    pub header_actions: Option<BlockSlot>,
    /// On new research.
    pub on_new_research: Option<Callback<()>>,
    /// Modes.
    pub modes: Value<Vec<ComposerMode>>,
    /// Active modes.
    pub active_modes: Bind<Vec<String>>,
    /// Placeholder.
    pub placeholder: Value<String>,
    /// Empty title.
    pub empty_title: Value<String>,
    /// Empty description.
    pub empty_description: Value<String>,
    /// Suggestions.
    pub suggestions: Value<Vec<Suggestion>>,
    /// Tool kinds.
    pub tool_kinds: Value<BTreeMap<String, ResearchToolKind>>,
    /// Tool renderers.
    pub tool_renderers: Option<ToolRenderers>,
    /// Started at.
    pub started_at: Value<Option<Duration>>,
    /// Duration ms.
    pub duration_ms: Value<Option<u64>>,
    /// View.
    pub view: Bind<ResearchView>,
    /// Full height.
    pub full_height: Value<bool>,
    /// On open url.
    pub on_open_url: Option<Callback<String>>,
}
impl Default for ResearchAgentProps {
    fn default() -> Self {
        Self {
            messages: Value::Fixed(Vec::new()),
            status: Value::Fixed(StreamStatus::Ready),
            error: Value::Fixed(None),
            actions: BlockChatActions::default(),
            on_send: None,
            research: Value::Fixed(ResearchState::default()),
            title: Value::Fixed(None),
            header_actions: None,
            on_new_research: None,
            modes: Value::Fixed(research_modes()),
            active_modes: Bind::default_value(vec!["deep-research".to_owned()]),
            placeholder: Value::Fixed("Ask a follow-up…".to_owned()),
            empty_title: Value::Fixed("What would you like to research?".to_owned()),
            empty_description: Value::Fixed("Start with a question or use a suggested topic.".to_owned()),
            suggestions: Value::Fixed(Vec::new()),
            tool_kinds: Value::Fixed(BTreeMap::new()),
            tool_renderers: None,
            started_at: Value::Fixed(None),
            duration_ms: Value::Fixed(None),
            view: Bind::default(),
            full_height: Value::Fixed(false),
            on_open_url: None,
        }
    }
}
impl ResearchAgentProps {
    setters!(actions: BlockChatActions, header_actions: Option<BlockSlot>, active_modes: Bind<Vec<String>>, tool_renderers: Option<ToolRenderers>, view: Bind<ResearchView>);
    /// Bind messages to a value or getter.
    #[must_use]
    pub fn messages<M>(mut self, value: impl IntoValue<Vec<ChatcnMessage>, M>) -> Self {
        self.messages = value.into_value();
        self
    }

    /// Bind status to a value or getter.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<StreamStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Bind error to a value or getter.
    #[must_use]
    pub fn error<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.error = value.into_value();
        self
    }

    /// Register the send handler.
    #[must_use]
    pub fn on_send(mut self, f: impl Fn((String, Vec<String>)) + 'static) -> Self {
        self.on_send = Some(Callback::from(f));
        self
    }

    /// Bind research to a value or getter.
    #[must_use]
    pub fn research<M>(mut self, value: impl IntoValue<ResearchState, M>) -> Self {
        self.research = value.into_value();
        self
    }

    /// Bind title to a value or getter.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Register the new research handler.
    #[must_use]
    pub fn on_new_research(mut self, f: impl Fn() + 'static) -> Self {
        self.on_new_research = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind modes to a value or getter.
    #[must_use]
    pub fn modes<M>(mut self, value: impl IntoValue<Vec<ComposerMode>, M>) -> Self {
        self.modes = value.into_value();
        self
    }

    /// Bind placeholder to a value or getter.
    #[must_use]
    pub fn placeholder<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.placeholder = value.into_value();
        self
    }

    /// Bind empty title to a value or getter.
    #[must_use]
    pub fn empty_title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.empty_title = value.into_value();
        self
    }

    /// Bind empty description to a value or getter.
    #[must_use]
    pub fn empty_description<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.empty_description = value.into_value();
        self
    }

    /// Bind suggestions to a value or getter.
    #[must_use]
    pub fn suggestions<M>(mut self, value: impl IntoValue<Vec<Suggestion>, M>) -> Self {
        self.suggestions = value.into_value();
        self
    }

    /// Bind tool kinds to a value or getter.
    #[must_use]
    pub fn tool_kinds<M>(mut self, value: impl IntoValue<BTreeMap<String, ResearchToolKind>, M>) -> Self {
        self.tool_kinds = value.into_value();
        self
    }

    /// Bind started at to a value or getter.
    #[must_use]
    pub fn started_at<M>(mut self, value: impl IntoValue<Option<Duration>, M>) -> Self {
        self.started_at = value.into_value();
        self
    }

    /// Bind duration ms to a value or getter.
    #[must_use]
    pub fn duration_ms<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.duration_ms = value.into_value();
        self
    }

    /// Bind full height to a value or getter.
    #[must_use]
    pub fn full_height<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.full_height = value.into_value();
        self
    }

    /// Register the open url handler.
    #[must_use]
    pub fn on_open_url(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_url = Some(Callback::from(f));
        self
    }
}
impl ResearchAgentProps {
    /// Initial active modes when locally owned.
    pub fn default_active_modes(mut self, value: Vec<String>) -> Self {
        self.active_modes = self.active_modes.with_default(value);
        self
    }
    /// Observe active modes changes.
    pub fn on_active_modes_change(mut self, action: impl Into<Callback<Vec<String>>>) -> Self {
        self.active_modes = self.active_modes.on_change(action);
        self
    }
}
impl ResearchAgentProps {
    /// Initial view when locally owned.
    pub fn default_view(mut self, value: ResearchView) -> Self {
        self.view = self.view.with_default(value);
        self
    }
    /// Observe view changes.
    pub fn on_view_change(mut self, action: impl Into<Callback<ResearchView>>) -> Self {
        self.view = self.view.on_change(action);
        self
    }
}

fn research_modes() -> Vec<ComposerMode> {
    vec![ComposerMode::new("deep-research", "Deep research", Icon::Search)]
}
fn words(value: &Json, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_owned)
}
fn source(url: String, title: Option<String>) -> ReportSource {
    ReportSource::new(title.unwrap_or_else(|| url.clone()), url)
}
fn classify(name: &str, extensions: &BTreeMap<String, ResearchToolKind>) -> Option<ResearchToolKind> {
    extensions.get(name).copied().or(match name {
        "web_search" | "search_web" | "search" => Some(ResearchToolKind::Search),
        "web_fetch" | "fetch_url" | "read_url" => Some(ResearchToolKind::Read),
        _ => None,
    })
}
fn plan(value: &Json) -> Vec<ResearchPlanStep> {
    let mut seen = BTreeSet::new();
    value
        .get("steps")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(|step| {
            let id = words(step, "id")?;
            if !seen.insert(id.clone()) {
                return None;
            }
            let status = match step.get("status").and_then(Json::as_str) {
                Some("active") => ResearchStepStatus::Active,
                Some("done") => ResearchStepStatus::Done,
                Some("skipped") => ResearchStepStatus::Skipped,
                _ => ResearchStepStatus::Pending,
            };
            Some(ResearchPlanStep::new(id, words(step, "title")?).status(status))
        })
        .collect()
}
fn report(value: &Json) -> Option<ResearchReportProps> {
    let markdown = value.get("markdown")?.as_str()?;
    let mut title = words(value, "title").unwrap_or_default();
    let mut sections = Vec::new();
    let mut heading = String::new();
    let mut blocks = Vec::new();
    let mut dek = None;
    let mut paragraph = Vec::new();
    let mut list = Vec::new();
    let mut ordered = false;
    let flush = |paragraph: &mut Vec<&str>, list: &mut Vec<String>, ordered, blocks: &mut Vec<ReportBlock>| {
        if !paragraph.is_empty() {
            blocks.push(ReportBlock::Paragraph(std::mem::take(paragraph).join(" ")));
        }
        if !list.is_empty() {
            blocks.push(ReportBlock::List {
                ordered,
                items: std::mem::take(list),
            });
        }
    };
    let mut lines = markdown.lines().peekable();
    while let Some(line) = lines.next() {
        let item = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .map(|item| (item, false))
            .or_else(|| {
                let (number, item) = line.split_once(". ")?;
                (!number.is_empty() && number.bytes().all(|n| n.is_ascii_digit())).then_some((item, true))
            });
        if let Some(h) = line.strip_prefix("# ") {
            if title.is_empty() {
                title = h.to_owned();
            }
        } else if let Some(h) = line.strip_prefix("## ") {
            flush(&mut paragraph, &mut list, ordered, &mut blocks);
            if heading.is_empty() && blocks.len() == 1 {
                if let Some(ReportBlock::Paragraph(words)) = blocks.first() {
                    dek = Some(words.clone());
                    blocks.clear();
                }
            }
            if !heading.is_empty() || !blocks.is_empty() {
                sections.push(ReportSection::new(
                    format!("section-{}", sections.len()),
                    std::mem::take(&mut heading),
                    std::mem::take(&mut blocks),
                ));
            }
            heading = h.to_owned();
        } else if let Some(h) = line.strip_prefix("### ") {
            flush(&mut paragraph, &mut list, ordered, &mut blocks);
            blocks.push(ReportBlock::H3(h.to_owned()));
        } else if let Some(quote) = line.strip_prefix("> ") {
            flush(&mut paragraph, &mut list, ordered, &mut blocks);
            blocks.push(ReportBlock::Quote(quote.to_owned()));
        } else if let Some((item, numbered)) = item {
            if !paragraph.is_empty() || ordered != numbered {
                flush(&mut paragraph, &mut list, ordered, &mut blocks);
            }
            ordered = numbered;
            list.push(item.to_owned());
        } else if line.contains('|') && lines.peek().is_some_and(|line| is_table_divider(line)) {
            flush(&mut paragraph, &mut list, ordered, &mut blocks);
            let head = table_cells(line);
            lines.next();
            let mut rows = Vec::new();
            while lines.peek().is_some_and(|line| line.contains('|')) {
                if let Some(row) = lines.next() {
                    rows.push(table_cells(row));
                }
            }
            blocks.push(ReportBlock::Table { head, rows });
        } else if line.trim().is_empty() {
            flush(&mut paragraph, &mut list, ordered, &mut blocks);
        } else {
            if !list.is_empty() {
                flush(&mut paragraph, &mut list, ordered, &mut blocks);
            }
            paragraph.push(line);
        }
    }
    flush(&mut paragraph, &mut list, ordered, &mut blocks);
    if !heading.is_empty() || !blocks.is_empty() {
        sections.push(ReportSection::new(
            format!("section-{}", sections.len()),
            heading,
            blocks,
        ));
    }
    let sources = value
        .get("sources")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| {
            if let Some(url) = v.as_str() {
                return Some(source(url.to_owned(), None));
            }
            Some(
                source(words(v, "url")?, words(v, "title"))
                    .snippet(words(v, "snippet"))
                    .quote(words(v, "quote")),
            )
        })
        .collect();
    Some(
        ResearchReportProps::new(title, sections)
            .dek(dek)
            .sources(sources)
            .date(words(value, "date"))
            .streaming(
                value
                    .get("state")
                    .and_then(Json::as_str)
                    .is_some_and(|s| s == "streaming"),
            ),
    )
}

fn table_cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    line.split('|').map(|cell| cell.trim().to_owned()).collect()
}

fn is_table_divider(line: &str) -> bool {
    line.contains('|')
        && table_cells(line).iter().all(|cell| {
            let markers = cell.trim_matches(':');
            markers.len() >= 3 && markers.bytes().all(|marker| marker == b'-')
        })
}

fn derive(p: &ResearchAgentProps) -> ResearchState {
    let given = read(&p.research);
    let messages = read(&p.messages);
    let stream = read(&p.status);
    let mut phase = ResearchPhase::Planning;
    let mut searches = Vec::new();
    let mut sources = BTreeMap::new();
    let mut reports = None;
    let mut reads = BTreeSet::new();
    let mut activity = Vec::new();
    let mut live = None;
    let mut steps = Vec::new();
    let mut title = read(&p.title).unwrap_or_else(|| title_of(&messages, "Research"));
    let kinds = read(&p.tool_kinds);
    let mut stopped = false;
    for part in messages.iter().flat_map(|m| &m.parts) {
        match part {
            ChatcnPart::Data { name, data, .. } if name == "research-plan" => {
                steps = plan(data);
                if let Some(topic) = words(data, "title") {
                    title = topic;
                }
            }
            ChatcnPart::Data { name, data, .. } if name == "research-report" => {
                if let Some(doc) = report(data) {
                    reports = Some(doc);
                    phase = ResearchPhase::Writing;
                }
            }
            ChatcnPart::SourceUrl { url, title, .. } => {
                sources.insert(url.clone(), source(url.clone(), title.clone()));
            }
            ChatcnPart::Tool(tool) => {
                let state = tool.display_state();
                stopped |= state == ToolDisplayState::Cancelled;
                let Some(kind) = classify(&tool.name, &kinds) else {
                    continue;
                };
                let input = tool.input.as_ref().unwrap_or(&Json::Null);
                let out = tool.output.as_ref().unwrap_or(&Json::Null);
                if kind == ResearchToolKind::Search {
                    phase = phase.max(ResearchPhase::Searching);
                    let query = words(input, "query").unwrap_or_default();
                    activity.push(ResearchActivity::new(
                        tool.tool_call_id.clone(),
                        ResearchActivityKind::Search,
                        query.clone(),
                    ));
                    if state.is_running() {
                        live = Some(ResearchCurrent::new(ResearchActivityKind::Search, query.clone()));
                    }
                    let items = out
                        .get("results")
                        .and_then(Json::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|v| {
                            let url = words(v, "url")?;
                            let name = words(v, "title").unwrap_or_else(|| url.clone());
                            sources.insert(
                                url.clone(),
                                source(url.clone(), Some(name.clone())).snippet(words(v, "snippet")),
                            );
                            Some(SearchResult::new(url, name).snippet(words(v, "snippet")))
                        })
                        .collect::<Vec<_>>();
                    searches.push(ResearchSearch {
                        id: tool.tool_call_id.clone(),
                        result: SearchResultsProps::new(query, items)
                            .loading(state.is_running() && out.is_null())
                            .error(tool.error_text.clone())
                            .total(out.get("total").and_then(Json::as_u64))
                            .duration(out.get("durationMs").and_then(Json::as_u64).map(Duration::from_millis)),
                    });
                } else if let Some(url) = words(input, "url") {
                    phase = phase.max(ResearchPhase::Reading);
                    let name = words(out, "title").unwrap_or_else(|| url.clone());
                    if state == ToolDisplayState::OutputAvailable {
                        reads.insert(url.clone());
                    }
                    if state.is_running() {
                        live =
                            Some(ResearchCurrent::new(ResearchActivityKind::Read, name.clone()).url(Some(url.clone())));
                    }
                    activity.push(
                        ResearchActivity::new(tool.tool_call_id.clone(), ResearchActivityKind::Read, name.clone())
                            .url(Some(url.clone())),
                    );
                    sources.insert(url.clone(), source(url, Some(name)));
                }
            }
            _ => {}
        }
    }
    searches.reverse();
    let found = u64::try_from(sources.len()).unwrap_or(u64::MAX);
    let read_count = u64::try_from(reads.len()).unwrap_or(u64::MAX);
    let status = if stream == StreamStatus::Error {
        ResearchStatus::Failed
    } else if stream.is_busy() {
        ResearchStatus::Running
    } else if stopped {
        ResearchStatus::Cancelled
    } else if reports.is_some() {
        ResearchStatus::Complete
    } else {
        ResearchStatus::Queued
    };
    let mut progress = ResearchProgressProps::new(title, status)
        .phase(phase)
        .plan(steps)
        .current(live)
        .activity(activity)
        .sources_found(Some(found))
        .sources_read(Some(read_count))
        .error(read(&p.error))
        .started_at(read(&p.started_at))
        .duration(read(&p.duration_ms).map(Duration::from_millis));
    progress.on_cancel = p.actions.stop.clone();
    if let Some(f) = p.actions.regenerate.clone() {
        progress = progress.on_retry(move || {
            f.call(None);
        });
    }
    let mut report = given.report.or(reports);
    let cited_urls = given.cited_urls.unwrap_or_else(|| {
        report
            .iter()
            .flat_map(|report| report.sources.iter())
            .map(|source| source.url.clone())
            .collect()
    });
    if let Some(report) = &report {
        for cited in &report.sources {
            sources.entry(cited.url.clone()).or_insert_with(|| cited.clone());
        }
    }
    let sources = given.sources.unwrap_or_else(|| sources.into_values().collect());
    if let Some(report) = &mut report {
        if report.sources.is_empty() {
            report.sources = sources.clone();
        }
        report.sources_read = report.sources_read.or(Some(read_count));
        report.on_open = p.on_open_url.clone();
    }
    ResearchState {
        progress: given.progress.or(Some(progress)),
        searches: given.searches.or(Some(searches)),
        report,
        sources: Some(sources),
        read_urls: Some(given.read_urls.unwrap_or(reads)),
        cited_urls: Some(cited_urls),
    }
}

/// Mount the research workspace and chat.
pub fn research_agent(p: ResearchAgentProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let view = use_model(p.view.clone());
        let modes = use_model(p.active_modes.clone());
        let available = p.modes.clone();
        let data = p.clone();
        let research = Computed::new(move || derive(&data));
        let active = Computed::new(move || {
            let set = modes.get().unwrap_or_default();
            read(&available)
                .into_iter()
                .filter(|m| set.contains(&m.id))
                .map(|m| m.id)
                .collect::<Vec<_>>()
        });
        let set = move |v| modes.set(v);
        let tool_modes = p.modes.clone();
        let switch: BlockSlot = Rc::new(move || {
            let available = tool_modes.clone();
            dynamic_view(
                move || read(&available),
                move |v| {
                    row(4.0)
                        .child(
                            mode_switcher(ModeSwitcherProps::default().modes(v.clone()))
                                .value(move || active.get())
                                .on_change(set),
                        )
                        .child(
                            mode_chips(ModeChipsProps::default().modes(v.clone()))
                                .value(move || active.get())
                                .on_change(set),
                        )
                },
            )
            .into_element()
        });
        let mut actions = p.actions.clone();
        if let Some(f) = p.on_send.clone() {
            actions.send = Some(Callback::new(move |prompt: BlockPrompt| {
                f.call((prompt.text, active.get_untracked())).is_some()
            }));
        }
        let rendered = p.clone();
        let modes_for_placeholder = p.modes.clone();
        let workspace = Signal::new(false);
        let parts: crate::chat_layouts::core::Parts = Rc::new(move |_, parts| {
            parts
                .data("research-plan", move |_| {
                    research_progress(move || {
                        let mut p = research.with(|r| r.progress.clone()).unwrap_or_default();
                        if research.with(|r| r.report.is_some()) {
                            p = p.on_open_report(move || {
                                view.set(ResearchView::Report);
                                workspace.set(true);
                            });
                        }
                        p
                    })
                })
                .data("research-report", move |_| {
                    control("research-agent-open-report", "Open report", move || {
                        view.set(ResearchView::Report);
                        workspace.set(true);
                    })
                })
        });
        let draft = Signal::new(String::new());
        let trace = move || {
            let (messages, status, err, placeholder) = (
                rendered.messages.clone(),
                rendered.status.clone(),
                rendered.error.clone(),
                rendered.placeholder.clone(),
            );
            let caps = modes_for_placeholder.clone();
            chat_surface(
                ChatbotProps {
                    error: err,
                    suggestions: rendered.suggestions.clone(),
                    empty_title: rendered.empty_title.clone(),
                    empty_description: rendered.empty_description.clone(),
                    ..ChatbotProps::default()
                        .header(ChatbotHeader::Hidden)
                        .messages(move || Some(read(&messages)))
                        .status(move || Some(read(&status)))
                        .placeholder(move || mode_placeholder(&read(&caps), &active.get(), &read(&placeholder)))
                        .attachments(false)
                        .actions(actions.clone())
                        .tool_renderers(rendered.tool_renderers.clone())
                },
                ChatSlots {
                    draft: Some(draft),
                    tools: Some(switch.clone()),
                    parts: Some(parts.clone()),
                    ..Default::default()
                },
            )
        };
        let sources = p.on_open_url.clone();
        let source_filter = Signal::new(SourceFilter::All);
        let searches = Computed::new(move || research.with(|r| r.searches.clone().unwrap_or_default()));
        let panel = move || {
            let open = sources.clone();
            shadcn::tabs(
                Bind::value(move || view.get().unwrap_or_default()).on_change(move |v| view.set(v)),
                move |cx| {
                    let open_result = open.clone();
                    let open_source = open.clone();
                    vec![
                        cx.list(|r| {
                            vec![
                                r.trigger(ResearchView::Search, "Results".to_owned()),
                                r.trigger(ResearchView::Report, "Report".to_owned()),
                                r.trigger(ResearchView::Sources, move || {
                                    format!(
                                        "Sources ({})",
                                        research.with(|r| r.sources.as_ref().map_or(0, Vec::len))
                                    )
                                }),
                            ]
                        }),
                        cx.content(ResearchView::Search)
                            .child(
                                column(8.0)
                                    .named("research-agent-results")
                                    .height(pct(100.0))
                                    .child(show(
                                        move || searches.with(Vec::is_empty),
                                        || text("Search results appear here."),
                                    ))
                                    .child(message_scroller_provider(
                                        MessageScrollerProps::default()
                                            .default_scroll_position(MessageScrollerDefaultScrollPosition::Start),
                                        move |scroller| {
                                            message_scroller()
                                                .flex_grow(1.0)
                                                .min_height(0.0)
                                                .child(scroller.viewport(
                                                    move || searches.get(),
                                                    |r: &ResearchSearch| (r.id.as_str(), false),
                                                    move |_, r| {
                                                        let open = open_result.clone();
                                                        div().padding(8.0).child(search_results(move || {
                                                            let mut props = r.with(|r| r.result.clone());
                                                            if let Some(f) = open.clone() {
                                                                props = props.on_result_click(move |v, _| {
                                                                    f.call(v.url);
                                                                });
                                                            }
                                                            props
                                                        }))
                                                    },
                                                ))
                                        },
                                    )),
                            )
                            .finish(),
                        cx.content(ResearchView::Report)
                            .child(
                                column(8.0)
                                    .named("research-agent-report")
                                    .child(show(
                                        move || research.with(|r| r.report.is_some()),
                                        move || {
                                            research_report(move || {
                                                research.with(|r| r.report.clone()).unwrap_or_default()
                                            })
                                        },
                                    ))
                                    .child(show(
                                        move || research.with(|r| r.report.is_none()),
                                        || text("The report appears here as it is written."),
                                    )),
                            )
                            .finish(),
                        cx.content(ResearchView::Sources)
                            .child(
                                column(8.0)
                                    .child(
                                        row(4.0).children(
                                            [
                                                (SourceFilter::All, "All"),
                                                (SourceFilter::Found, "Found"),
                                                (SourceFilter::Read, "Read"),
                                                (SourceFilter::Cited, "Cited"),
                                            ]
                                            .into_iter()
                                            .map(|(filter, label)| {
                                                control("research-agent-source-filter", label, move || {
                                                    source_filter.set(filter)
                                                })
                                                .aria_pressed(
                                                    move || Some(gui::Toggled::from(source_filter.get() == filter)),
                                                )
                                            }),
                                        ),
                                    )
                                    .child(
                                        crate::agents::sources(move || {
                                            let filter = source_filter.get();
                                            let entries = research.with(|r| {
                                                r.sources
                                                    .iter()
                                                    .flatten()
                                                    .filter_map(|source| {
                                                        let read = r
                                                            .read_urls
                                                            .as_ref()
                                                            .is_some_and(|urls| urls.contains(&source.url));
                                                        let cited = r
                                                            .cited_urls
                                                            .as_ref()
                                                            .is_some_and(|urls| urls.contains(&source.url));
                                                        let include = match filter {
                                                            SourceFilter::All => true,
                                                            SourceFilter::Found => !read && !cited,
                                                            SourceFilter::Read => read,
                                                            SourceFilter::Cited => cited,
                                                        };
                                                        let label = if cited {
                                                            "Cited"
                                                        } else if read {
                                                            "Read"
                                                        } else {
                                                            "Found"
                                                        };
                                                        include.then(|| {
                                                            Source::new(source.url.clone())
                                                                .title(Some(format!("{} ({label})", source.title)))
                                                                .snippet(source.snippet.clone())
                                                        })
                                                    })
                                                    .collect()
                                            });
                                            let mut props = SourcesProps::new(entries);
                                            props.on_open = open_source.clone();
                                            props
                                        })
                                        .default_open(true),
                                    ),
                            )
                            .finish(),
                    ]
                },
            )
            .keep_mounted(true)
            .height(pct(100.0))
            .into_element()
        };
        let header = p.clone();
        let width = Signal::new(0.0_f32);
        let wide = move || width.get() >= 760.0;
        let new = p.on_new_research.clone();
        let full = p.full_height.clone();
        column(0.0)
            .named("research-agent")
            .height(pct(100.0))
            .min_height(move || if read(&full) { 480.0 } else { 0.0 })
            .on_measured(move |gui::Placed { bounds: b, .. }| width.set(b.width))
            .overflow(Overflow::Hidden)
            .child(
                row(8.0)
                    .min_height(48.0)
                    .padding_x(12.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(
                        text_bound(move || {
                            read(&header.title).unwrap_or_else(|| title_of(&read(&header.messages), "Research agent"))
                        })
                        .font_weight(600)
                        .flex_grow(1.0),
                    )
                    .children(p.header_actions.as_ref().map(|f| f()))
                    .when_some(new, |d, f| {
                        d.child(control("research-agent-new", "New research", move || {
                            workspace.set(false);
                            view.set(ResearchView::Search);
                            f.call(());
                        }))
                    }),
            )
            .child(show(
                move || !wide(),
                move || {
                    row(6.0)
                        .padding(6.0)
                        .child(control("research-agent-show-chat", "Conversation", move || {
                            workspace.set(false)
                        }))
                        .child(control("research-agent-show-workspace", "Workspace", move || {
                            workspace.set(true)
                        }))
                },
            ))
            .child(
                div().height(pct(100.0)).flex_grow(1.0).min_height(0.0).child(
                    resizable_group()
                        .panel(
                            resizable_panel(trace)
                                .default_size(52.0)
                                .min_size(24.0)
                                .shown(move || wide() || !workspace.get()),
                        )
                        .handle(resizable_handle())
                        .panel(
                            resizable_panel(panel)
                                .default_size(48.0)
                                .min_size(24.0)
                                .shown(move || wide() || workspace.get()),
                        ),
                ),
            )
    })
    .into_element()
}
