//! Files on their way into a vector index: upload, parse, chunk, embed and index as live steps. A rail sums the
//! stages (files past each one, its fill, the pages, chunks or vectors so far, failures at it); below it, a
//! windowed list gives each file a five-step track, its stage in words, Retry from the failed stage, Cancel or
//! Remove, and a status glyph. A file's name opens its per-stage output and timing.
//!
//! The work is the caller's: it passes each file's `status`, `stage`, `progress` inside the stage and the counts its
//! workers report. Failures and the finish are said once in a polite live region; progress never is. Retry,
//! Cancel and Remove are reported once per file until that file's status changes (or it leaves the data).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gui::component::{once, show};
use gui::list::{ListRow, ListState, virtual_each};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Calc, Callback, Computed, Element, Icon, Key, Live, NamedKey, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, skeleton};

use super::ingest_parts::{Tone, col, count, glyph, narrow, panel, quiet, row, tone_color, wide, widen};
use crate::code::format_bytes;
use crate::theme::{ChatcnHandle, use_chatcn};

glyph! {
    /// Two bars: pause.
    pause, PAUSE => "pause", r#"<rect x="14" y="3" width="5" height="18" rx="1"/><rect x="5" y="3" width="5" height="18" rx="1"/>"#;
}

/// A step on the way into the index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum IngestionStage {
    /// Sending the file.
    #[default]
    Upload,
    /// Reading its text.
    Parse,
    /// Splitting the text.
    Chunk,
    /// Turning chunks into vectors.
    Embed,
    /// Writing vectors into the index.
    Index,
}

impl IngestionStage {
    /// The five stages in order.
    pub const ALL: [Self; 5] = [Self::Upload, Self::Parse, Self::Chunk, Self::Embed, Self::Index];

    /// The stage's name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Upload => "Upload",
            Self::Parse => "Parse",
            Self::Chunk => "Chunk",
            Self::Embed => "Embed",
            Self::Index => "Index",
        }
    }

    const fn verb(self) -> &'static str {
        match self {
            Self::Upload => "Uploading",
            Self::Parse => "Parsing",
            Self::Chunk => "Chunking",
            Self::Embed => "Embedding",
            Self::Index => "Indexing",
        }
    }

    const fn unit(self) -> &'static str {
        match self {
            Self::Upload => "",
            Self::Parse => "pages",
            Self::Chunk => "chunks",
            Self::Embed | Self::Index => "vectors",
        }
    }

    const fn at(self) -> usize {
        match self {
            Self::Upload => 0,
            Self::Parse => 1,
            Self::Chunk => 2,
            Self::Embed => 3,
            Self::Index => 4,
        }
    }
}

/// Where one file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum IngestionStatus {
    /// Waiting its turn.
    #[default]
    Queued,
    /// In `stage`, with `progress`.
    Running,
    /// Held by a rate limit or quota; `reason` says until when.
    Waiting,
    /// In the index.
    Done,
    /// Stopped at `stage`; `error` says how to fix it.
    Failed,
    /// Stopped by the user.
    Canceled,
}

impl IngestionStatus {
    const fn pending(self) -> bool {
        matches!(self, Self::Queued | Self::Running | Self::Waiting)
    }

    fn look(self) -> Option<(Icon, Tone)> {
        match self {
            Self::Queued => None,
            Self::Running => Some((Icon::LoaderCircle, Tone::Busy)),
            Self::Waiting => Some((Icon::Clock, Tone::Warn)),
            Self::Done => Some((Icon::CircleCheck, Tone::Good)),
            Self::Failed => Some((Icon::CircleX, Tone::Bad)),
            Self::Canceled => Some((Icon::Minus, Tone::Muted)),
        }
    }
}

/// One file in the job.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct IngestionFile {
    /// Stable id.
    pub id: String,
    /// Its name with extension.
    pub name: String,
    /// Its size in bytes.
    pub size: u64,
    /// Where it is.
    pub status: IngestionStatus,
    /// The stage it is in (or failed at).
    pub stage: Option<IngestionStage>,
    /// Progress inside that stage, 0 to 1.
    pub progress: Option<f32>,
    /// Pages parsed.
    pub pages: Option<u64>,
    /// Chunks made.
    pub chunks: Option<u64>,
    /// Vectors embedded.
    pub embedded: Option<u64>,
    /// Vectors indexed.
    pub indexed: Option<u64>,
    /// Time each finished stage took.
    pub durations: Vec<(IngestionStage, Duration)>,
    /// Why it failed and how to fix it.
    pub error: Option<String>,
    /// Why it waits and until when.
    pub reason: Option<String>,
}

