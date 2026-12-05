//! Analysis history and staleness across source versions and dependent cells.

use std::collections::{BTreeMap, BTreeSet};

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Role, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::{NotebookCellProps, NotebookOutput, NotebookStatus, notebook_cell};
use crate::theme::use_chatcn;

/// A source at the version available to a new run.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AnalysisSource {
    /// Stable dependency name.
    pub name: String,
    /// Latest version.
    pub version: u64,
    /// Human-readable change since the previous version.
    pub change: Option<String>,
    /// Additional context for the source.
    pub meta: Option<String>,
}

impl AnalysisSource {
    /// A named source version.
    #[must_use]
    pub fn new(name: impl Into<String>, version: u64) -> Self {
        Self {
            name: name.into(),
            version,
            change: None,
            meta: None,
        }
    }
    setters!(change: Option<String>, meta: Option<String>);
}

/// The part of an analysis represented by a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnalysisCellKind {
    /// The question to answer.
    Question,
    /// Executable source.
    #[default]
    Code,
    /// A result produced by previous cells.
    Output,
    /// An explanatory note.
    Note,
}

/// A cell with the names it reads, writes and last observed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AnalysisCell {
    /// Unique stable cell id.
    pub id: String,
    /// Cell type.
    pub kind: AnalysisCellKind,
    /// A question, note, or output label.
    pub text: String,
    /// Executable source.
    pub code: String,
    /// Source language.
    pub language: String,
    /// Current kernel state.
    pub status: NotebookStatus,
    /// Result chunks.
    pub output: Vec<NotebookOutput>,
    /// Names read by this cell.
    pub reads: Vec<String>,
    /// Names defined by this cell.
    pub defines: Vec<String>,
    /// Observed versions of reads that are sources.
    pub ran_with: BTreeMap<String, u64>,
}

impl AnalysisCell {
    /// Create an empty cell.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: AnalysisCellKind) -> Self {
        Self {
            id: id.into(),
            kind,
            text: String::new(),
            code: String::new(),
            language: "python".into(),
            status: NotebookStatus::Idle,
            output: Vec::new(),
            reads: Vec::new(),
            defines: Vec::new(),
            ran_with: BTreeMap::new(),
        }
    }
    setters!(
        text: String, code: String, language: String, status: NotebookStatus, output: Vec<NotebookOutput>,
        reads: Vec<String>, defines: Vec<String>, ran_with: BTreeMap<String, u64>,
    );
}

/// Find stale cells in notebook order, with the first source or upstream cell that caused each result.
#[must_use]
pub fn analysis_stale_cells(cells: &[AnalysisCell], sources: &[AnalysisSource]) -> Vec<(String, String)> {
    let sources: BTreeMap<_, _> = sources.iter().map(|source| (source.name.as_str(), source)).collect();
    let mut stale_definitions = BTreeSet::new();
    let mut stale = Vec::new();
    for cell in cells {
        let reason = cell.reads.iter().find_map(|name| {
            if stale_definitions.contains(name.as_str()) {
                return Some(format!("{name} needs to be recomputed"));
            }
            let source = sources.get(name.as_str())?;
            (cell
                .ran_with
                .get(name)
                .is_some_and(|previous| *previous != source.version))
            .then(|| source.change.clone().unwrap_or_else(|| format!("{name} changed")))
        });
        for name in &cell.defines {
            if reason.is_some() {
                stale_definitions.insert(name.as_str());
            } else {
                stale_definitions.remove(name.as_str());
            }
        }
        if let Some(reason) = reason {
            stale.push((cell.id.clone(), reason));
        }
    }
    stale
}

/// Notebook contents and display state.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AnalysisNotebookProps {
    /// Notebook title.
    pub title: String,
    /// Ordered cells.
    pub cells: Vec<AnalysisCell>,
    /// Data sources visible to the notebook.
    pub sources: Vec<AnalysisSource>,
    /// Waiting for source data.
    pub loading: bool,
    /// Error loading the notebook.
    pub error: Option<String>,
    /// Label for an empty notebook.
    pub empty_text: String,
    /// Disable execution.
    pub disabled: bool,
}

