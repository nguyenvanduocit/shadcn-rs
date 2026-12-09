//! Ask selected sources, inspect cited evidence, and use the same notebook for study.
use super::parts::Source;
use super::parts::{
    OnePress, TemplateAccount, TemplateLayout, action, alert, button_label, col, entered, heading, loading, pane,
    quiet, rail, row, shell, status, view_links, windowed,
};
use crate::audio::{AudioOverviewProps, OverviewQuestion, audio_overview};
use crate::content::{MarkdownProps, markdown};
use crate::knowledge::*;
use gui::Element;
use gui::component::once::component;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, FocusHandle, NamedKey, Signal, TextField};
/// Notebook views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KwView {
    /// The chat case.
    #[default]
    Chat,
    /// The sources case.
    Sources,
    /// The audio case.
    Audio,
    /// The study case.
    Study,
    /// The map case.
    Map,
}
/// Evidence panel tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KwPanel {
    /// The passage case.
    #[default]
    Passage,
    /// The chunks case.
    Chunks,
    /// The retrieval case.
    Retrieval,
}
/// A notebook source and its parsed evidence.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct KwSource {
    /// The source for this record.
    pub source: NotebookSource,
    /// The document for this record.
    pub document: Option<PdfDocument>,
    /// The chunks for this record.
    pub chunks: Option<ChunkInspectorProps>,
}
impl Default for KwSource {
    fn default() -> Self {
        Self {
            source: NotebookSource::new("", ""),
            document: Default::default(),
            chunks: Default::default(),
        }
    }
}
impl KwSource {
    setters!(source: NotebookSource, document: Option<PdfDocument>, chunks: Option<ChunkInspectorProps>);
}
/// A named passage in a notebook source.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct KwCitation {
    /// Stable identifier.
    pub id: String,
    /// The source id for this record.
    pub source_id: String,
    /// The span for this record.
    pub span: PdfSpan,
}
impl Default for KwCitation {
    fn default() -> Self {
        Self {
            id: Default::default(),
            source_id: Default::default(),
            span: PdfSpan::quote("", 1, ""),
        }
    }
}
impl KwCitation {
    setters!(id: String, source_id: String, span: PdfSpan);
}
/// Question and the ready sources selected at send time.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct KwQuestion {
    /// The question for this record.
    pub question: String,
    /// The source ids for this record.
    pub source_ids: Vec<String>,
}
impl Default for KwQuestion {
    fn default() -> Self {
        Self {
            question: Default::default(),
            source_ids: Default::default(),
        }
    }
}
impl KwQuestion {
    setters!(question: String, source_ids: Vec<String>);
}
/// One answer, the evidence it used, and optional scripted playback.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct KwAnswer {
    /// The markdown for this record.
    pub markdown: String,
    /// The citations for this record.
    pub citations: Vec<KwCitation>,
    /// The claims for this record.
    pub claims: Vec<UnsupportedClaimProps>,
    /// The queries for this record.
    pub queries: Vec<SubQuery>,
    /// The grounding for this record.
    pub grounding: Vec<GroundedSentence>,
    /// The retrieval for this record.
    pub retrieval: Option<RetrievalDebuggerProps>,
    /// The follow ups for this record.
    pub follow_ups: Vec<String>,
    /// The stream for this record.
    pub stream: Option<crate::Script>,
}
impl Default for KwAnswer {
    fn default() -> Self {
        Self {
            markdown: Default::default(),
            citations: Default::default(),
            claims: Default::default(),
            queries: Default::default(),
            grounding: Default::default(),
            retrieval: Default::default(),
            follow_ups: Default::default(),
            stream: Default::default(),
        }
    }
}
impl KwAnswer {
    setters!(markdown: String, citations: Vec<KwCitation>, claims: Vec<UnsupportedClaimProps>, queries: Vec<SubQuery>, grounding: Vec<GroundedSentence>, retrieval: Option<RetrievalDebuggerProps>, follow_ups: Vec<String>, stream: Option<crate::Script>);
}
/// A completed notebook turn.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct KwTurn {
    /// Stable identifier.
    pub id: String,
    /// The question for this record.
    pub question: String,
    /// The answer for this record.
    pub answer: KwAnswer,
}
impl Default for KwTurn {
    fn default() -> Self {
        Self {
            id: Default::default(),
            question: Default::default(),
            answer: Default::default(),
        }
    }
}
impl KwTurn {
    setters!(id: String, question: String, answer: KwAnswer);
}
/// Inputs for [`knowledge_workspace_app`].
#[derive(Clone)]
#[non_exhaustive]
pub struct KnowledgeWorkspaceAppProps {
    /// The notebook for this configuration.
    pub notebook: String,
    /// The detail for this configuration.
    pub detail: String,
    /// The sources for this configuration.
    pub sources: Vec<KwSource>,
    /// Initial selected when uncontrolled.
    pub default_selected: Option<Vec<String>>,
    /// The respond for this configuration.
    pub respond: Option<gui::Callback<KwQuestion, Result<KwAnswer, String>>>,
    /// The thread for this configuration.
    pub thread: Vec<KwTurn>,
    /// The summary for this configuration.
    pub summary: String,
    /// The suggestions for this configuration.
    pub suggestions: Vec<String>,
    /// The ingest for this configuration.
    pub ingest: Vec<IngestionFile>,
    /// Callback invoked for add source.
    pub on_add_source: Option<gui::Callback<()>>,
    /// The connections for this configuration.
    pub connections: Vec<SyncSource>,
    /// The overview for this configuration.
    pub overview: Option<AudioOverviewProps>,
    /// Callback invoked for overview ask.
    pub on_overview_ask: Option<gui::Callback<OverviewQuestion>>,
    /// The study for this configuration.
    pub study: StudyToolsProps,
    /// The briefing for this configuration.
    pub briefing: Option<CitedSpanPdfProps>,
    /// The mind map for this configuration.
    pub mind_map: Option<MindMapNode>,
    /// The graph for this configuration.
    pub graph: Option<KnowledgeGraphProps>,
    /// Initial view when uncontrolled.
    pub default_view: KwView,
    /// Initial study tab when uncontrolled.
    pub default_study_tab: StudyTab,
    /// Initial citation when uncontrolled.
    pub default_citation: Option<KwCitation>,
    /// Whether data is loading.
    pub loading: bool,
    /// The account for this configuration.
    pub account: TemplateAccount,
    /// The layout for this configuration.
    pub layout: TemplateLayout,
}
impl Default for KnowledgeWorkspaceAppProps {
    fn default() -> Self {
        Self {
            notebook: "Knowledge workspace".into(),
            detail: Default::default(),
            sources: Default::default(),
            default_selected: Default::default(),
            respond: Default::default(),
            thread: Default::default(),
            summary: Default::default(),
            suggestions: Default::default(),
            ingest: Default::default(),
            on_add_source: Default::default(),
            connections: Default::default(),
            overview: Default::default(),
            on_overview_ask: Default::default(),
            study: Default::default(),
            briefing: Default::default(),
            mind_map: Default::default(),
            graph: Default::default(),
            default_view: Default::default(),
            default_study_tab: Default::default(),
            default_citation: Default::default(),
            loading: Default::default(),
            account: Default::default(),
            layout: Default::default(),
        }
    }
}
impl KnowledgeWorkspaceAppProps {
    setters!(notebook: String, detail: String, sources: Vec<KwSource>, default_selected: Option<Vec<String>>, respond: Option<gui::Callback<KwQuestion,Result<KwAnswer,String>>>, thread: Vec<KwTurn>, summary: String, suggestions: Vec<String>, ingest: Vec<IngestionFile>, connections: Vec<SyncSource>, overview: Option<AudioOverviewProps>, study: StudyToolsProps, briefing: Option<CitedSpanPdfProps>, mind_map: Option<MindMapNode>, graph: Option<KnowledgeGraphProps>, default_view: KwView, default_study_tab: StudyTab, default_citation: Option<KwCitation>, loading: bool, account: TemplateAccount, layout: TemplateLayout);
    /// Set the handler.
    #[must_use]
    pub fn on_add_source(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_add_source = Some(gui::Callback::new(move |()| handler()));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_overview_ask(mut self, handler: impl Fn(OverviewQuestion) + 'static) -> Self {
        self.on_overview_ask = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the knowledge workspace app.
pub fn knowledge_workspace_app<M>(props: impl IntoValue<KnowledgeWorkspaceAppProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let source = Source::new(props);

        let c = crate::use_chatcn();
        let view = Signal::new(source.now(|p| p.default_view));
        let place = Signal::new(source.now(|p| p.default_citation.clone()));
        let panel_open = Signal::new(place.with_untracked(Option::is_some));
        let panel_tab = Signal::new(KwPanel::Passage);
        let review = Signal::new(None::<RetrievalDebuggerProps>);
        let evidence = Signal::new(Vec::<KwCitation>::new());
        let study_tab = Signal::new(source.now(|p| p.default_study_tab));
        let prompt = Signal::new(String::new());
        let input = TextField::new("");
        let focus = FocusHandle::new();
        let rows = Computed::new(move || source.read(|p| p.sources.clone()));
        let notes = Computed::new(move || rows.with(|r| r.iter().map(|r| r.source.clone()).collect::<Vec<_>>()));
        let ready = Computed::new(move || {
            notes.with(|r| {
                r.iter()
                    .filter(|r| r.status == NotebookSourceStatus::Ready)
                    .map(|r| r.id.clone())
                    .collect::<Vec<_>>()
            })
        });
        let selected_ids = Signal::new(
            source
                .now(|p| p.default_selected.clone())
                .unwrap_or_else(|| ready.get_untracked()),
        );
        let selected = Computed::new(move || notes.with(|v| notebook_answering(v, &selected_ids.get())));
        let _new_source = gui::watch(
            move || ready.get(),
            move |new, old| {
                let mut next = selected_ids.get_untracked();
                next.retain(|id| new.contains(id));
                for id in new {
                    if !old.contains(id) && !next.contains(id) {
                        next.push(id.clone());
                    }
                }
                selected_ids.set(next);
            },
        );
        let local = Signal::new(Vec::<KwTurn>::new());
        let running = Signal::new(None::<KwTurn>);
        let error = Signal::new(None::<(String, String)>);
        let announcement = Signal::new(String::new());
        let ids = Signal::new(0_u64);
        let guard = OnePress::new(move || running.with(Option::is_some));
        let history = Computed::new(move || {
            source.read(|p| {
                let mut rows = p.thread.clone();
                rows.extend(local.with(|r| {
                    r.iter()
                        .filter(|t| !p.thread.iter().any(|s| s.id == t.id))
                        .cloned()
                        .collect::<Vec<_>>()
                }));
                rows
            })
        });
        let ask = move |question: String| {
            let question = question.trim().to_owned();
            if question.is_empty() || running.with_untracked(Option::is_some) {
                return false;
            }
            let ids_now = selected.get_untracked();
            if ids_now.is_empty() {
                error.set(Some((
                    question,
                    "Select at least one ready source before asking.".into(),
                )));
                return false;
            }
            let Some(respond) = source.now(|p| p.respond.clone()) else {
                return false;
            };
            guard.run(|| {
                let request = KwQuestion::default().question(question.clone()).source_ids(ids_now);
                error.set(None);
                view.set(KwView::Chat);
                match respond.call(request) {
                    Some(Ok(answer)) => {
                        let next = (1..=history.with_untracked(Vec::len).saturating_add(1))
                            .map(|i| {
                                format!(
                                    "notebook-{}",
                                    ids.get_untracked().saturating_add(u64::try_from(i).unwrap_or(u64::MAX))
                                )
                            })
                            .find(|id| !history.with_untracked(|r| r.iter().any(|t| &t.id == id)));
                        let Some(id) = next else {
                            return;
                        };
                        ids.update(|n| *n = n.saturating_add(1));
                        let turn = KwTurn::default().id(id).question(question).answer(answer);
                        prompt.set(String::new());
                        if turn.answer.stream.is_some() {
                            running.set(Some(turn));
                        } else {
                            local.update(|r| r.push(turn));
                            announcement.set("Answer ready".into());
                        }
                    }
                    Some(Err(problem)) => error.set(Some((question, problem))),
                    None => error.set(Some((question, "The answer source is unavailable.".into()))),
                }
            });
            true
        };
        let show_cite = move |citation: KwCitation, all: Vec<KwCitation>| {
            if !rows.with_untracked(|r| r.iter().any(|s| s.source.id == citation.source_id)) {
                return;
            }
            evidence.set(all);
            place.set(Some(citation));
            panel_tab.set(KwPanel::Passage);
            panel_open.set(true);
        };
        let show_retrieval = move |value: RetrievalDebuggerProps| {
            review.set(Some(value));
            panel_tab.set(KwPanel::Retrieval);
            panel_open.set(true);
        };
        let current = Computed::new(move || {
            place.with(|p| {
                rows.with(|v| {
                    v.iter()
                        .find(|s| p.as_ref().is_some_and(|p| p.source_id == s.source.id))
                        .cloned()
                })
            })
        });
        let busy = move || source.read(|p| p.loading);
        let sidebar = rail(
            "knowledge-workspace-rail",
            move || source.read(|p| p.notebook.clone()),
            move || source.read(|p| p.detail.clone()),
            move || source.read(|p| p.account.clone()),
        )
        .child(view_links(&KW_TABS, view, move |v| {
            panel_open.set(false);
            view.set(v);
        }))
        .child(quiet(c, move || {
            format!("{} selected sources", selected.with(Vec::len))
        }));
        let main = pane("knowledge-workspace-app")
            .on_window_key(move |e| {
                if !e.is(NamedKey::Escape) {
                    return false;
                }
                if running.with_untracked(Option::is_some) {
                    running.set(None);
                    announcement.set("Answer stopped".into());
                    true
                } else if panel_open.get_untracked() {
                    panel_open.set(false);
                    true
                } else {
                    false
                }
            })
            .child(
                heading(1, move || {
                    match view.get() {
                        KwView::Chat => "Notebook chat",
                        KwView::Sources => "Sources",
                        KwView::Audio => "Audio overview",
                        KwView::Study => "Study",
                        KwView::Map => "Map",
                    }
                    .into()
                })
                .focusable()
                .track_focus(focus),
            )
            .child(status(move || announcement.get()))
            .child(loading(busy, "notebook", move || {
                dynamic_view(
                    move || view.get(),
                    move |tab| match tab {
                        KwView::Chat => col(10.0)
                            .child(show(
                                move || history.with(Vec::is_empty) && running.with(Option::is_none),
                                move || {
                                    col(8.0)
                                        .child(quiet(c, move || {
                                            source.read(|p| {
                                                if notes.with(Vec::is_empty) {
                                                    "Add sources to start a notebook.".into()
                                                } else if p.summary.is_empty() {
                                                    "Ask a question about the selected sources.".into()
                                                } else {
                                                    p.summary.clone()
                                                }
                                            })
                                        }))
                                        .child(windowed(
                                            33.0,
                                            112.0,
                                            Computed::new(move || source.read(|p| p.suggestions.clone())),
                                            Clone::clone,
                                            move |s| {
                                                button_label(
                                                    "knowledge-workspace-suggestion",
                                                    move || s.get(),
                                                    move || {
                                                        ask(s.get_untracked());
                                                    },
                                                )
                                            },
                                        ))
                                },
                            ))
                            .child(windowed(
                                130.0,
                                320.0,
                                history,
                                |r| r.id.clone(),
                                move |turn| answer_view(turn, show_cite, show_retrieval, ask),
                            ))
                            .child(dynamic_view(
                                move || running.with(|p| p.as_ref().map(|p| p.id.clone())),
                                move |id| {
                                    let Some(p) = running.get_untracked().filter(|p| Some(&p.id) == id.as_ref()) else {
                                        return None;
                                    };
                                    let script = p.answer.stream.clone()?;
                                    let stream = crate::ChatcnStream::play(script);
                                    let _done = gui::watch(
                                        move || stream.status(),
                                        move |state, _| {
                                            if !running.with_untracked(|r| r.as_ref().is_some_and(|r| r.id == p.id)) {
                                                return;
                                            }
                                            if *state == crate::StreamStatus::Ready {
                                                let mut result = p.clone();
                                                let text = stream_text(stream);
                                                if !text.is_empty() {
                                                    result.answer.markdown = text;
                                                }
                                                local.update(|v| v.push(result));
                                                running.set(None);
                                                announcement.set("Answer ready".into());
                                            } else if *state == crate::StreamStatus::Error {
                                                error.set(Some((
                                                    p.question.clone(),
                                                    "The answer stream failed. Try again.".into(),
                                                )));
                                                running.set(None);
                                            }
                                        },
                                    );
                                    Some(
                                        col(5.0).child(status(|| "Answering from your sources".into())).child(
                                            markdown(
                                                MarkdownProps::default()
                                                    .text(move || stream_text(stream))
                                                    .streaming(true)
                                                    .announce(false),
                                            ),
                                        ),
                                    )
                                },
                            ))
                            .child(show(
                                move || error.with(Option::is_some),
                                move || {
                                    col(4.0)
                                        .child(alert(move || {
                                            error.with(|e| e.as_ref().map(|e| e.1.clone()).unwrap_or_default())
                                        }))
                                        .child(action("knowledge-workspace-retry", "Try again", move || {
                                            if let Some((q, _)) = error.get_untracked() {
                                                ask(q);
                                            }
                                        }))
                                },
                            ))
                            .child(
                                row(6.0)
                                    .child(
                                        shadcn::textarea()
                                            .field(input)
                                            .model(prompt)
                                            .named("knowledge-workspace-prompt")
                                            .placeholder("Ask from the selected sources")
                                            .map(move |i| {
                                                i.aria_label("Ask from your sources").on_key_down(move |e| {
                                                    if entered(e, input) {
                                                        ask(prompt.get_untracked());
                                                        true
                                                    } else {
                                                        false
                                                    }
                                                })
                                            }),
                                    )
                                    .child(
                                        button_label(
                                            "knowledge-workspace-send",
                                            move || {
                                                if running.with(Option::is_some) {
                                                    "Stop".into()
                                                } else {
                                                    "Ask".into()
                                                }
                                            },
                                            move || {
                                                if running.with_untracked(Option::is_some) {
                                                    running.set(None);
                                                    announcement.set("Answer stopped".into());
                                                } else if !input.edit.with_untracked(|e| e.preedit().is_some()) {
                                                    ask(prompt.get_untracked());
                                                }
                                            },
                                        )
                                        .disabled(move || source.read(|p| p.respond.is_none())),
                                    ),
                            )
                            .child(status(move || {
                                format!("Answering from {} sources", selected.with(Vec::len))
                            }))
                            .into_element(),
                        KwView::Sources => col(10.0)
                            .child(
                                notebook_sources(move || NotebookSourcesProps::default().sources(notes.get()))
                                    .selected_value(move || selected.get())
                                    .on_selected_change(move |ids| selected_ids.set(ids))
                                    .on_add(move || {
                                        if let Some(f) = source.now(|p| p.on_add_source.clone()) {
                                            f.call(());
                                        }
                                    }),
                            )
                            .child(show(
                                move || source.read(|p| !p.ingest.is_empty()),
                                move || {
                                    ingestion_pipeline(move || {
                                        IngestionPipelineProps::default().files(source.read(|p| p.ingest.clone()))
                                    })
                                },
                            ))
                            .child(show(
                                move || source.read(|p| !p.connections.is_empty()),
                                move || {
                                    source_sync_grid(move || {
                                        SourceSyncGridProps::default().sources(source.read(|p| p.connections.clone()))
                                    })
                                },
                            ))
                            .into_element(),
                        KwView::Audio => col(6.0)
                            .child(show(
                                move || source.read(|p| p.overview.is_none()),
                                move || status(|| "No audio overview for this notebook yet".into()),
                            ))
                            .child(show(
                                move || source.read(|p| p.overview.is_some()),
                                move || {
                                    audio_overview(move || {
                                        let mut props = source.read(|p| p.overview.clone()).unwrap_or_default();
                                        if source.read(|p| p.on_overview_ask.is_some()) {
                                            props = props.on_ask(move |q| {
                                                if let Some(f) = source.now(|p| p.on_overview_ask.clone()) {
                                                    f.call(q);
                                                }
                                            });
                                        }
                                        props
                                    })
                                },
                            ))
                            .child(show(
                                move || {
                                    source.read(|p| {
                                        p.overview.as_ref().is_some_and(|o| {
                                            o.sources.iter().any(|s| !selected.with(|ids| ids.contains(&s.id)))
                                        })
                                    })
                                },
                                move || status(|| "The selected sources changed since this overview was made.".into()),
                            ))
                            .into_element(),
                        KwView::Study => col(10.0)
                            .child(
                                study_tools(move || source.read(|p| p.study.clone()))
                                    .tab(study_tab)
                                    .on_cite(move |id| {
                                        if let Some(citation) = history.with_untracked(|r| {
                                            r.iter()
                                                .rev()
                                                .flat_map(|r| r.answer.citations.iter())
                                                .find(|c| c.id == id)
                                                .cloned()
                                        }) {
                                            show_cite(citation.clone(), vec![citation]);
                                        }
                                    }),
                            )
                            .child(show(
                                move || source.read(|p| p.briefing.is_some()),
                                move || {
                                    cited_span_pdf(move || {
                                        source
                                            .read(|p| p.briefing.clone())
                                            .unwrap_or_else(|| CitedSpanPdfProps::new(PdfDocument::new("", Vec::new())))
                                    })
                                },
                            ))
                            .into_element(),
                        KwView::Map => col(8.0)
                            .child(show(
                                move || source.read(|p| p.mind_map.is_none() && p.graph.is_none()),
                                move || status(|| "No notebook map yet".into()),
                            ))
                            .child(show(
                                move || source.read(|p| p.mind_map.is_some()),
                                move || {
                                    mind_map(move || {
                                        MindMapProps::default().root(
                                            source
                                                .read(|p| p.mind_map.clone())
                                                .unwrap_or_else(|| MindMapNode::new("", "")),
                                        )
                                    })
                                    .on_ask(move |path| {
                                        ask(format!("What do the sources say about {}?", path.join(" › ")));
                                    })
                                },
                            ))
                            .child(show(
                                move || source.read(|p| p.graph.is_some()),
                                move || knowledge_graph(move || source.read(|p| p.graph.clone()).unwrap_or_default()),
                            ))
                            .into_element(),
                    },
                )
            }));
        let panel = pane("knowledge-workspace-evidence")
            .child(heading(2, || "Answer evidence".into()))
            .child(action("knowledge-workspace-close-evidence", "Close panel", move || {
                panel_open.set(false)
            }))
            .child(crate::observability::parts::segmented(
                c,
                "knowledge-workspace-evidence-tabs",
                "Evidence",
                vec![
                    ("Passage", KwPanel::Passage),
                    ("Chunks", KwPanel::Chunks),
                    ("Retrieval", KwPanel::Retrieval),
                ],
                move || panel_tab.get(),
                move |tab| panel_tab.set(tab),
            ))
            .child(dynamic_view(
                move || panel_tab.get(),
                move |v| match v {
                    KwPanel::Passage => col(6.0)
                        .child(show(
                            move || current.with(|s| s.as_ref().is_none_or(|s| s.document.is_none())),
                            move || status(|| "No parsed passage is available".into()),
                        ))
                        .child(show(
                            move || current.with(|s| s.as_ref().is_some_and(|s| s.document.is_some())),
                            move || {
                                pdf_viewer(move || {
                                    let doc = current
                                        .with(|s| s.as_ref().and_then(|s| s.document.clone()))
                                        .unwrap_or_else(|| PdfDocument::new("", Vec::new()));
                                    let spans = evidence.with(|v| {
                                        v.iter()
                                            .filter(|v| {
                                                place.with(|p| p.as_ref().is_some_and(|p| p.source_id == v.source_id))
                                            })
                                            .map(|v| v.span.clone())
                                            .collect()
                                    });
                                    PdfViewerProps::new(doc)
                                        .active_span(place.with(|p| p.as_ref().map(|p| p.span.id.clone())))
                                        .spans(spans)
                                })
                            },
                        ))
                        .into_element(),
                    KwPanel::Chunks => col(6.0)
                        .child(show(
                            move || current.with(|s| s.as_ref().is_none_or(|s| s.chunks.is_none())),
                            move || status(|| "No chunk information for this source".into()),
                        ))
                        .child(show(
                            move || current.with(|s| s.as_ref().is_some_and(|s| s.chunks.is_some())),
                            move || {
                                chunk_inspector(move || {
                                    current
                                        .with(|s| s.as_ref().and_then(|s| s.chunks.clone()))
                                        .unwrap_or_default()
                                })
                            },
                        ))
                        .into_element(),
                    KwPanel::Retrieval => col(6.0)
                        .child(show(
                            move || review.with(Option::is_none),
                            move || status(|| "Open retrieval from an answer".into()),
                        ))
                        .child(show(
                            move || review.with(Option::is_some),
                            move || retrieval_debugger(move || review.get().unwrap_or_default()),
                        ))
                        .into_element(),
                },
            ));
        shell(
            move || source.read(|p| p.layout),
            focus,
            sidebar,
            main,
            Some(("Answer evidence", panel_open, panel)),
            &[
                ("Ask from sources", "Enter", "Chat"),
                ("Stop answer or close evidence", "Escape", "Chat"),
                ("Review a card", "Space, 1 or 2", "Study"),
            ],
        )
    })
    .into_element()
}

const KW_TABS: [(KwView, &str, &str); 5] = [
    (KwView::Chat, "knowledge-workspace-chat", "Chat"),
    (KwView::Sources, "knowledge-workspace-sources", "Sources"),
    (KwView::Audio, "knowledge-workspace-audio", "Audio overview"),
    (KwView::Study, "knowledge-workspace-study", "Study"),
    (KwView::Map, "knowledge-workspace-map", "Map"),
];
fn stream_text(stream: crate::ChatcnStream) -> String {
    stream.with_messages(|m| {
        m.iter()
            .filter(|m| m.role == crate::contract::Role::Assistant)
            .flat_map(|m| {
                m.parts.iter().filter_map(|p| {
                    if let crate::contract::ChatcnPart::Text { text, .. } = p {
                        Some(text.as_str())
                    } else {
                        None
                    }
                })
            })
            .collect::<Vec<_>>()
            .join("")
    })
}
fn answer_view(
    turn: Computed<KwTurn>,
    cite: impl Fn(KwCitation, Vec<KwCitation>) + Copy + 'static,
    retrieval: impl Fn(RetrievalDebuggerProps) + Copy + 'static,
    ask: impl Fn(String) -> bool + Copy + 'static,
) -> gui::Div {
    let citations = Computed::new(move || turn.with(|t| t.answer.citations.clone()));
    let follow = Computed::new(move || turn.with(|t| t.answer.follow_ups.clone()));
    let markdown_link = move |url: String| {
        if let Some(id) = url.strip_prefix("#cite-") {
            let all = citations.get_untracked();
            if let Some(c) = all.iter().find(|c| c.id == id).cloned() {
                cite(c, all);
            }
        }
    };
    col(6.0)
        .child(heading(2, move || turn.with(|t| t.question.clone())))
        .child(show(
            move || turn.with(|t| !t.answer.queries.is_empty()),
            move || {
                query_rewrite(move || {
                    turn.with(|t| QueryRewriteProps::new(t.question.clone(), t.answer.queries.clone()))
                })
            },
        ))
        .child(markdown(
            MarkdownProps::default()
                .text(move || turn.with(|t| t.answer.markdown.clone()))
                .announce(false)
                .on_link(Some(gui::Callback::new(markdown_link))),
        ))
        .child(show(
            move || turn.with(|t| !t.answer.grounding.is_empty()),
            move || {
                grounding_meter(move || {
                    GroundingMeterProps::default().sentences(turn.with(|t| t.answer.grounding.clone()))
                })
            },
        ))
        .child(each(
            move || {
                turn.with(|t| {
                    let mut seen = std::collections::HashSet::new();
                    t.answer
                        .claims
                        .iter()
                        .filter(|claim| seen.insert(&claim.claim))
                        .cloned()
                        .collect()
                })
            },
            |claim| claim.claim.clone(),
            move |claim| {
                unsupported_claim(move || claim.item()).on_action(move || {
                    ask(format!(
                        "What evidence supports this claim? {}",
                        claim.item_untracked().claim
                    ));
                })
            },
        ))
        .child(windowed(
            34.0,
            150.0,
            citations,
            |c| c.id.clone(),
            move |c| {
                button_label(
                    "knowledge-workspace-citation",
                    move || c.with(|c| format!("Citation {} · page {}", c.id, c.span.page)),
                    move || cite(c.get_untracked(), citations.get_untracked()),
                )
            },
        ))
        .child(show(
            move || turn.with(|t| t.answer.retrieval.is_some()),
            move || {
                action("knowledge-workspace-retrieval", "Show retrieval", move || {
                    if let Some(props) = turn.with_untracked(|t| t.answer.retrieval.clone()) {
                        retrieval(props);
                    }
                })
            },
        ))
        .child(windowed(34.0, 120.0, follow, Clone::clone, move |s| {
            button_label(
                "knowledge-workspace-follow-up",
                move || s.get(),
                move || {
                    ask(s.get_untracked());
                },
            )
        }))
}