impl IngestionFile {
    /// A queued file.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, size: u64) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            size,
            status: IngestionStatus::Queued,
            stage: None,
            progress: None,
            pages: None,
            chunks: None,
            embedded: None,
            indexed: None,
            durations: Vec::new(),
            error: None,
            reason: None,
        }
    }
    setters!(
        status: IngestionStatus, stage: Option<IngestionStage>, progress: Option<f32>, pages: Option<u64>,
        chunks: Option<u64>, embedded: Option<u64>, indexed: Option<u64>, durations: Vec<(IngestionStage, Duration)>,
        error: Option<String>, reason: Option<String>,
    );

    /// How far through `stage` the file is, 0 to 1.
    #[must_use]
    pub fn share_of(&self, stage: IngestionStage) -> f32 {
        if self.status == IngestionStatus::Done {
            return 1.0;
        }
        match (self.status, self.stage) {
            (IngestionStatus::Queued, _) | (_, None) => 0.0,
            (_, Some(at)) if stage < at => 1.0,
            (IngestionStatus::Running | IngestionStatus::Waiting, Some(at)) if stage == at => {
                self.progress.unwrap_or(0.0).clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }

    /// Whether the file is past `stage`.
    #[must_use]
    pub fn past(&self, stage: IngestionStage) -> bool {
        self.share_of(stage) >= 1.0
    }

    /// The count a stage reports for this file.
    fn amount(&self, stage: IngestionStage) -> u64 {
        match stage {
            IngestionStage::Upload => {
                if self.past(stage) {
                    self.size
                } else {
                    0
                }
            }
            IngestionStage::Parse => self.pages.unwrap_or(0),
            IngestionStage::Chunk => self.chunks.unwrap_or(0),
            IngestionStage::Embed => self.embedded.unwrap_or(0),
            IngestionStage::Index => self.indexed.unwrap_or(0),
        }
    }

    /// The stage line under the name.
    fn line(&self) -> String {
        match (self.status, self.stage) {
            (IngestionStatus::Queued, _) => "Queued".into(),
            (IngestionStatus::Done, _) => match self.indexed {
                Some(n) => format!("Indexed · {} vectors", count(n)),
                None => "Indexed".into(),
            },
            (IngestionStatus::Canceled, _) => "Canceled".into(),
            (IngestionStatus::Waiting, _) => format!("Waiting · {}", self.reason.clone().unwrap_or_default()),
            (IngestionStatus::Failed, s) => self
                .error
                .clone()
                .unwrap_or_else(|| format!("Stopped at {}", s.unwrap_or_default().label())),
            (IngestionStatus::Running, Some(s)) => {
                let p = self.progress.unwrap_or(0.0).clamp(0.0, 1.0);
                let detail = match s {
                    IngestionStage::Upload => format!(
                        "{} of {}",
                        format_bytes(super::ingest_parts::whole(wide(self.size) * f64::from(p))),
                        format_bytes(self.size)
                    ),
                    IngestionStage::Parse => match self.pages {
                        Some(n) => format!("page {} of {}", super::ingest_parts::whole(wide(n) * f64::from(p)), n),
                        None => format!("{}%", super::ingest_parts::whole(f64::from(p) * 100.0)),
                    },
                    IngestionStage::Chunk => format!("{} chunks", count(self.chunks.unwrap_or(0))),
                    IngestionStage::Embed => format!(
                        "{} of {} vectors",
                        count(self.embedded.unwrap_or(0)),
                        count(self.chunks.unwrap_or(0))
                    ),
                    IngestionStage::Index => format!(
                        "{} of {}",
                        count(self.indexed.unwrap_or(0)),
                        count(self.embedded.or(self.chunks).unwrap_or(0))
                    ),
                };
                format!("{} · {detail}", s.verb())
            }
            (IngestionStatus::Running, None) => "Starting".into(),
        }
    }
}

/// Every string the pipeline shows besides the stage names and file lines.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct IngestionPipelineLabels {
    /// Before the file count while running (`Indexing 6 files`).
    pub running: String,
    /// The heading while paused.
    pub paused: String,
    /// Before the file count once all are settled (`Indexed 6 files`).
    pub done: String,
    /// Pause.
    pub pause: String,
    /// Resume.
    pub resume: String,
    /// Cancel every pending file.
    pub cancel_all: String,
    /// Retry every failed file.
    pub retry_all: String,
    /// The empty state's button.
    pub add_files: String,
    /// The empty state.
    pub empty: String,
    /// The details toggle, after the name.
    pub details: String,
}

