//! Run prompt experiments, inspect regressions, and turn review decisions into dataset rows.
use super::parts::Source;
use super::parts::{
    OnePress, TemplateAccount, TemplateLayout, action, alert, button_label, col, heading, loading, pane, quiet, rail,
    row, shell, status, view_links, windowed,
};
use crate::evals::*;
use gui::Element;
use gui::component::once::component;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, FocusHandle, NamedKey, Signal};
/// Evaluation app views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EvpView {
    /// The playground case.
    #[default]
    Playground,
    /// The datasets case.
    Datasets,
    /// The experiments case.
    Experiments,
    /// The review case.
    Review,
    /// The scorers case.
    Scorers,
}
/// Prompt workspace tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EvpPlaygroundTab {
    /// The playground case.
    #[default]
    Playground,
    /// The versions case.
    Versions,
    /// The compare case.
    Compare,
}
/// Review workspace tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EvpReviewTab {
    /// The queue case.
    #[default]
    Queue,
    /// The pair case.
    Pair,
    /// The annotate case.
    Annotate,
}
/// Experiment lifecycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EvpRunState {
    /// The running case.
    #[default]
    Running,
    /// The done case.
    Done,
    /// The failed case.
    Failed,
}
/// A named dataset of editable or imported cases.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EvpDataset {
    /// Stable identifier.
    pub id: String,
    /// The name for this record.
    pub name: String,
    /// The detail for this record.
    pub detail: String,
    /// The rows for this record.
    pub rows: Vec<DatasetRow>,
    /// Whether editing is disabled.
    pub read_only: bool,
}
impl Default for EvpDataset {
    fn default() -> Self {
        Self {
            id: Default::default(),
            name: Default::default(),
            detail: Default::default(),
            rows: Default::default(),
            read_only: Default::default(),
        }
    }
}
impl EvpDataset {
    setters!(id: String, name: String, detail: String, rows: Vec<DatasetRow>, read_only: bool);
}
/// An experiment, its results and progress against a baseline.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EvpExperiment {
    /// Stable identifier.
    pub id: String,
    /// The name for this record.
    pub name: String,
    /// The dataset id for this record.
    pub dataset_id: String,
    /// The baseline for this record.
    pub baseline: Option<String>,
    /// The state for this record.
    pub state: EvpRunState,
    /// The rows for this record.
    pub rows: Vec<EvalRow>,
    /// The cases for this record.
    pub cases: Vec<EvalCase>,
    /// The case count for this record.
    pub case_count: usize,
    /// The summary for this record.
    pub summary: ExperimentSummaryProps,
    /// Error message, if any.
    pub error: Option<String>,
}
impl Default for EvpExperiment {
    fn default() -> Self {
        Self {
            id: Default::default(),
            name: Default::default(),
            dataset_id: Default::default(),
            baseline: Default::default(),
            state: Default::default(),
            rows: Default::default(),
            cases: Default::default(),
            case_count: Default::default(),
            summary: Default::default(),
            error: Default::default(),
        }
    }
}
impl EvpExperiment {
    setters!(id: String, name: String, dataset_id: String, baseline: Option<String>, state: EvpRunState, rows: Vec<EvalRow>, cases: Vec<EvalCase>, case_count: usize, summary: ExperimentSummaryProps, error: Option<String>);
}
/// A scorer description and observed average.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EvpScorerInfo {
    /// Stable identifier.
    pub id: String,
    /// The name for this record.
    pub name: String,
    /// The kind for this record.
    pub kind: String,
    /// The average for this record.
    pub average: Option<f64>,
}
impl Default for EvpScorerInfo {
    fn default() -> Self {
        Self {
            id: Default::default(),
            name: Default::default(),
            kind: Default::default(),
            average: Default::default(),
        }
    }
}
impl EvpScorerInfo {
    setters!(id: String, name: String, kind: String, average: Option<f64>);
}
/// Review queue, blind comparison and text annotation data.
#[derive(Clone)]
#[non_exhaustive]
pub struct EvpReview {
    /// The items for this record.
    pub items: Vec<ReviewItem>,
    /// The pair for this record.
    pub pair: Option<PairwiseVoteProps>,
    /// The annotation for this record.
    pub annotation: Option<SpanAnnotatorProps>,
}
impl Default for EvpReview {
    fn default() -> Self {
        Self {
            items: Default::default(),
            pair: Default::default(),
            annotation: Default::default(),
        }
    }
}
impl EvpReview {
    setters!(items: Vec<ReviewItem>, pair: Option<PairwiseVoteProps>, annotation: Option<SpanAnnotatorProps>);
}
/// Inputs for [`eval_platform_app`].
#[derive(Clone)]
#[non_exhaustive]
pub struct EvalPlatformAppProps {
    /// The project for this configuration.
    pub project: String,
    /// The prompt name for this configuration.
    pub prompt_name: String,
    /// The versions for this configuration.
    pub versions: Vec<PromptVersionEntry>,
    /// The deployments for this configuration.
    pub deployments: Vec<(String, String)>,
    /// Callback invoked for promote.
    pub on_promote: Option<Promote>,
    /// The playground for this configuration.
    pub playground: PlaygroundValue,
    /// The models for this configuration.
    pub models: Vec<PlaygroundModel>,
    /// The tools for this configuration.
    pub tools: Vec<PlaygroundTool>,
    /// Callback invoked for run.
    pub on_run: Option<gui::Callback<PlaygroundRequest>>,
    /// Callback invoked for stop.
    pub on_stop: Option<gui::Callback<()>>,
    /// The playground run for this configuration.
    pub playground_run: PlaygroundRun,
    /// The compare for this configuration.
    pub compare: Option<ModelCompareProps>,
    /// The datasets for this configuration.
    pub datasets: Vec<EvpDataset>,
    /// The experiments for this configuration.
    pub experiments: Vec<EvpExperiment>,
    /// Callback invoked for run experiment.
    pub on_run_experiment: Option<gui::Callback<String, EvpExperiment>>,
    /// The scorers for this configuration.
    pub scorers: Vec<EvalScorer>,
    /// The scorer info for this configuration.
    pub scorer_info: Vec<EvpScorerInfo>,
    /// The rubric for this configuration.
    pub rubric: Rubric,
    /// The judge name for this configuration.
    pub judge_name: String,
    /// The rubric sample for this configuration.
    pub rubric_sample: Option<RubricSample>,
    /// The rubric test for this configuration.
    pub rubric_test: RubricTest,
    /// Callback invoked for test rubric.
    pub on_test_rubric: Option<gui::Callback<Rubric>>,
    /// The review for this configuration.
    pub review: EvpReview,
    /// The review dataset id for this configuration.
    pub review_dataset_id: Option<String>,
    /// Initial view when uncontrolled.
    pub default_view: EvpView,
    /// Initial experiment id when uncontrolled.
    pub default_experiment_id: Option<String>,
    /// Initial dataset id when uncontrolled.
    pub default_dataset_id: Option<String>,
    /// Initial playground tab when uncontrolled.
    pub default_playground_tab: EvpPlaygroundTab,
    /// Initial review tab when uncontrolled.
    pub default_review_tab: EvpReviewTab,
    /// Initial labels when uncontrolled.
    pub default_labels: Vec<(String, ReviewLabel)>,
    /// Callback invoked for dataset change.
    pub on_dataset_change: Option<gui::Callback<(String, Vec<DatasetRow>)>>,
    /// Callback invoked for review label.
    pub on_review_label: Option<gui::Callback<(String, Option<ReviewLabel>)>>,
    /// Whether data is loading.
    pub loading: bool,
    /// Whether editing is disabled.
    pub read_only: bool,
    /// The account for this configuration.
    pub account: TemplateAccount,
    /// The now for this configuration.
    pub now: Option<i64>,
    /// The layout for this configuration.
    pub layout: TemplateLayout,
}
impl Default for EvalPlatformAppProps {
    fn default() -> Self {
        Self {
            project: "Eval platform".into(),
            prompt_name: "Assistant reply".into(),
            versions: Default::default(),
            deployments: Default::default(),
            on_promote: Default::default(),
            playground: Default::default(),
            models: Default::default(),
            tools: Default::default(),
            on_run: Default::default(),
            on_stop: Default::default(),
            playground_run: Default::default(),
            compare: Default::default(),
            datasets: Default::default(),
            experiments: Default::default(),
            on_run_experiment: Default::default(),
            scorers: Default::default(),
            scorer_info: Default::default(),
            rubric: Default::default(),
            judge_name: Default::default(),
            rubric_sample: Default::default(),
            rubric_test: Default::default(),
            on_test_rubric: Default::default(),
            review: Default::default(),
            review_dataset_id: Default::default(),
            default_view: Default::default(),
            default_experiment_id: Default::default(),
            default_dataset_id: Default::default(),
            default_playground_tab: Default::default(),
            default_review_tab: Default::default(),
            default_labels: Default::default(),
            on_dataset_change: Default::default(),
            on_review_label: Default::default(),
            loading: Default::default(),
            read_only: Default::default(),
            account: Default::default(),
            now: Default::default(),
            layout: Default::default(),
        }
    }
}
impl EvalPlatformAppProps {
    setters!(project: String, prompt_name: String, versions: Vec<PromptVersionEntry>, deployments: Vec<(String,String)>, on_promote: Option<Promote>, playground: PlaygroundValue, models: Vec<PlaygroundModel>, tools: Vec<PlaygroundTool>, playground_run: PlaygroundRun, compare: Option<ModelCompareProps>, datasets: Vec<EvpDataset>, experiments: Vec<EvpExperiment>, on_run_experiment: Option<gui::Callback<String,EvpExperiment>>, scorers: Vec<EvalScorer>, scorer_info: Vec<EvpScorerInfo>, rubric: Rubric, judge_name: String, rubric_sample: Option<RubricSample>, rubric_test: RubricTest, review: EvpReview, review_dataset_id: Option<String>, default_view: EvpView, default_experiment_id: Option<String>, default_dataset_id: Option<String>, default_playground_tab: EvpPlaygroundTab, default_review_tab: EvpReviewTab, default_labels: Vec<(String,ReviewLabel)>, loading: bool, read_only: bool, account: TemplateAccount, now: Option<i64>, layout: TemplateLayout);
    /// Set the handler.
    #[must_use]
    pub fn on_run(mut self, handler: impl Fn(PlaygroundRequest) + 'static) -> Self {
        self.on_run = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_stop = Some(gui::Callback::new(move |()| handler()));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_test_rubric(mut self, handler: impl Fn(Rubric) + 'static) -> Self {
        self.on_test_rubric = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_dataset_change(mut self, handler: impl Fn((String, Vec<DatasetRow>)) + 'static) -> Self {
        self.on_dataset_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_review_label(mut self, handler: impl Fn((String, Option<ReviewLabel>)) + 'static) -> Self {
        self.on_review_label = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the eval platform app.
pub fn eval_platform_app<M>(props: impl IntoValue<EvalPlatformAppProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let source = Source::new(props);

        let c = crate::use_chatcn();
        let view = Signal::new(source.now(|p| p.default_view));
        let active_run = Signal::new(source.now(|p| p.default_experiment_id.clone()));
        let active_set = Signal::new(source.now(|p| p.default_dataset_id.clone()));
        let play_tab = Signal::new(source.now(|p| p.default_playground_tab));
        let review_tab = Signal::new(source.now(|p| p.default_review_tab));
        let labels = Signal::new(source.now(|p| p.default_labels.clone()));
        let drafts = Signal::new(std::collections::BTreeMap::<String, Vec<DatasetRow>>::new());
        let started = Signal::new(Vec::<EvpExperiment>::new());
        let version_drafts = Signal::new(Vec::<PromptVersionEntry>::new());
        let draft = Signal::new(None::<PlaygroundValue>);
        let rubric = Signal::new(None::<Rubric>);
        let notices = Signal::new(String::new());
        let focus = FocusHandle::new();
        let locked = move || source.read(|p| p.read_only);
        let busy = move || source.read(|p| p.loading);
        let datasets = Computed::new(move || {
            source.read(|p| {
                let mut all = p.datasets.clone();
                for item in &mut all {
                    if let Some(rows) = drafts.with(|v| v.get(&item.id).cloned()) {
                        item.rows = rows;
                    }
                }
                all
            })
        });
        let runs = Computed::new(move || {
            source.read(|p| {
                let mut rows = p.experiments.clone();
                let added = started.with(|v| {
                    v.iter()
                        .filter(|r| !rows.iter().any(|v| v.id == r.id))
                        .cloned()
                        .collect::<Vec<_>>()
                });
                rows.splice(0..0, added);
                rows
            })
        });
        let run = Computed::new(move || {
            active_run.with(|id| runs.with(|r| r.iter().find(|r| id.as_ref() == Some(&r.id)).cloned()))
        });
        let dataset = Computed::new(move || {
            active_set.with(|id| datasets.with(|r| r.iter().find(|r| id.as_ref() == Some(&r.id)).cloned()))
        });
        let running = Computed::new(move || runs.with(|r| r.iter().find(|r| r.state == EvpRunState::Running).cloned()));
        let open_run = move |id: String| {
            active_run.set(Some(id));
            view.set(EvpView::Experiments);
        };
        let change_rows = move |id: String, rows: Vec<DatasetRow>| {
            if gui::untrack(locked) || !datasets.with_untracked(|p| p.iter().any(|p| p.id == id && !p.read_only)) {
                return false;
            }
            drafts.update(|p| {
                p.insert(id.clone(), rows.clone());
            });
            if let Some(f) = source.now(|p| p.on_dataset_change.clone()) {
                f.call((id, rows));
            }
            true
        };
        let run_guard = OnePress::new(move || running.with(Option::is_some));
        let start_run = move |id: String| {
            if gui::untrack(locked) {
                return;
            }
            if let Some(f) = source.now(|p| p.on_run_experiment.clone()) {
                run_guard.run(|| {
                    if let Some(run) = f.call(id) {
                        if run.id.is_empty() {
                            notices.set("The run is missing its identifier".into());
                            return;
                        }
                        let id = run.id.clone();
                        started.update(|r| {
                            r.retain(|v| v.id != id);
                            r.insert(0, run);
                        });
                        open_run(id);
                        notices.set("Experiment started".into());
                    }
                });
            }
        };
        let save_version = move |p: &PlaygroundValue, label: &str| -> Result<String, String> {
            if gui::untrack(locked) {
                return Err("This workspace is read only.".into());
            }
            let total = version_drafts
                .with_untracked(Vec::len)
                .saturating_add(source.now(|p| p.versions.len()));
            let id = (1..=total.saturating_add(1))
                .map(|n| format!("draft-{n}"))
                .find(|id| {
                    !version_drafts.with_untracked(|v| v.iter().any(|p| &p.id == id))
                        && !source.now(|p| p.versions.iter().any(|p| &p.id == id))
                })
                .ok_or_else(|| "No version identifier is available.".to_owned())?;
            let now = source.now(|p| p.now).unwrap_or_default();
            let entry = PromptVersionEntry::new(id.clone(), label, "You", now, p.system.clone());
            version_drafts.update(|v| v.insert(0, entry));
            notices.set("Prompt version saved".into());
            Ok(id)
        };
        let load_case = move |r: EvalRow| {
            let mut value = draft
                .get_untracked()
                .unwrap_or_else(|| source.now(|p| p.playground.clone()));
            value.messages = vec![PlaygroundMessage::new(PlaygroundRole::User, r.input)];
            draft.set(Some(value));
            play_tab.set(EvpPlaygroundTab::Playground);
            view.set(EvpView::Playground);
            notices.set("Case loaded into the playground".into());
        };
        let toolbar = rail(
            "eval-platform-rail",
            move || source.read(|p| p.project.clone()),
            move || source.read(|p| p.prompt_name.clone()),
            move || source.read(|p| p.account.clone()),
        )
        .child(view_links(&EVAL_TABS, view, move |v| view.set(v)))
        .child(quiet(c, move || {
            source.read(|p| {
                p.deployments
                    .iter()
                    .map(|(k, v)| format!("{k}: {v}"))
                    .collect::<Vec<_>>()
                    .join(" · ")
            })
        }));
        let body = pane("eval-platform-app")
            .on_window_key(move |e| {
                if e.is(NamedKey::Escape)
                    && view.get_untracked() == EvpView::Experiments
                    && active_run.with_untracked(Option::is_some)
                {
                    active_run.set(None);
                    true
                } else if e.is(NamedKey::Escape)
                    && view.get_untracked() == EvpView::Datasets
                    && active_set.with_untracked(Option::is_some)
                {
                    active_set.set(None);
                    true
                } else {
                    false
                }
            })
            .child(
                heading(1, move || match view.get() {
                    EvpView::Playground => "Playground".into(),
                    EvpView::Datasets => {
                        dataset.with(|v| v.as_ref().map_or_else(|| "Datasets".into(), |v| v.name.clone()))
                    }
                    EvpView::Experiments => {
                        run.with(|v| v.as_ref().map_or_else(|| "Experiments".into(), |v| v.name.clone()))
                    }
                    EvpView::Review => "Review".into(),
                    EvpView::Scorers => "Scorers".into(),
                })
                .focusable()
                .track_focus(focus),
            )
            .child(show(locked, move || status(|| "Viewer access · Read only".into())))
            .child(status(move || notices.get()))
            .child(show(
                move || view.get() != EvpView::Experiments && running.with(Option::is_some),
                move || {
                    row(6.0)
                        .child(quiet(c, move || {
                            running.with(|v| {
                                v.as_ref().map_or_else(String::new, |v| {
                                    format!(
                                        "{} is running · {} / {} cases",
                                        v.name,
                                        finished(&v.cases),
                                        total_cases(v)
                                    )
                                })
                            })
                        }))
                        .child(action("eval-platform-running", "Open experiment", move || {
                            if let Some(id) = running.with_untracked(|v| v.as_ref().map(|v| v.id.clone())) {
                                open_run(id);
                            }
                        }))
                },
            ))
            .child(loading(busy, "evaluation data", move || {
                dynamic_view(
                    move || view.get(),
                    move |v| match v {
                        EvpView::Playground => col(9.0)
                            .child(crate::observability::parts::segmented(
                                c,
                                "eval-platform-play-tabs",
                                "Prompt area",
                                vec![
                                    ("Playground", EvpPlaygroundTab::Playground),
                                    ("Versions", EvpPlaygroundTab::Versions),
                                    ("Compare", EvpPlaygroundTab::Compare),
                                ],
                                move || play_tab.get(),
                                move |v| play_tab.set(v),
                            ))
                            .child(dynamic_view(
                                move || play_tab.get(),
                                move |tab| match tab {
                                    EvpPlaygroundTab::Playground => prompt_playground(move || {
                                        let mut p = source.read(|p| {
                                            PromptPlaygroundProps::new(p.playground.clone(), p.models.clone())
                                                .tools(p.tools.clone())
                                                .run(p.playground_run.clone())
                                        });
                                        p.value =
                                            Some(draft.get().unwrap_or_else(|| source.read(|p| p.playground.clone())));
                                        p.on_run = source.read(|p| p.on_run.clone());
                                        p.on_stop = source.read(|p| p.on_stop.clone());
                                        p = p.disabled(locked()).on_value_change(move |v| {
                                            if !gui::untrack(locked) {
                                                draft.set(Some(v));
                                            }
                                        });
                                        if !locked() {
                                            p = p.on_save_version(save_version);
                                        }
                                        p
                                    }),
                                    EvpPlaygroundTab::Versions => prompt_versions(move || {
                                        let mut rows = version_drafts.get();
                                        rows.extend(source.read(|p| p.versions.clone()));
                                        let mut p = PromptVersionsProps::new(rows)
                                            .deployments(Some(source.read(|p| p.deployments.clone())))
                                            .now(source.read(|p| p.now));
                                        p.on_promote = if locked() {
                                            None
                                        } else {
                                            source.read(|p| p.on_promote.clone())
                                        };
                                        p
                                    }),
                                    EvpPlaygroundTab::Compare => col(6.0)
                                        .child(show(
                                            move || source.read(|p| p.compare.is_none()),
                                            move || status(|| "No model comparisons yet".into()),
                                        ))
                                        .child(show(
                                            move || source.read(|p| p.compare.is_some()),
                                            move || {
                                                model_compare(move || {
                                                    source
                                                        .read(|p| p.compare.clone())
                                                        .unwrap_or_else(|| ModelCompareProps::new(Vec::new()))
                                                })
                                            },
                                        ))
                                        .into_element(),
                                },
                            ))
                            .into_element(),
                        EvpView::Datasets => col(8.0)
                            .child(show(
                                move || dataset.with(Option::is_none),
                                move || {
                                    col(6.0)
                                        .child(show(
                                            move || datasets.with(Vec::is_empty),
                                            move || {
                                                status(|| {
                                                    "No datasets yet. Add cases before running an experiment.".into()
                                                })
                                            },
                                        ))
                                        .child(windowed(
                                            55.0,
                                            360.0,
                                            datasets,
                                            |d| d.id.clone(),
                                            move |d| {
                                                col(4.0)
                                                    .child(button_label(
                                                        "eval-platform-open-dataset",
                                                        move || d.with(|d| d.name.clone()),
                                                        move || {
                                                            active_set.set(Some(d.with_untracked(|d| d.id.clone())))
                                                        },
                                                    ))
                                                    .child(quiet(c, move || {
                                                        d.with(|d| format!("{} cases · {}", d.rows.len(), d.detail))
                                                    }))
                                            },
                                        ))
                                },
                            ))
                            .child(show(
                                move || dataset.with(Option::is_some),
                                move || {
                                    col(8.0)
                                        .child(
                                            row(5.0)
                                                .child(action(
                                                    "eval-platform-dataset-back",
                                                    "Back to datasets",
                                                    move || active_set.set(None),
                                                ))
                                                .child(
                                                    action("eval-platform-run-dataset", "Run experiment", move || {
                                                        if let Some(id) =
                                                            dataset.with_untracked(|d| d.as_ref().map(|d| d.id.clone()))
                                                        {
                                                            start_run(id);
                                                        }
                                                    })
                                                    .disabled(
                                                        move || {
                                                            locked() || source.read(|p| p.on_run_experiment.is_none())
                                                        },
                                                    ),
                                                ),
                                        )
                                        .child(show(
                                            move || {
                                                locked() || dataset.with(|d| d.as_ref().is_some_and(|d| d.read_only))
                                            },
                                            move || readonly_cases(dataset),
                                        ))
                                        .child(show(
                                            move || {
                                                !locked() && dataset.with(|d| d.as_ref().is_some_and(|d| !d.read_only))
                                            },
                                            move || {
                                                dataset_table(move || {
                                                    DatasetTableProps::default()
                                                        .rows(dataset.with(|d| d.as_ref().map(|d| d.rows.clone())))
                                                        .max_height(380.0)
                                                        .on_rows_change(move |rows| {
                                                            if let Some(id) = dataset
                                                                .with_untracked(|d| d.as_ref().map(|d| d.id.clone()))
                                                            {
                                                                change_rows(id, rows);
                                                            }
                                                        })
                                                })
                                            },
                                        ))
                                },
                            ))
                            .into_element(),
                        EvpView::Experiments => col(8.0)
                            .child(show(
                                move || run.with(Option::is_none),
                                move || {
                                    col(7.0)
                                        .child(show(
                                            move || runs.with(Vec::is_empty),
                                            move || {
                                                status(|| "Run an experiment from a dataset to compare answers.".into())
                                            },
                                        ))
                                        .child(windowed(
                                            58.0,
                                            390.0,
                                            runs,
                                            |r| r.id.clone(),
                                            move |r| {
                                                col(4.0)
                                                    .child(button_label(
                                                        "eval-platform-open-run",
                                                        move || r.with(|r| r.name.clone()),
                                                        move || open_run(r.with_untracked(|r| r.id.clone())),
                                                    ))
                                                    .child(quiet(c, move || {
                                                        r.with(|r| {
                                                            format!(
                                                                "{:?} · {} / {} cases",
                                                                r.state,
                                                                finished(&r.cases).max(r.rows.len()),
                                                                total_cases(r)
                                                            )
                                                        })
                                                    }))
                                            },
                                        ))
                                },
                            ))
                            .child(show(
                                move || run.with(Option::is_some),
                                move || {
                                    col(8.0)
                                        .child(action("eval-platform-run-back", "Back to experiments", move || {
                                            active_run.set(None)
                                        }))
                                        .child(show(
                                            move || {
                                                run.with(|r| r.as_ref().is_some_and(|r| r.state == EvpRunState::Failed))
                                            },
                                            move || {
                                                col(5.0)
                                                    .child(alert(move || {
                                                        run.with(|r| {
                                                            r.as_ref().and_then(|r| r.error.clone()).unwrap_or_else(
                                                                || {
                                                                    "Run failed. Check the evaluator and try again."
                                                                        .into()
                                                                },
                                                            )
                                                        })
                                                    }))
                                                    .child(
                                                        action("eval-platform-retry", "Run again", move || {
                                                            if let Some(id) = run.with_untracked(|r| {
                                                                r.as_ref().map(|r| r.dataset_id.clone())
                                                            }) {
                                                                start_run(id);
                                                            }
                                                        })
                                                        .disabled(move || {
                                                            locked() || source.read(|p| p.on_run_experiment.is_none())
                                                        }),
                                                    )
                                            },
                                        ))
                                        .child(show(
                                            move || {
                                                run.with(|r| {
                                                    r.as_ref().is_some_and(|r| r.state == EvpRunState::Running)
                                                })
                                            },
                                            move || {
                                                eval_run_progress(move || {
                                                    let mut cases = run.with(|r| {
                                                        r.as_ref().map_or_else(Vec::new, |r| r.cases.clone())
                                                    });
                                                    let declared = run.with(|r| r.as_ref().map_or(0, total_cases));
                                                    if declared <= 100_000 {
                                                        cases.resize(declared.max(cases.len()), EvalCase::Pending);
                                                    }
                                                    EvalRunProgressProps::default().cases(cases)
                                                })
                                            },
                                        ))
                                        .child(experiment_summary(move || {
                                            run.with(|r| {
                                                r.as_ref().map_or_else(ExperimentSummaryProps::default, |r| {
                                                    r.summary.clone().name(r.name.clone())
                                                })
                                            })
                                        }))
                                        .child(eval_results_table(move || {
                                            let r = run.get().unwrap_or_default();
                                            EvalResultsTableProps::default()
                                                .scorers(source.read(|p| p.scorers.clone()))
                                                .rows(r.rows)
                                                .baseline_label(r.baseline)
                                                .regressions_first(true)
                                                .max_height(360.0)
                                                .render_detail(move |item| {
                                                    col(6.0)
                                                        .child(gui::text(item.input.clone()))
                                                        .child(gui::text(item.expected.clone().unwrap_or_default()))
                                                        .child(gui::text(item.output.clone().unwrap_or_default()))
                                                        .child(action(
                                                            "eval-platform-load-case",
                                                            "Open in playground",
                                                            move || load_case(item.clone()),
                                                        ))
                                                        .into_element()
                                                })
                                        }))
                                },
                            ))
                            .into_element(),
                        EvpView::Review => col(8.0)
                            .child(crate::observability::parts::segmented(
                                c,
                                "eval-platform-review-tabs",
                                "Review type",
                                vec![
                                    ("Queue", EvpReviewTab::Queue),
                                    ("Compare", EvpReviewTab::Pair),
                                    ("Annotate", EvpReviewTab::Annotate),
                                ],
                                move || review_tab.get(),
                                move |v| review_tab.set(v),
                            ))
                            .child(dynamic_view(
                                move || review_tab.get(),
                                move |tab| match tab {
                                    EvpReviewTab::Queue => col(8.0)
                                        .child(show(
                                            move || !locked(),
                                            move || {
                                                review_queue(move || {
                                                    ReviewQueueProps::default()
                                                        .items(source.read(|p| p.review.items.clone()))
                                                        .labels(Some(labels.get()))
                                                        .on_label(move |(id, label)| {
                                                            if gui::untrack(locked) {
                                                                return;
                                                            }
                                                            labels.update(|v| {
                                                                v.retain(|(key, _)| *key != id);
                                                                if let Some(l) = label {
                                                                    v.push((id.clone(), l));
                                                                }
                                                            });
                                                            if let Some(f) = source.now(|p| p.on_review_label.clone()) {
                                                                f.call((id, label));
                                                            }
                                                        })
                                                })
                                            },
                                        ))
                                        .child(show(locked, move || {
                                            let items = Computed::new(move || {
                                                source.read(|p| {
                                                    p.review
                                                        .items
                                                        .iter()
                                                        .map(|i| (i.id.clone(), i.input.clone(), i.output.clone()))
                                                        .collect::<Vec<_>>()
                                                })
                                            });
                                            windowed(
                                                70.0,
                                                350.0,
                                                items,
                                                |i| i.0.clone(),
                                                move |i| {
                                                    col(6.0)
                                                        .child(gui::text_bound(move || i.with(|r| r.1.clone())))
                                                        .child(gui::text_bound(move || i.with(|r| r.2.clone())))
                                                },
                                            )
                                        }))
                                        .child(show(
                                            move || !locked() && source.read(|p| p.review_dataset_id.is_some()),
                                            move || {
                                                action(
                                                    "eval-platform-add-reviewed",
                                                    "Add flagged answers to dataset",
                                                    move || {
                                                        let Some(id) = source.now(|p| p.review_dataset_id.clone())
                                                        else {
                                                            return;
                                                        };
                                                        let Some(mut rows) = datasets.with_untracked(|v| {
                                                            v.iter().find(|d| d.id == id).map(|d| d.rows.clone())
                                                        }) else {
                                                            return;
                                                        };
                                                        let values = labels.get_untracked();
                                                        let old = rows.len();
                                                        for item in source.now(|p| p.review.items.clone()) {
                                                            if values.iter().any(|(id, status)| {
                                                                *id == item.id
                                                                    && matches!(
                                                                        status,
                                                                        ReviewLabel::Bad | ReviewLabel::Flag
                                                                    )
                                                            }) {
                                                                let key = format!("review:{}", item.id);
                                                                if !rows.iter().any(|r| r.id == key) {
                                                                    rows.push(DatasetRow::new(
                                                                        key,
                                                                        item.input,
                                                                        item.output,
                                                                    ));
                                                                }
                                                            }
                                                        }
                                                        let count = rows.len().saturating_sub(old);
                                                        if count > 0 && change_rows(id, rows) {
                                                            notices.set(format!("{count} reviewed answers added"));
                                                        }
                                                    },
                                                )
                                            },
                                        ))
                                        .into_element(),
                                    EvpReviewTab::Pair => col(8.0)
                                        .child(show(
                                            move || !locked() && source.read(|p| p.review.pair.is_some()),
                                            move || {
                                                pairwise_vote(move || {
                                                    source.read(|p| p.review.pair.clone()).unwrap_or_default()
                                                })
                                            },
                                        ))
                                        .child(show(
                                            move || locked() || source.read(|p| p.review.pair.is_none()),
                                            move || status(|| "No comparison available for review".into()),
                                        ))
                                        .into_element(),
                                    EvpReviewTab::Annotate => col(8.0)
                                        .child(show(
                                            move || !locked() && source.read(|p| p.review.annotation.is_some()),
                                            move || {
                                                span_annotator(move || {
                                                    source.read(|p| p.review.annotation.clone()).unwrap_or_default()
                                                })
                                            },
                                        ))
                                        .child(show(
                                            move || locked() || source.read(|p| p.review.annotation.is_none()),
                                            move || status(|| "No answer available to annotate".into()),
                                        ))
                                        .into_element(),
                                },
                            ))
                            .into_element(),
                        EvpView::Scorers => {
                            let rows = Computed::new(move || source.read(|p| p.scorer_info.clone()));
                            col(8.0)
                                .child(windowed(
                                    40.0,
                                    170.0,
                                    rows,
                                    |r| r.id.clone(),
                                    move |r| {
                                        col(3.0).child(quiet(c, move || {
                                            r.with(|r| {
                                                format!(
                                                    "{} · {} · {}",
                                                    r.name,
                                                    r.kind,
                                                    r.average
                                                        .map_or_else(|| "No average".into(), |s| format!("{s:.2}"))
                                                )
                                            })
                                        }))
                                    },
                                ))
                                .child(heading(2, move || {
                                    source.read(|p| {
                                        if p.judge_name.is_empty() {
                                            "Judge rubric".into()
                                        } else {
                                            p.judge_name.clone()
                                        }
                                    })
                                }))
                                .child(judge_rubric_editor(move || {
                                    let mut props = JudgeRubricEditorProps::default()
                                        .value(Some(rubric.get().unwrap_or_else(|| source.read(|p| p.rubric.clone()))))
                                        .sample(source.read(|p| p.rubric_sample.clone()))
                                        .test(source.read(|p| p.rubric_test.clone()));
                                    if !locked() {
                                        props.on_test = source.read(|p| p.on_test_rubric.clone());
                                        props = props.on_value_change(move |v| rubric.set(Some(v)));
                                    }
                                    props
                                }))
                                .into_element()
                        }
                    },
                )
            }));
        shell(
            move || source.read(|p| p.layout),
            focus,
            toolbar,
            body,
            None,
            &[
                ("Run prompt", "Mod+Enter", "Playground"),
                ("Back to list", "Escape", "Experiments"),
                ("Label good / bad / flag / skip", "G / B / F / S", "Review"),
            ],
        )
    })
    .into_element()
}

const EVAL_TABS: [(EvpView, &str, &str); 5] = [
    (EvpView::Playground, "eval-platform-playground", "Playground"),
    (EvpView::Datasets, "eval-platform-datasets", "Datasets"),
    (EvpView::Experiments, "eval-platform-experiments", "Experiments"),
    (EvpView::Review, "eval-platform-review", "Review"),
    (EvpView::Scorers, "eval-platform-scorers", "Scorers"),
];
fn finished(cases: &[EvalCase]) -> usize {
    cases
        .iter()
        .filter(|c| matches!(c, EvalCase::Pass | EvalCase::Fail | EvalCase::Error))
        .count()
}
fn total_cases(r: &EvpExperiment) -> usize {
    r.case_count.max(r.cases.len()).max(r.rows.len())
}
fn readonly_cases(dataset: Computed<Option<EvpDataset>>) -> gui::Div {
    let rows = Computed::new(move || {
        dataset.with(|d| {
            d.as_ref().map_or_else(Vec::new, |d| {
                d.rows
                    .iter()
                    .map(|r| (r.id.clone(), r.input.clone(), r.expected.clone()))
                    .collect()
            })
        })
    });
    windowed(
        58.0,
        380.0,
        rows,
        |r| r.0.clone(),
        move |r| {
            col(4.0)
                .child(gui::text_bound(move || r.with(|r| r.1.clone())))
                .child(gui::text_bound(move || r.with(|r| r.2.clone())))
        },
    )
}