impl Default for AnalysisNotebookProps {
    fn default() -> Self {
        Self {
            title: "Analysis".into(),
            cells: Vec::new(),
            sources: Vec::new(),
            loading: false,
            error: None,
            empty_text: "No analysis cells".into(),
            disabled: false,
        }
    }
}

impl AnalysisNotebookProps {
    setters!(
        title: String, cells: Vec<AnalysisCell>, sources: Vec<AnalysisSource>,
        loading: bool, error: Option<String>, empty_text: String, disabled: bool,
    );
}

/// A notebook with application-owned execution commands.
#[must_use]
pub struct AnalysisNotebook {
    props: Value<AnalysisNotebookProps>,
    hidden: Bind<bool>,
    run_cell: Option<Callback<String>>,
    run_all: Option<Callback<Vec<String>>>,
    run_stale: Option<Callback<Vec<String>>>,
    interrupt: Option<Callback<String>>,
    retry: Option<Callback<()>>,
}

/// Display an analysis and its dependency state.
pub fn analysis_notebook<M>(props: impl IntoValue<AnalysisNotebookProps, M>) -> AnalysisNotebook {
    AnalysisNotebook {
        props: props.into_value(),
        hidden: Bind::default_value(false),
        run_cell: None,
        run_all: None,
        run_stale: None,
        interrupt: None,
        retry: None,
    }
}

impl AnalysisNotebook {
    /// Bind the notebook-wide code disclosure.
    pub fn code_hidden(mut self, model: impl Into<gui::Model<bool>>) -> Self {
        self.hidden = self.hidden.with_model(model);
        self
    }
    /// Set initial code disclosure.
    pub fn default_code_hidden(mut self, hidden: bool) -> Self {
        self.hidden = self.hidden.with_default(hidden);
        self
    }
    /// Hear changes to global code disclosure.
    pub fn on_code_hidden_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.hidden = self.hidden.on_change(f);
        self
    }
    /// Request the execution of one cell, by id.
    pub fn on_run_cell(mut self, f: impl Fn(String) + 'static) -> Self {
        self.run_cell = Some(f.into());
        self
    }
    /// Request all executable cells, in order.
    pub fn on_run_all(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.run_all = Some(f.into());
        self
    }
    /// Request stale executable cells, in order.
    pub fn on_run_stale(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.run_stale = Some(f.into());
        self
    }
    /// Request interruption of one cell.
    pub fn on_interrupt(mut self, f: impl Fn(String) + 'static) -> Self {
        self.interrupt = Some(f.into());
        self
    }
    /// Request a fresh notebook after a load failure.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.retry = Some(Callback::new(move |()| f()));
        self
    }
}

fn run_bar(
    visible: impl Fn() -> bool + 'static,
    data: Computed<AnalysisNotebookProps>,
    stale: Computed<BTreeMap<String, String>>,
    cb: Callback<Vec<String>>,
    only_stale: bool,
) -> impl IntoElement {
    let eligible = move || {
        data.with(|p| {
            if p.disabled
                || p.cells
                    .iter()
                    .any(|cell| matches!(cell.status, NotebookStatus::Queued | NotebookStatus::Running))
            {
                return Vec::new();
            }
            p.cells
                .iter()
                .filter(|cell| {
                    cell.kind == AnalysisCellKind::Code
                        && (!only_stale || stale.with(|stale| stale.contains_key(&cell.id)))
                })
                .map(|cell| cell.id.clone())
                .collect::<Vec<_>>()
        })
    };
    show(visible, move || {
        let cb = cb.clone();
        button(ButtonVariant::Outline, ButtonSize::Sm)
            .named(if only_stale {
                "analysis-notebook-run-stale"
            } else {
                "analysis-notebook-run-all"
            })
            .child(text(if only_stale { "Run stale cells" } else { "Run all" }))
            .disabled(move || eligible().is_empty())
            .on_click(move |_| {
                let ids = gui::untracked(eligible);
                if !ids.is_empty() {
                    let _called = cb.call(ids);
                }
            })
    })
}