impl Default for IngestionPipelineLabels {
    fn default() -> Self {
        Self {
            running: "Indexing".into(),
            paused: "Paused".into(),
            done: "Indexed".into(),
            pause: "Pause".into(),
            resume: "Resume".into(),
            cancel_all: "Cancel all".into(),
            retry_all: "Retry failed".into(),
            add_files: "Add files".into(),
            empty: "No files in this job yet".into(),
            details: "stage details".into(),
        }
    }
}

/// The job and what the app can do with it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct IngestionPipelineProps {
    /// The files, in order.
    pub files: Vec<IngestionFile>,
    /// The collection they go into.
    pub collection: Option<String>,
    /// The embedding model.
    pub model: Option<String>,
    /// Whether the job is paused; Pause and Resume appear with `on_paused_change`.
    pub paused: bool,
    /// Skeleton rows while the job loads.
    pub loading: bool,
    /// The file list's tallest height.
    pub max_height: f32,
    /// Every string.
    pub labels: IngestionPipelineLabels,
    /// Pause or resume the job.
    pub on_paused_change: Option<Callback<bool>>,
    /// Retry a failed or canceled file from its stage.
    pub on_retry: Option<Callback<String>>,
    /// Retry every failed file.
    pub on_retry_all: Option<Callback<()>>,
    /// Cancel a pending file.
    pub on_cancel: Option<Callback<String>>,
    /// Cancel every pending file.
    pub on_cancel_all: Option<Callback<()>>,
    /// Remove a settled file from the job.
    pub on_remove: Option<Callback<String>>,
    /// The empty state's button.
    pub on_add_files: Option<Callback<()>>,
}

impl Default for IngestionPipelineProps {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            collection: None,
            model: None,
            paused: false,
            loading: false,
            max_height: 360.0,
            labels: IngestionPipelineLabels::default(),
            on_paused_change: None,
            on_retry: None,
            on_retry_all: None,
            on_cancel: None,
            on_cancel_all: None,
            on_remove: None,
            on_add_files: None,
        }
    }
}

impl IngestionPipelineProps {
    setters!(
        files: Vec<IngestionFile>, collection: Option<String>, model: Option<String>, paused: bool, loading: bool,
        max_height: f32, labels: IngestionPipelineLabels,
    );

    /// Pause (`true`) or resume the job; adds Pause and Resume.
    #[must_use]
    pub fn on_paused_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_paused_change = Some(Callback::new(f));
        self
    }
    /// Retry a failed or canceled file from its stage.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(f));
        self
    }
    /// Cancel a pending file.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_cancel = Some(Callback::new(f));
        self
    }
    /// Remove a settled file.
    #[must_use]
    pub fn on_remove(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_remove = Some(Callback::new(f));
        self
    }

    /// Retry every failed file.
    #[must_use]
    pub fn on_retry_all(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry_all = Some(Callback::new(move |()| f()));
        self
    }
    /// Cancel every pending file.
    #[must_use]
    pub fn on_cancel_all(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel_all = Some(Callback::new(move |()| f()));
        self
    }
    /// Offer Add files in the empty state.
    #[must_use]
    pub fn on_add_files(mut self, f: impl Fn() + 'static) -> Self {
        self.on_add_files = Some(Callback::new(move |()| f()));
        self
    }
}

/// The ingestion pipeline.
#[must_use]
pub struct IngestionPipeline {
    props: Value<IngestionPipelineProps>,
}

/// Show files on their way into a vector index.
pub fn ingestion_pipeline<M>(props: impl IntoValue<IngestionPipelineProps, M>) -> IngestionPipeline {
    IngestionPipeline {
        props: props.into_value(),
    }
}

/// A row action the app hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Act {
    Retry,
    Cancel,
    Remove,
}

const ROW: f32 = 54.0;

/// Every file's id and status, as a bulk action saw them.
type Snapshot = Rc<Vec<(String, IngestionStatus)>>;