impl IntoElement for AnalysisNotebook {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let hidden = once::use_model(self.hidden.clone());
            let stale = Computed::new(move || {
                data.with(|p| {
                    analysis_stale_cells(&p.cells, &p.sources)
                        .into_iter()
                        .collect::<BTreeMap<_, _>>()
                })
            });
            let ready = move || data.with(|p| !p.loading && p.error.is_none());
            let c = use_chatcn();
            let run_cell = self.run_cell.clone();
            let interrupt = self.interrupt.clone();
            let retry = self.retry.clone();
            let can_retry = retry.is_some();
            div()
                .named("analysis-notebook")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(10.0)
                .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .child(self.run_all.clone().map(|cb| run_bar(ready, data, stale, cb, false)))
                        .child(self.run_stale.map(|cb| run_bar(ready, data, stale, cb, true)))
                        .child(
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .named("analysis-notebook-code")
                                .child(text_bound(move || {
                                    if hidden.get().unwrap_or_default() {
                                        "Show code".into()
                                    } else {
                                        "Hide code".into()
                                    }
                                }))
                                .on_click(move |_| hidden.set(!hidden.get_untracked().unwrap_or_default())),
                        ),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            if let Some(error) = &p.error {
                                error.clone()
                            } else if p.loading {
                                "Loading analysis".into()
                            } else if p.cells.is_empty() {
                                p.empty_text.clone()
                            } else {
                                stale.with(|cells| {
                                    if cells.is_empty() {
                                        String::new()
                                    } else {
                                        format!("{} stale cells", cells.len())
                                    }
                                })
                            }
                        })
                    })
                    .named("analysis-notebook-status")
                    .role(Role::Status),
                )
                .child(show(
                    move || can_retry && data.with(|p| p.error.is_some()),
                    move || {
                        let retry = retry.clone();
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .child(text("Retry"))
                            .on_click(move |_| {
                                if let Some(retry) = &retry {
                                    let _called = retry.call(());
                                }
                            })
                    },
                ))
                .child(each(
                    move || {
                        if ready() {
                            data.with(|p| p.cells.clone())
                        } else {
                            Vec::new()
                        }
                    },
                    |cell| cell.id.clone(),
                    move |row| {
                        let is_stale = move || stale.with(|stale| stale.contains_key(&row.key()));
                        let run = run_cell.clone();
                        let interrupt = interrupt.clone();
                        div()
                            .named("analysis-notebook-cell")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(6.0)
                            .padding_left(12.0)
                            .border_left(2.0)
                            .border_color(move || {
                                if is_stale() {
                                    c.get().status.amber.fg
                                } else {
                                    c.get().border
                                }
                            })
                            .child(text_bound(move || row.with_item(|cell| cell.text.clone())))
                            .child(show(is_stale, move || {
                                text_bound(move || {
                                    stale.with(|stale| {
                                        stale
                                            .get(&row.key())
                                            .map_or_else(String::new, |reason| format!("Stale · {reason}"))
                                    })
                                })
                            }))
                            .child(show(
                                move || {
                                    row.with_item(|cell| {
                                        matches!(cell.kind, AnalysisCellKind::Code | AnalysisCellKind::Output)
                                    })
                                },
                                move || {
                                    let run = run.clone();
                                    let interrupt = interrupt.clone();
                                    let mut cell = notebook_cell(move || {
                                        row.with_item(|cell| {
                                            NotebookCellProps::default()
                                                .code(cell.code.clone())
                                                .language(cell.language.clone())
                                                .status(cell.status)
                                                .outputs(cell.output.clone())
                                                .output_stale(is_stale())
                                                .plain(true)
                                                .disabled(data.with(|p| p.disabled))
                                        })
                                    })
                                    .code_collapsed_value(move || {
                                        row.with_item(|cell| cell.kind != AnalysisCellKind::Code)
                                            || hidden.get().unwrap_or_default()
                                    })
                                    .on_code_collapsed_change(move |value| hidden.set(value));
                                    if let Some(run) = run {
                                        cell = cell.on_run(move || {
                                            let _called = run.call(row.key());
                                        });
                                    }
                                    if let Some(interrupt) = interrupt {
                                        cell = cell.on_interrupt(move || {
                                            let _called = interrupt.call(row.key());
                                        });
                                    }
                                    cell
                                },
                            ))
                    },
                ))
        })
        .into_element()
    }
}