/// What the live region says: the failures and the finish, never the progress.
fn announcement(files: &[IngestionFile]) -> String {
    let failed: Vec<String> = files
        .iter()
        .filter(|f| f.status == IngestionStatus::Failed)
        .map(|f| format!("{} failed at {}", f.name, f.stage.unwrap_or_default().label()))
        .collect();
    let finished = !files.is_empty() && files.iter().all(|f| !f.status.pending());
    let mut out = failed.join(". ");
    if finished {
        if !out.is_empty() {
            out.push_str(". ");
        }
        out.push_str("Ingestion finished");
    }
    out
}

impl IntoElement for IngestionPipeline {
    #[expect(clippy::too_many_lines, reason = "one element's tree, read top to bottom")]
    fn into_element(self) -> Element {
        let source = self.props;
        once::component(move || {
            let c = use_chatcn();
            let live = source.clone();
            let data = Computed::new(move || crate::read(&live));
            let files = Computed::new(move || data.with(|p| Rc::new(p.files.clone())));
            let label = move |f: fn(&IngestionPipelineLabels) -> String| data.with(|p| f(&p.labels));
            let handlers = source;
            let props_now: Rc<dyn Fn() -> IngestionPipelineProps> =
                Rc::new(move || gui::untrack(|| crate::read(&handlers)));
            // Reports once per file and action until the file's status changes or it leaves.
            let asked: Signal<HashMap<(String, Act), IngestionStatus>> = Signal::new(HashMap::new());
            let open: Signal<HashSet<String>> = Signal::new(HashSet::new());
            // Retry all / Cancel all report once per snapshot of the files' ids and statuses.
            let bulk_asked: Signal<HashMap<Act, Snapshot>> = Signal::new(HashMap::new());
            let snapshot =
                move || Rc::new(files.with(|f| f.iter().map(|x| (x.id.clone(), x.status)).collect::<Vec<_>>()));
            let _prune = gui::watch(
                move || files.with(|f| f.iter().map(|x| (x.id.clone(), x.status)).collect::<Vec<_>>()),
                move |now, _| {
                    if bulk_asked.with_untracked(|b| b.values().any(|s| s.as_slice() != now.as_slice())) {
                        bulk_asked.update(|b| b.retain(|_, s| s.as_slice() == now.as_slice()));
                    }
                    let keep: HashMap<&str, IngestionStatus> = now.iter().map(|(id, s)| (id.as_str(), *s)).collect();
                    if asked.with_untracked(|a| a.iter().any(|((id, _), s)| keep.get(id.as_str()) != Some(s))) {
                        asked.update(|a| a.retain(|(id, _), s| keep.get(id.as_str()) == Some(s)));
                    }
                    if open.with_untracked(|o| o.iter().any(|id| !keep.contains_key(id.as_str()))) {
                        open.update(|o| o.retain(|id| keep.contains_key(id.as_str())));
                    }
                },
            );
            let report = {
                let props_now = props_now.clone();
                Rc::new(move |act: Act, id: String, status: IngestionStatus| {
                    let key = (id.clone(), act);
                    if asked.with_untracked(|a| a.get(&key) == Some(&status)) {
                        return;
                    }
                    let p = props_now();
                    let f = match act {
                        Act::Retry => p.on_retry,
                        Act::Cancel => p.on_cancel,
                        Act::Remove => p.on_remove,
                    };
                    if let Some(f) = f {
                        asked.update(|a| {
                            a.insert(key, status);
                        });
                        let _called = f.call(id);
                    }
                })
            };
            let bulk = {
                let props_now = props_now.clone();
                Rc::new(move |act: Act| {
                    let now = gui::untrack(snapshot);
                    if bulk_asked.with_untracked(|b| b.get(&act).is_some_and(|s| *s == now)) {
                        return;
                    }
                    let p = props_now();
                    let f = if act == Act::Retry {
                        p.on_retry_all
                    } else {
                        p.on_cancel_all
                    };
                    if let Some(f) = f {
                        bulk_asked.update(|b| {
                            b.insert(act, now);
                        });
                        let _called = f.call(());
                    }
                })
            };
            let n = move || files.with(|f| f.len());
            let settled = move || files.with(|f| !f.is_empty() && f.iter().all(|x| !x.status.pending()));
            let heading = move || {
                data.with(|p| {
                    let n = p.files.len();
                    let files = if n == 1 { "file".to_owned() } else { "files".to_owned() };
                    if p.paused && !settled() {
                        p.labels.paused.clone()
                    } else if settled() {
                        format!("{} {n} {files}", p.labels.done)
                    } else {
                        format!("{} {n} {files}", p.labels.running)
                    }
                })
            };

            // Header.
            let pn1 = props_now.clone();
            let (bulk2, bulk3) = (bulk.clone(), bulk);
            let header = row(10.0)
                .align_items(Align::Start)
                .child(
                    div()
                        .padding_top(2.0)
                        .text_color(move || {
                            if settled() {
                                c.get().status.green.fg
                            } else {
                                c.get().status.blue.fg
                            }
                        })
                        .child(gui::component::dynamic_view(
                            move || {
                                if settled() {
                                    Icon::CircleCheck
                                } else if data.with(|p| p.paused) {
                                    pause()
                                } else {
                                    Icon::LoaderCircle
                                }
                            },
                            |g: &Icon| glyph(*g, 16.0),
                        )),
                )
                .child(
                    col(2.0)
                        .flex_grow(1.0)
                        .child(
                            text_bound(heading)
                                .named("ingestion-pipeline-title")
                                .role(Role::Heading)
                                .font_weight(600)
                                .text_size(14.0),
                        )
                        .child(quiet(c, move || {
                            data.with(|p| {
                                let mut parts = Vec::new();
                                if let Some(col) = &p.collection {
                                    parts.push(format!("into {col}"));
                                }
                                if let Some(m) = &p.model {
                                    parts.push(m.clone());
                                }
                                parts.join(" · ")
                            })
                        })),
                )
                .child(show(
                    move || data.with(|p| p.on_paused_change.is_some()) && !settled() && n() > 0,
                    move || {
                        let pn = pn1.clone();
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .child(gui::component::dynamic_view(
                                move || data.with(|p| p.paused),
                                |paused: &bool| glyph(if *paused { crate::icons::play() } else { pause() }, 14.0),
                            ))
                            .child(text_bound(move || {
                                if data.with(|p| p.paused) {
                                    label(|l| l.resume.clone())
                                } else {
                                    label(|l| l.pause.clone())
                                }
                            }))
                            .into_div()
                            .named("ingestion-pipeline-pause")
                            .on_click(move |_| {
                                let p = pn();
                                if let Some(f) = p.on_paused_change {
                                    let _called = f.call(!p.paused);
                                }
                            })
                    },
                ))
                .child(show(
                    move || {
                        data.with(|p| p.on_retry_all.is_some())
                            && files.with(|f| f.iter().any(|x| x.status == IngestionStatus::Failed))
                    },
                    move || {
                        let bulk = bulk2.clone();
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .child(text_bound(move || label(|l| l.retry_all.clone())))
                            .into_div()
                            .named("ingestion-pipeline-retry-all")
                            .on_click(move |_| bulk(Act::Retry))
                    },
                ))
                .child(show(
                    move || {
                        data.with(|p| p.on_cancel_all.is_some()) && files.with(|f| f.iter().any(|x| x.status.pending()))
                    },
                    move || {
                        let bulk = bulk3.clone();
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .child(text_bound(move || label(|l| l.cancel_all.clone())))
                            .into_div()
                            .named("ingestion-pipeline-cancel-all")
                            .on_click(move |_| bulk(Act::Cancel))
                    },
                ));

            // The rail.
            let rail = row(16.0)
                .named("ingestion-pipeline-rail")
                .role(Role::List)
                .aria_label("Stages")
                .align_items(Align::Start)
                .children(IngestionStage::ALL.into_iter().map(move |stage| {
                    let past = move || files.with(|f| f.iter().filter(|x| x.past(stage)).count());
                    let fill = move || {
                        files.with(|f| {
                            let sum: f64 = f.iter().map(|x| f64::from(x.share_of(stage))).sum();
                            narrow(sum / widen(f.len().max(1)))
                        })
                    };
                    let failed = move || {
                        files.with(|f| {
                            f.iter()
                                .filter(|x| x.status == IngestionStatus::Failed && x.stage == Some(stage))
                                .count()
                        })
                    };
                    let amount =
                        move || files.with(|f| f.iter().map(|x| x.amount(stage)).fold(0_u64, u64::saturating_add));
                    col(6.0)
                        .named("ingestion-pipeline-stage")
                        .role(Role::ListItem)
                        .aria_label(move || Some(format!("{}, {} of {} files", stage.label(), past(), n())))
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .child(
                            row(4.0)
                                .justify_content(Justify::Between)
                                .text_size(12.0)
                                .child(text(stage.label()).font_weight(500))
                                .child(
                                    text_bound(move || format!("{}/{}", past(), n()))
                                        .tabular_nums(true)
                                        .text_color(move || c.get().fg_muted),
                                ),
                        )
                        .child(
                            div()
                                .aria_hidden(true)
                                .height(4.0)
                                .radius(999.0)
                                .overflow(Overflow::Hidden)
                                .background(move || c.get().fill)
                                .child(
                                    div()
                                        .width(pct(100.0))
                                        .height(pct(100.0))
                                        .background(move || c.get().fg)
                                        .translate_x(move || Calc::fraction(fill() - 1.0)),
                                ),
                        )
                        .child(
                            row(4.0)
                                .align_items(Align::Baseline)
                                .child(
                                    text_bound(move || {
                                        let a = amount();
                                        if stage == IngestionStage::Upload {
                                            format_bytes(a).split(' ').next().unwrap_or_default().to_owned()
                                        } else {
                                            count(a)
                                        }
                                    })
                                    .named("ingestion-pipeline-amount")
                                    .font_weight(600)
                                    .tabular_nums(true),
                                )
                                .child(quiet(c, move || {
                                    if stage == IngestionStage::Upload {
                                        format_bytes(amount()).split(' ').nth(1).unwrap_or_default().to_owned()
                                    } else {
                                        stage.unit().to_owned()
                                    }
                                })),
                        )
                        .child(show(
                            move || failed() > 0,
                            move || {
                                row(4.0)
                                    .named("ingestion-pipeline-stage-failed")
                                    .text_size(12.0)
                                    .text_color(move || c.get().status.red.fg)
                                    .child(glyph(Icon::CircleX, 12.0))
                                    .child(text_bound(move || format!("{} failed", failed())))
                            },
                        ))
                }));

            // The files.
            let list = ListState::new(ROW);
            let max = data.with_untracked(|p| p.max_height);
            list.fit_rows(Some(max));
            let at = move |i: u64| files.with(|f| usize::try_from(i).ok().and_then(|i| f.get(i)).cloned());
            let body = virtual_each(
                &list,
                move || u64::try_from(n()).unwrap_or(0),
                move |i| at(i).map_or(i, |f| gui::key_of(&f.id)),
                move |r: ListRow| {
                    let report = report.clone();
                    let file = move || at(r.index()).unwrap_or_else(|| IngestionFile::new("", "", 0));
                    file_row(c, data, file, open, asked, report)
                },
            );

            panel(c, "ingestion-pipeline")
                .role(Role::Region)
                .aria_label(move || Some(heading()))
                .radius(move || c.get().radius.xl)
                .child(
                    col(14.0)
                        .padding(14.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .child(header)
                        .child(rail.display(move || if n() > 0 { Display::Flex } else { Display::None })),
                )
                .child(
                    div()
                        .named("ingestion-pipeline-announce")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .position(Position::Absolute)
                        .size(1.0)
                        .overflow(Overflow::Hidden)
                        .opacity(0.0)
                        .child(text_bound(move || files.with(|f| announcement(f)))),
                )
                .child(show(
                    move || data.with(|p| p.loading),
                    move || {
                        col(0.0)
                            .named("ingestion-pipeline-loading")
                            .children((0..3).map(move |_| {
                                row(12.0).padding(14.0).child(skeleton().size(16.0)).child(
                                    col(6.0)
                                        .flex_grow(1.0)
                                        .child(skeleton().width(200.0).height(12.0))
                                        .child(skeleton().width(120.0).height(6.0)),
                                )
                            }))
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.loading && p.files.is_empty()),
                    move || {
                        let props_now = props_now.clone();
                        col(10.0)
                            .named("ingestion-pipeline-empty")
                            .align_items(Align::Center)
                            .padding(24.0)
                            .child(quiet(c, move || label(|l| l.empty.clone())))
                            .child(show(
                                move || data.with(|p| p.on_add_files.is_some()),
                                move || {
                                    let pn = props_now.clone();
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .child(glyph(Icon::Upload, 14.0))
                                        .child(text_bound(move || label(|l| l.add_files.clone())))
                                        .into_div()
                                        .named("ingestion-pipeline-add")
                                        .on_click(move |_| {
                                            if let Some(f) = pn().on_add_files {
                                                let _called = f.call(());
                                            }
                                        })
                                },
                            ))
                    },
                ))
                .child(body.role(Role::List).aria_label("Files"))
        })
        .into_element()
    }
}

/// One file: glyph, name toggle, size, actions and status, then its track and stage line, then its details.
fn file_row(
    c: ChatcnHandle,
    data: Computed<IngestionPipelineProps>,
    file: impl Fn() -> IngestionFile + Copy + 'static,
    open: Signal<HashSet<String>>,
    asked: Signal<HashMap<(String, Act), IngestionStatus>>,
    report: Rc<dyn Fn(Act, String, IngestionStatus)>,
) -> gui::Div {
    let status = move || file().status;
    let is_open = move || open.with(|o| o.contains(&file().id));
    let toggle = move || {
        let id = gui::untrack(file).id;
        open.update(|o| {
            if !o.remove(&id) {
                o.insert(id);
            }
        });
    };
    let action = move |act: Act,
                       glyph_of: Icon,
                       word: &'static str,
                       when: fn(IngestionStatus) -> bool,
                       has: fn(&IngestionPipelineProps) -> bool| {
        let report = report.clone();
        show(
            move || when(status()) && data.with(has),
            move || {
                let report = report.clone();
                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                    .child(glyph(glyph_of, 14.0))
                    .into_div()
                    .named(match act {
                        Act::Retry => "ingestion-pipeline-retry",
                        Act::Cancel => "ingestion-pipeline-cancel",
                        Act::Remove => "ingestion-pipeline-remove",
                    })
                    .hit_slop(6.0)
                    .aria_label(move || Some(format!("{word} {}", file().name)))
                    .unavailable(move || {
                        let f = file();
                        asked.with(|a| a.get(&(f.id.clone(), act)) == Some(&f.status))
                    })
                    .on_click(move |_| {
                        let f = gui::untrack(file);
                        report(act, f.id, f.status);
                    })
            },
        )
    };
    let track = row(4.0)
        .named("ingestion-pipeline-track")
        .role(Role::Image)
        .aria_label(move || {
            let f = file();
            let s = f.stage.unwrap_or_default();
            Some(format!(
                "Stage {} of 5, {}, {}%",
                s.at().saturating_add(1),
                s.label(),
                super::ingest_parts::whole(f64::from(f.share_of(s)) * 100.0)
            ))
        })
        .width(78.0)
        .flex_shrink(0.0)
        .children(IngestionStage::ALL.into_iter().map(move |stage| {
            div()
                .height(4.0)
                .flex_grow(1.0)
                .radius(999.0)
                .overflow(Overflow::Hidden)
                .background(move || c.get().fill)
                .child(
                    div()
                        .width(pct(100.0))
                        .height(pct(100.0))
                        .background(move || {
                            let f = file();
                            let here = f.stage == Some(stage);
                            match f.status {
                                IngestionStatus::Failed if here => c.get().status.red.fg,
                                IngestionStatus::Waiting if here => c.get().status.amber.fg,
                                _ => c.get().fg,
                            }
                        })
                        .translate_x(move || {
                            let f = file();
                            let share = if f.status == IngestionStatus::Failed && f.stage == Some(stage) {
                                1.0
                            } else {
                                f.share_of(stage)
                            };
                            Calc::fraction(share - 1.0)
                        }),
                )
        }));
    col(0.0)
        .named("ingestion-pipeline-file")
        .role(Role::ListItem)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .padding_x(14.0)
        .padding_y(10.0)
        .child(
            row(10.0)
                .align_items(Align::Start)
                .child(
                    div()
                        .padding_top(1.0)
                        .text_color(move || c.get().fg_muted)
                        .child(glyph(Icon::FileText, 15.0)),
                )
                .child(
                    col(4.0)
                        .flex_grow(1.0)
                        .child(
                            row(4.0)
                                .named("ingestion-pipeline-name")
                                .role(Role::Button)
                                .focusable()
                                .cursor(Cursor::Pointer)
                                .aria_expanded(move || Some(is_open()))
                                .aria_label(move || {
                                    Some(format!("{}, {}", file().name, data.with(|p| p.labels.details.clone())))
                                })
                                .on_click(move |_| toggle())
                                .on_key_down(move |e| match e.key {
                                    Key::Named(NamedKey::Enter | NamedKey::Space) => {
                                        toggle();
                                        true
                                    }
                                    _ => false,
                                })
                                .child(text_bound(move || file().name).font_weight(500).truncate(true))
                                .child(
                                    div()
                                        .text_color(move || c.get().fg_muted)
                                        .child(gui::component::dynamic_view(is_open, |o: &bool| {
                                            glyph(if *o { Icon::ChevronUp } else { Icon::ChevronDown }, 13.0)
                                        })),
                                ),
                        )
                        .child(
                            row(8.0)
                                .align_items(Align::Start)
                                .child(div().padding_top(5.0).child(track))
                                .child(
                                    row(0.0)
                                        .flex_wrap(true)
                                        .text_size(12.0)
                                        .child(show(
                                            move || status() == IngestionStatus::Failed,
                                            move || {
                                                text_bound(move || {
                                                    format!("{} failed. ", file().stage.unwrap_or_default().label())
                                                })
                                                .font_weight(600)
                                                .text_color(move || c.get().status.red.fg)
                                            },
                                        ))
                                        .child(
                                            text_bound(move || file().line())
                                                .named("ingestion-pipeline-line")
                                                .text_color(move || match status() {
                                                    IngestionStatus::Failed => c.get().status.red.fg,
                                                    IngestionStatus::Waiting => c.get().status.amber.fg,
                                                    _ => c.get().fg_muted,
                                                }),
                                        ),
                                ),
                        ),
                )
                .child(
                    quiet(c, move || format_bytes(file().size))
                        .flex_shrink(0.0)
                        .width(64.0)
                        .text_align(TextAlign::Right),
                )
                .child(
                    row(2.0)
                        .flex_shrink(0.0)
                        .child(action(
                            Act::Retry,
                            Icon::RotateCcw,
                            "Retry",
                            |s| matches!(s, IngestionStatus::Failed | IngestionStatus::Canceled),
                            |p| p.on_retry.is_some(),
                        ))
                        .child(action(Act::Cancel, Icon::X, "Cancel", IngestionStatus::pending, |p| {
                            p.on_cancel.is_some()
                        }))
                        .child(action(
                            Act::Remove,
                            Icon::Trash2,
                            "Remove",
                            |s| !s.pending(),
                            |p| p.on_remove.is_some(),
                        ))
                        .child(
                            div()
                                .size(24.0)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center)
                                .child(gui::component::dynamic_view(
                                    move || status().look(),
                                    move |look: &Option<(Icon, Tone)>| {
                                        let look = *look;
                                        div()
                                            .named("ingestion-pipeline-status")
                                            .text_color(move || {
                                                look.map_or(c.get().fg_muted, |l| tone_color(&c.get(), l.1))
                                            })
                                            .children(look.map(|l| {
                                                let g = glyph(l.0, 15.0);
                                                if crate::motion::reduced() {
                                                    g
                                                } else {
                                                    g.animation(crate::motion::fade_in(crate::motion::FAST))
                                                }
                                            }))
                                    },
                                )),
                        ),
                ),
        )
        .child(show(is_open, move || {
            col(4.0)
                .named("ingestion-pipeline-details")
                .padding_left(25.0)
                .padding_top(8.0)
                .children(IngestionStage::ALL.into_iter().map(move |stage| {
                    row(12.0)
                        .text_size(12.0)
                        .child(text(stage.label()).width(60.0).text_color(move || c.get().fg_muted))
                        .child(
                            text_bound(move || {
                                let f = file();
                                let out = match stage {
                                    IngestionStage::Upload => f.past(stage).then(|| format_bytes(f.size)),
                                    IngestionStage::Parse => f.pages.map(|n| format!("{} pages", count(n))),
                                    IngestionStage::Chunk => f.chunks.map(|n| format!("{} chunks", count(n))),
                                    IngestionStage::Embed => f.embedded.map(|n| format!("{} vectors", count(n))),
                                    IngestionStage::Index => f.indexed.map(|n| format!("{} vectors", count(n))),
                                };
                                let took = f.durations.iter().find(|(s, _)| *s == stage).map(|(_, d)| {
                                    crate::code::format_ms(u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
                                });
                                match (out, took) {
                                    (Some(o), Some(t)) => format!("{o} · {t}"),
                                    (Some(o), None) => o,
                                    (None, Some(t)) => t,
                                    (None, None) => "–".into(),
                                }
                            })
                            .tabular_nums(true),
                        )
                }))
        }))
}
