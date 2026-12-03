//! Upload queue: several uploads at once. A header with the batch's words (Uploading 3 of 6 files), its bytes and
//! time left, Cancel all and a total bar; then a row per file with its glyph, its name cut in the middle, its size
//! and a second line by state: a bar with speed and time left while uploading, Queued, the processing work (only
//! the first processing row shimmers), Uploaded, the failure in red words, Canceled. Cancel, Retry and Remove are
//! named with the file.
//!
//! The transfers are the caller's: it passes one [`UploadQueueFile`] per file, with its status and progress. The
//! rate is the file's `bytes_per_second` when given, else measured from progress; either way it is smoothed and
//! shown at most once a second, and time left rounds more coarsely as it grows.
//!
//! When every file is done the queue holds the finished list for `collapse_delay` (800 ms), then folds into
//! attachment chips with a list button that reopens the details (`expanded`, controlled or not). A polite live
//! region says a failure with the file's name and the end of the batch, never the progress.

use std::rc::Rc;
use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Calc, Callback, Computed, Div, Element, Icon, Live, Model, Role, Signal, ValueRange, div, icon, text,
    text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use super::attachment::{AttachmentProps, AttachmentVariant, attachment, attachment_list};
use super::files::{ComposerFile, file_icon};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where one upload is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum UploadStatus {
    /// Waiting its turn.
    #[default]
    Queued,
    /// Sending, with progress.
    Uploading,
    /// Sent and being read (`processing_label`).
    Processing,
    /// Ready.
    Done,
    /// Stopped by an error; the error says how to fix it.
    Failed,
    /// Stopped by the user.
    Canceled,
}

impl UploadStatus {
    /// Still to send: Cancel applies.
    #[must_use]
    pub const fn is_pending(self) -> bool {
        matches!(self, Self::Queued | Self::Uploading)
    }

    /// Nothing more will happen without the user.
    #[must_use]
    pub const fn is_settled(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Canceled)
    }
}

/// One file in the queue.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct UploadQueueFile {
    /// Its id, stable for its life in the queue.
    pub id: String,
    /// The file: name, type, size and preview.
    pub file: ComposerFile,
    /// Where it is.
    pub status: UploadStatus,
    /// 0 to 1 while uploading.
    pub progress: f32,
    /// The rate, when the uploader knows it; else it is measured from progress.
    pub bytes_per_second: Option<u64>,
    /// How to fix a failure.
    pub error: Option<String>,
    /// The processing work (`Extracting text`).
    pub processing_label: Option<String>,
}

// Progress compares by its bits, which is an equivalence (a NaN equals itself), so a row's value can be told apart.
impl PartialEq for UploadQueueFile {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.file == other.file
            && self.status == other.status
            && self.progress.to_bits() == other.progress.to_bits()
            && self.bytes_per_second == other.bytes_per_second
            && self.error == other.error
            && self.processing_label == other.processing_label
    }
}

impl Eq for UploadQueueFile {}

impl UploadQueueFile {
    /// `file`, queued, as `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, file: ComposerFile) -> Self {
        Self {
            id: id.into(),
            file,
            status: UploadStatus::Queued,
            progress: 0.0,
            bytes_per_second: None,
            error: None,
            processing_label: None,
        }
    }

    setters!(
        status: UploadStatus,
        progress: f32,
        bytes_per_second: Option<u64>,
        error: Option<String>,
        processing_label: Option<String>,
    );

    /// The bytes sent so far.
    #[must_use]
    pub fn sent(&self) -> u64 {
        match self.status {
            UploadStatus::Processing | UploadStatus::Done => self.file.size,
            UploadStatus::Uploading => whole(float(self.file.size) * f64::from(self.progress.clamp(0.0, 1.0))),
            UploadStatus::Queued | UploadStatus::Failed | UploadStatus::Canceled => 0,
        }
    }
}

/// The surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum UploadQueueVariant {
    /// A card of its own.
    #[default]
    Card,
    /// On a surface the caller already has (inside a composer).
    Plain,
}

/// What the queue shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct UploadQueueProps {
    /// One entry per file, in display order; empty shows nothing. A value or a closure.
    pub files: Value<Vec<UploadQueueFile>>,
    /// Replaces the header's words; a value or a closure.
    pub title: Value<Option<String>>,
    /// Fold into attachment chips when every file is done.
    pub collapse_when_done: bool,
    /// How long the finished list stays before it folds.
    pub collapse_delay: Duration,
    /// The list's height before it scrolls.
    pub max_height: f32,
    /// Card or plain.
    pub variant: UploadQueueVariant,
    /// Cancel on queued and uploading files; hears the id.
    pub on_cancel: Option<Callback<String>>,
    /// Cancel all in the header while anything is queued or uploading.
    pub on_cancel_all: Option<Callback<()>>,
    /// Retry on failed and canceled files; hears the id.
    pub on_retry: Option<Callback<String>>,
    /// Remove on settled files and on the chips; hears the id.
    pub on_remove: Option<Callback<String>>,
}

impl Default for UploadQueueProps {
    fn default() -> Self {
        Self {
            files: Value::Fixed(Vec::new()),
            title: Value::Fixed(None),
            collapse_when_done: true,
            collapse_delay: Duration::from_millis(800),
            max_height: 320.0,
            variant: UploadQueueVariant::Card,
            on_cancel: None,
            on_cancel_all: None,
            on_retry: None,
            on_remove: None,
        }
    }
}

impl UploadQueueProps {
    setters!(collapse_when_done: bool, collapse_delay: Duration, max_height: f32, variant: UploadQueueVariant);

    /// Set [`files`](Self::files): a value or a closure.
    #[must_use]
    pub fn files<M>(mut self, files: impl IntoValue<Vec<UploadQueueFile>, M>) -> Self {
        self.files = files.into_value();
        self
    }

    /// Set [`title`](Self::title): a value or a closure.
    #[must_use]
    pub fn title<M>(mut self, title: impl IntoValue<Option<String>, M>) -> Self {
        self.title = title.into_value();
        self
    }

    /// Set [`on_cancel`](Self::on_cancel).
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_cancel = Some(Callback::new(f));
        self
    }

    /// Set [`on_cancel_all`](Self::on_cancel_all).
    #[must_use]
    pub fn on_cancel_all(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel_all = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(f));
        self
    }

    /// Set [`on_remove`](Self::on_remove).
    #[must_use]
    pub fn on_remove(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_remove = Some(Callback::new(f));
        self
    }
}

/// A queue being built: whether its details are open is the caller's (`expanded`) or its own.
#[must_use]
pub struct UploadQueue {
    props: UploadQueueProps,
    expanded: Bind<bool>,
}

/// An upload queue.
pub fn upload_queue(props: UploadQueueProps) -> UploadQueue {
    UploadQueue {
        props,
        expanded: Bind::default_value(true),
    }
}

impl UploadQueue {
    /// The details open (or folded into chips) is the caller's, both ways.
    pub fn expanded(mut self, expanded: impl Into<Model<bool>>) -> Self {
        self.expanded = self.expanded.with_model(expanded);
        self
    }

    /// The details start open (or folded), kept by the queue.
    pub fn default_expanded(mut self, expanded: bool) -> Self {
        self.expanded = self.expanded.with_default(expanded);
        self
    }

    /// Hears every change of the details' state.
    pub fn on_expanded_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.expanded = self.expanded.on_change(f);
        self
    }
}

#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "byte counts shown to one decimal"
)]
fn float(n: u64) -> f64 {
    n as f64
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::as_conversions,
    reason = "a non-negative byte count or second, rounded"
)]
fn whole(x: f64) -> u64 {
    if x.is_finite() { x.max(0.0).round() as u64 } else { 0 }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::as_conversions,
    reason = "a fraction for a bar"
)]
fn narrow(x: f64) -> f32 {
    x as f32
}

/// `sent` of `total` in the total's unit: `29.9 of 48.2 MB`.
#[must_use]
pub fn format_bytes_of(sent: u64, total: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut unit = 0_usize;
    let mut scale = 1.0_f64;
    while float(total) >= scale * 1024.0 && unit < UNITS.len().saturating_sub(1) {
        scale *= 1024.0;
        unit = unit.saturating_add(1);
    }
    let name = UNITS.get(unit).copied().unwrap_or("B");
    if unit == 0 {
        return format!("{sent} of {total}\u{a0}{name}");
    }
    format!("{:.1} of {:.1}\u{a0}{name}", float(sent) / scale, float(total) / scale)
}

/// A rate: `3.4 MB/s`.
#[must_use]
pub fn format_speed(bytes_per_second: f64) -> String {
    format!("{}/s", crate::content::format_size(whole(bytes_per_second)))
}

/// Time left, coarser as it grows: to the second under 10 s, to 5 s under a minute, in minutes under an hour, then
/// in hours.
#[must_use]
pub fn format_time_left(seconds: f64) -> String {
    let s = whole(seconds.ceil());
    if s < 10 {
        format!("{}\u{a0}s left", s.max(1))
    } else if s < 60 {
        format!("{}\u{a0}s left", s.div_ceil(5).saturating_mul(5).min(55))
    } else if s < 3600 {
        format!("{}\u{a0}min left", s.div_ceil(60))
    } else {
        format!("{}\u{a0}h left", s.div_ceil(3600))
    }
}

/// A file's measured rate: the last sample, the smoothed rate, and what is shown (changed at most once a second).
#[derive(Clone, Debug, PartialEq)]
struct Meter {
    id: String,
    bytes: f64,
    at: Duration,
    rate: f64,
    shown: f64,
    shown_at: Option<Duration>,
}

/// The meters after `files` arrive at `now`: uploading files only, smoothed (a third of each new sample).
fn sample(old: &[Meter], files: &[UploadQueueFile], now: Duration) -> Vec<Meter> {
    files
        .iter()
        .filter(|f| f.status == UploadStatus::Uploading)
        .map(|f| {
            let bytes = float(f.file.size) * f64::from(f.progress.clamp(0.0, 1.0));
            let prev = old.iter().find(|m| m.id == f.id);
            let fresh = f.bytes_per_second.map(float).or_else(|| {
                prev.and_then(|p| {
                    let dt = now.saturating_sub(p.at).as_secs_f64();
                    (dt > 0.0 && bytes >= p.bytes).then(|| (bytes - p.bytes) / dt)
                })
            });
            let rate = match (prev.map(|p| p.rate).filter(|r| *r > 0.0), fresh) {
                (Some(r), Some(x)) => r.mul_add(2.0 / 3.0, x / 3.0),
                (Some(r), None) => r,
                (None, Some(x)) => x,
                (None, None) => 0.0,
            };
            let due = prev
                .and_then(|p| p.shown_at)
                .is_none_or(|t| now.saturating_sub(t) >= Duration::from_secs(1));
            let (shown, shown_at) = if due && rate > 0.0 {
                (rate, Some(now))
            } else {
                (prev.map_or(0.0, |p| p.shown), prev.and_then(|p| p.shown_at))
            };
            Meter {
                id: f.id.clone(),
                bytes: if fresh.is_some() || prev.is_none() {
                    bytes
                } else {
                    prev.map_or(bytes, |p| p.bytes)
                },
                at: if fresh.is_some() || prev.is_none() {
                    now
                } else {
                    prev.map_or(now, |p| p.at)
                },
                rate,
                shown,
                shown_at,
            }
        })
        .collect()
}

/// The batch in numbers.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Totals {
    files: usize,
    started: usize,
    failed: usize,
    done: usize,
    pending: bool,
    processing: bool,
    sent: u64,
    total: u64,
}

fn totals(files: &[UploadQueueFile]) -> Totals {
    let mut t = Totals::default();
    for f in files.iter().filter(|f| f.status != UploadStatus::Canceled) {
        t.files = t.files.saturating_add(1);
        t.total = t.total.saturating_add(f.file.size);
        t.sent = t.sent.saturating_add(f.sent());
        match f.status {
            UploadStatus::Uploading | UploadStatus::Processing | UploadStatus::Done => {
                t.started = t.started.saturating_add(1);
            }
            UploadStatus::Failed => t.failed = t.failed.saturating_add(1),
            UploadStatus::Queued | UploadStatus::Canceled => {}
        }
        t.pending |= f.status.is_pending();
        t.processing |= f.status == UploadStatus::Processing;
        if f.status == UploadStatus::Done {
            t.done = t.done.saturating_add(1);
        }
    }
    t
}

/// `n file` or `n files`.
fn files_word(n: usize) -> String {
    if n == 1 {
        "1 file".to_owned()
    } else {
        format!("{n} files")
    }
}

/// The header's words.
fn headline(t: Totals) -> String {
    if t.pending || t.processing {
        format!("Uploading {} of {}", t.started.min(t.files), files_word(t.files))
    } else if t.failed == 1 {
        "Upload failed".to_owned()
    } else if t.failed > 1 {
        format!("{} uploads failed", t.failed)
    } else {
        format!("Uploaded {}", files_word(t.done))
    }
}

/// The header's glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Working,
    Failed,
    Done,
}

/// A row's state glyph, at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    None,
    Working,
    Done,
    Failed,
}

/// What the queue's parts share.
#[derive(Clone)]
struct Queue {
    c: ChatcnHandle,
    props: Rc<UploadQueueProps>,
    meters: Signal<Vec<Meter>>,
    /// Ids present at the first render: they never rise in.
    first: Rc<Vec<String>>,
}

impl Queue {
    fn files(&self) -> Vec<UploadQueueFile> {
        crate::read(&self.props.files)
    }

    fn shown_rate(&self, id: &str) -> Option<f64> {
        self.meters
            .with(|m| m.iter().find(|x| x.id == id).map(|x| x.shown))
            .filter(|r| *r > 0.0)
    }

    fn call(&self, f: impl Fn(&UploadQueueProps) -> Option<&Callback<String>>, id: String) {
        if let Some(f) = f(&self.props) {
            let _ = f.call(id);
        }
    }
}

impl IntoElement for UploadQueue {
    fn into_element(self) -> Element {
        let Self { props, expanded } = self;
        once::component(move || {
            let c = use_chatcn();
            let props = Rc::new(props.clone());
            let files_v = props.files.clone();
            let first_list = gui::untrack(|| crate::read(&files_v));
            let meters = Signal::new(sample(&[], &first_list, clock::current_time()));
            let q = Queue {
                c,
                props: props.clone(),
                meters,
                first: Rc::new(first_list.iter().map(|f| f.id.clone()).collect()),
            };
            let source = props.files.clone();
            let _meter = gui::watch(
                move || crate::read(&source),
                move |list, _| {
                    let now = clock::current_time();
                    let next = meters.with_untracked(|m| sample(m, list, now));
                    meters.set(next);
                },
            );
            let expanded = once::use_model(expanded);
            // Every file done: hold the list for the delay, then fold; anything not done opens it again.
            let all_done = {
                let files = props.files.clone();
                move || crate::read(&files).iter().all(|f| f.status == UploadStatus::Done)
            };
            let has_files = {
                let files = props.files.clone();
                move || crate::read(&files).iter().any(|_| true)
            };
            let fold = Signal::new(None::<TimerId>);
            let (collapse, delay) = (props.collapse_when_done, props.collapse_delay);
            let on_done = move |done: bool| {
                if let Some(t) = fold.get_untracked() {
                    clock::cancel(t);
                    fold.set(None);
                }
                if done && collapse {
                    fold.set(Some(clock::after(delay, move || {
                        fold.set(None);
                        expanded.set(false);
                    })));
                } else if !done && expanded.get_untracked() == Some(false) {
                    expanded.set(true);
                }
            };
            let finished = {
                let (all_done, has_files) = (all_done, has_files.clone());
                move || has_files() && all_done()
            };
            let _fold = gui::watch(finished.clone(), move |done, _| on_done(*done));
            if gui::untrack(&finished) && collapse && expanded.get_untracked() != Some(false) {
                on_done(true);
            }
            // The live region: a failure by name, and the end of the batch.
            let said = Signal::new(String::new());
            let heard = props.files.clone();
            let _say = gui::watch(
                move || crate::read(&heard),
                move |now, before| {
                    let newly_failed: Vec<&UploadQueueFile> = now
                        .iter()
                        .filter(|f| f.status == UploadStatus::Failed)
                        .filter(|f| !before.iter().any(|b| b.id == f.id && b.status == UploadStatus::Failed))
                        .collect();
                    let was_busy = before.iter().any(|f| !f.status.is_settled());
                    let is_busy = now.iter().any(|f| !f.status.is_settled());
                    let mut words: Vec<String> = newly_failed
                        .iter()
                        .map(|f| match &f.error {
                            Some(e) => format!("{} failed. {e}", f.file.name),
                            None => format!("{} failed.", f.file.name),
                        })
                        .collect();
                    if was_busy && !is_busy && !now.is_empty() {
                        words.push(headline(totals(now)));
                    }
                    if !words.is_empty() {
                        said.set(words.join(" "));
                    }
                },
            );
            let folded = move || expanded.get() == Some(false);
            let details_q = q.clone();
            let chips_q = q;
            div()
                .named("upload-queue-root")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .min_width(0.0)
                .child(
                    div()
                        .named("upload-queue-said")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || Some(said.get()))
                        .position(Position::Absolute)
                        .size(0.0),
                )
                .child(show(has_files, move || {
                    let (details_q, chips_q) = (details_q.clone(), chips_q.clone());
                    show(folded, move || chips(chips_q.clone(), expanded)).or_else(move || details(details_q.clone()))
                }))
        })
        .into_element()
    }
}

/// The details: header, total bar and the list.
fn details(q: Queue) -> Div {
    let c = q.c;
    let card = q.props.variant == UploadQueueVariant::Card;
    let list_q = q.clone();
    let max_h = q.props.max_height;
    let files_src = q.props.files.clone();
    div()
        .named("upload-queue")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .min_width(0.0)
        .text_size(14.0)
        .text_color(move || c.get().fg)
        .overflow(Overflow::Hidden)
        .when(card, |d| {
            d.radius(move || c.get().radius.lg)
                .background(move || c.get().card)
                .border(1.0)
                .border_color(move || c.get().border)
                .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Sm))
        })
        .child(header(q.clone()))
        .child(show(
            {
                let f = q.props.files.clone();
                move || {
                    let t = totals(&crate::read(&f));
                    t.pending
                }
            },
            move || total_bar(q.clone()),
        ))
        .child(
            div()
                .named("upload-queue-list")
                .role(Role::List)
                .aria_label("Uploads".to_owned())
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .max_height(max_h)
                .overflow_y(Overflow::Scroll)
                .padding_bottom(6.0)
                .child(each(
                    move || crate::read(&files_src),
                    |f: &UploadQueueFile| f.id.clone(),
                    move |row| {
                        let q = list_q.clone();
                        let id = row.key();
                        let rises = !q.first.contains(&id);
                        let rq = q.clone();
                        let file = Rc::new(move || row.item());
                        // Only the first processing row shimmers.
                        let first_q = q.clone();
                        let fid = id.clone();
                        let first_processing = Rc::new(move || {
                            first_q
                                .files()
                                .iter()
                                .find(|f| f.status == UploadStatus::Processing)
                                .is_some_and(|f| f.id == fid)
                        });
                        let rate_id = id;
                        let rate = Rc::new(move || rq.shown_rate(&rate_id));
                        item(&q, file, rate, first_processing).when(rises, |d| d.animation(motion::enter(motion::FAST)))
                    },
                )),
        )
}

/// The header: glyph, words, bytes and time left, Cancel all.
fn header(q: Queue) -> Div {
    let c = q.c;
    let files = q.props.files.clone();
    let t = Computed::new(move || totals(&crate::read(&files)));
    let title = q.props.title.clone();
    let meters = q.meters;
    let left = move || {
        let t = t.get();
        let rate: f64 = meters.with(|m| m.iter().map(|x| x.shown).sum());
        let words = format_bytes_of(t.sent, t.total);
        if t.pending && rate > 0.0 {
            format!(
                "{words} \u{b7} {}",
                format_time_left(float(t.total.saturating_sub(t.sent)) / rate)
            )
        } else {
            words
        }
    };
    let mark = move || {
        let t = t.get();
        if t.pending || t.processing {
            Mark::Working
        } else if t.failed > 0 {
            Mark::Failed
        } else {
            Mark::Done
        }
    };
    let cancel_all = q.props.on_cancel_all.clone();
    div()
        .named("upload-queue-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .min_height(40.0)
        .padding_left(14.0)
        .padding_right(8.0)
        .padding_y(6.0)
        .child(dynamic_view(mark, move |m| {
            let glyph = match m {
                Mark::Working => shadcn::spinner().size(16.0).into_element(),
                Mark::Failed => icon(Icon::CircleAlert).into_element(),
                Mark::Done => icon(Icon::CircleCheck).into_element(),
            };
            let m = *m;
            div()
                .named("upload-queue-mark")
                .size(16.0)
                .flex_shrink(0.0)
                .icon_size(16.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .text_color(move || {
                    let s = c.get().status;
                    match m {
                        Mark::Working => s.blue.fg,
                        Mark::Failed => s.red.fg,
                        Mark::Done => s.green.fg,
                    }
                })
                .animation(motion::swap_in(0.8))
                .child(glyph)
        }))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Baseline)
                .gap(10.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || crate::read(&title).unwrap_or_else(|| headline(t.get())))
                        .named("upload-queue-title")
                        .role(Role::Heading)
                        .aria_level(3_usize)
                        .font_weight(500)
                        .tabular_nums(true)
                        .nowrap(true)
                        .truncate(true)
                        .flex_grow(1.0)
                        .min_width(0.0),
                )
                .child(
                    text_bound(left)
                        .named("upload-queue-bytes")
                        .text_size(12.0)
                        .tabular_nums(true)
                        .nowrap(true)
                        .flex_shrink(0.0)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .when_some(cancel_all, |d, f| {
            d.child(show(
                move || t.get().pending,
                move || {
                    let f = f.clone();
                    button(ButtonVariant::Ghost, ButtonSize::Xs)
                        .named("upload-queue-cancel-all")
                        .aria_label("Cancel all".to_owned())
                        .child("Cancel all")
                        .on_click(move |_| {
                            let _ = f.call(());
                        })
                },
            ))
        })
}

/// The total bar while anything is to send.
fn total_bar(q: Queue) -> Div {
    let files = q.props.files.clone();
    let meters = q.meters;
    let t = Computed::new(move || totals(&crate::read(&files)));
    let left = move || {
        let t = t.get();
        let rate: f64 = meters.with(|m| m.iter().map(|x| x.shown).sum());
        (rate > 0.0).then(|| format_time_left(float(t.total.saturating_sub(t.sent)) / rate))
    };
    let fraction = move || {
        let t = t.get();
        if t.total == 0 {
            0.0
        } else {
            narrow(float(t.sent) / float(t.total))
        }
    };
    div().padding_x(14.0).padding_bottom(6.0).child(bar(
        q.c,
        "upload-queue-total",
        "Total upload progress".to_owned(),
        fraction,
        left,
    ))
}

/// A progress bar: a track and a fill that moves by a transform (200 ms, linear), never by width.
fn bar(
    c: ChatcnHandle,
    name: &'static str,
    label: String,
    fraction: impl Fn() -> f32 + Clone + 'static,
    left: impl Fn() -> Option<String> + 'static,
) -> Div {
    let f2 = fraction.clone();
    div()
        .named(name)
        .role(Role::ProgressIndicator)
        .aria_label(label)
        .aria_value_range(move || {
            let v = (fraction().clamp(0.0, 1.0) * 100.0).round();
            let words = match left() {
                Some(l) => format!("{v}%, {l}"),
                None => format!("{v}%"),
            };
            ValueRange::default()
                .min(0.0)
                .max(100.0)
                .now(Some(f64::from(v)))
                .text(Some(words))
        })
        .height(4.0)
        .min_width(32.0)
        .flex_grow(1.0)
        .radius(2.0)
        .overflow(Overflow::Hidden)
        .background(move || c.get().fill_active)
        .child({
            let fill = div()
                .named("upload-queue-fill")
                .width(pct(100.0))
                .height(4.0)
                .radius(2.0)
                .background(move || c.get().accent)
                .translate_x(move || Calc::fraction(f2().clamp(0.0, 1.0) - 1.0));
            if motion::reduced() {
                fill
            } else {
                fill.transition(Properties::TRANSFORM)
                    .duration_ms(200.0)
                    .ease(Easing::Linear)
            }
        })
}

/// A square ghost button at a row's end, named with the file.
fn row_button(
    c: ChatcnHandle,
    name: &'static str,
    label: impl Fn() -> String + 'static,
    glyph: Icon,
    on_press: impl Fn() + 'static,
) -> Div {
    let i = Interaction::new();
    let b = div()
        .named(name)
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(move || Some(label()))
        .size(28.0)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.sm)
        .icon_size(14.0)
        .cursor(Cursor::Pointer)
        .hit_slop(8.0)
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_subtle })
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .on_click(move |_| on_press())
        .child(icon(glyph));
    motion::pressable(b, i, motion::PRESS_SCALE)
}

type Read<T> = Rc<dyn Fn() -> T>;

/// One row.
fn item(q: &Queue, file: Read<UploadQueueFile>, rate: Read<Option<f64>>, first_processing: Read<bool>) -> Div {
    let c = q.c;
    let f = file.clone();
    let status = Computed::new(move || f().status);
    let f = file.clone();
    let name = Computed::new(move || f().file.name);
    // Read through the row: new file data under the same id updates the glyph in place.
    let f = file.clone();
    let glyph = Computed::new(move || {
        let now = f();
        file_icon(&now.file.name, &now.file.media_type)
    });
    let id = gui::untrack(|| file().id);
    let fsize = file.clone();
    let size_words = move || {
        let f = fsize();
        if f.status == UploadStatus::Uploading {
            format_bytes_of(f.sent(), f.file.size)
        } else {
            crate::content::format_size(f.file.size)
        }
    };
    // Actions by state: Cancel while pending, Retry when failed or canceled, Remove once settled.
    let actions = {
        let q = q.clone();
        dynamic_view(
            move || {
                let s = status.get();
                (
                    s.is_pending(),
                    matches!(s, UploadStatus::Failed | UploadStatus::Canceled),
                    s.is_settled(),
                )
            },
            move |&(cancel, retry, remove)| {
                let mut row = div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::End)
                    .gap(2.0)
                    .min_width(58.0);
                if retry && q.props.on_retry.is_some() {
                    let (q, id) = (q.clone(), id.clone());
                    row = row.child(row_button(
                        c,
                        "upload-queue-retry",
                        move || format!("Retry {}", name.get()),
                        Icon::RotateCcw,
                        move || q.call(|p| p.on_retry.as_ref(), id.clone()),
                    ));
                }
                if cancel && q.props.on_cancel.is_some() {
                    let (q, id) = (q.clone(), id.clone());
                    row = row.child(row_button(
                        c,
                        "upload-queue-cancel",
                        move || format!("Cancel {}", name.get()),
                        Icon::X,
                        move || q.call(|p| p.on_cancel.as_ref(), id.clone()),
                    ));
                }
                if remove && q.props.on_remove.is_some() {
                    let (q, id) = (q.clone(), id.clone());
                    row = row.child(row_button(
                        c,
                        "upload-queue-remove",
                        move || format!("Remove {}", name.get()),
                        Icon::X,
                        move || q.call(|p| p.on_remove.as_ref(), id.clone()),
                    ));
                }
                row
            },
        )
    };
    let state = move || match status.get() {
        UploadStatus::Processing => State::Working,
        UploadStatus::Done => State::Done,
        UploadStatus::Failed => State::Failed,
        UploadStatus::Queued | UploadStatus::Uploading | UploadStatus::Canceled => State::None,
    };
    let mark = dynamic_view(state, move |s| {
        let s = *s;
        let el = div()
            .named("upload-queue-state")
            .size(28.0)
            .flex_shrink(0.0)
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .icon_size(16.0)
            .text_color(move || {
                let t = c.get().status;
                match s {
                    State::Working | State::None => t.blue.fg,
                    State::Done => t.green.fg,
                    State::Failed => t.red.fg,
                }
            });
        match s {
            State::None => el,
            State::Working => el.animation(motion::swap_in(0.8)).child(shadcn::spinner().size(16.0)),
            State::Done => el.animation(motion::swap_in(0.8)).child(icon(Icon::CircleCheck)),
            State::Failed => el.animation(motion::swap_in(0.8)).child(icon(Icon::CircleAlert)),
        }
    });
    let second = second_line(c, file.clone(), status, rate, first_processing);
    let canceled = move || status.get() == UploadStatus::Canceled;
    let full = name;
    div()
        .named("upload-queue-item")
        .role(Role::ListItem)
        .aria_invalid(move || status.get() == UploadStatus::Failed)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .padding_y(8.0)
        .padding_left(14.0)
        .padding_right(8.0)
        .child(
            div()
                .align_self(Align::Start)
                .padding_top(2.0)
                .size(16.0)
                .flex_shrink(0.0)
                .icon_size(16.0)
                .text_color(move || {
                    if status.get() == UploadStatus::Queued || canceled() {
                        c.get().fg_subtle
                    } else {
                        c.get().fg_muted
                    }
                })
                .child(dynamic_view(move || glyph.get(), |g: &Icon| icon(*g))),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Baseline)
                        .gap(12.0)
                        .min_width(0.0)
                        .text_size(13.0)
                        .child(
                            text_bound(move || crate::content::truncate_middle(&full.get(), 44))
                                .named("upload-queue-name")
                                .aria_label(move || Some(full.get()))
                                .font_weight(500)
                                .nowrap(true)
                                .truncate(true)
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .text_color(move || if canceled() { c.get().fg_muted } else { c.get().fg }),
                        )
                        .child(
                            text_bound(size_words)
                                .named("upload-queue-size")
                                .text_size(12.0)
                                .tabular_nums(true)
                                .nowrap(true)
                                .flex_shrink(0.0)
                                .text_color(move || c.get().fg_subtle),
                        ),
                )
                .child(second),
        )
        .child(actions)
        .child(mark)
}

/// The second line by state.
fn second_line(
    c: ChatcnHandle,
    file: Read<UploadQueueFile>,
    status: Computed<UploadStatus>,
    rate: Read<Option<f64>>,
    first_processing: Read<bool>,
) -> gui::component::Dynamic {
    dynamic_view(
        move || status.get(),
        move |s| {
            let line = div()
                .named("upload-queue-line")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .min_height(16.0)
                .min_width(0.0)
                .text_size(12.0);
            let words = |w: &'static str| {
                text(w)
                    .nowrap(true)
                    .truncate(true)
                    .text_color(move || c.get().fg_subtle)
            };
            match s {
                UploadStatus::Uploading => {
                    let (f1, f2, f3) = (file.clone(), file.clone(), file.clone());
                    let (r1, r2) = (rate.clone(), rate.clone());
                    let left = move || {
                        let f = f1();
                        r1().map(|r| format_time_left(float(f.file.size.saturating_sub(f.sent())) / r))
                    };
                    let name = gui::untrack(|| f3().file.name);
                    line.child(bar(
                        c,
                        "upload-queue-progress",
                        format!("Uploading {name}"),
                        move || f2().progress,
                        left.clone(),
                    ))
                    .child(
                        text_bound(move || match (r2(), left()) {
                            (Some(r), Some(l)) => format!("{}, {l}", format_speed(r)),
                            _ => "Starting\u{2026}".to_owned(),
                        })
                        .named("upload-queue-rate")
                        .tabular_nums(true)
                        .nowrap(true)
                        .flex_shrink(0.0)
                        .text_color(move || c.get().fg_subtle),
                    )
                }
                UploadStatus::Queued => line.child(words("Queued")),
                UploadStatus::Done => line.child(words("Uploaded")),
                UploadStatus::Canceled => line.child(words("Canceled")),
                UploadStatus::Processing => {
                    let (f1, first) = (file.clone(), first_processing.clone());
                    let label = move || f1().processing_label.unwrap_or_else(|| "Processing".to_owned());
                    let l2 = label.clone();
                    line.child(dynamic_view(
                        move || first(),
                        move |shimmers| {
                            let t = text_bound(l2.clone())
                                .named("upload-queue-processing")
                                .font_weight(500)
                                .nowrap(true)
                                .truncate(true)
                                .text_color(move || c.get().fg_muted);
                            if *shimmers { t.shimmer(motion::shimmer()) } else { t }
                        },
                    ))
                }
                UploadStatus::Failed => {
                    let f1 = file.clone();
                    line.child(
                        text_bound(move || f1().error.unwrap_or_else(|| "Upload failed".to_owned()))
                            .named("upload-queue-error")
                            .text_color(move || c.get().status.red.fg),
                    )
                }
            }
        },
    )
}

/// The folded queue: the attachment chips and the list button that reopens the details.
fn chips(q: Queue, expanded: once::UseModel<bool>) -> Div {
    let c = q.c;
    let files = q.props.files.clone();
    let items = each(move || crate::read(&files), |f: &UploadQueueFile| f.id.clone(), {
        move |row: gui::component::Row<UploadQueueFile, String>| {
            // The chip's name, size and preview are fixed parts: a new file under the same id builds a new chip.
            let q = q.clone();
            dynamic_view(
                move || row.with_item(|f| f.file.clone()),
                move |file: &ComposerFile| {
                    let mut props = AttachmentProps::of(file).variant(AttachmentVariant::Chip);
                    if q.props.on_remove.is_some() {
                        let q = q.clone();
                        props = props.on_remove(move || q.call(|p| p.on_remove.as_ref(), row.key()));
                    }
                    attachment(props)
                },
            )
        }
    });
    div()
        .named("upload-queue-chips")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .min_width(0.0)
        .child(div().flex_grow(1.0).min_width(0.0).child(attachment_list(None, items)))
        .child(row_button(
            c,
            "upload-queue-show",
            || "Show upload details".to_owned(),
            super::glyphs::list(),
            move || expanded.set(true),
        ))
}

/// One row for a layout of the caller's: `file` (a value or a closure) with `props`' handlers; its rate is the
/// file's `bytes_per_second`.
#[must_use]
pub fn upload_queue_item<M>(file: impl IntoValue<UploadQueueFile, M>, props: UploadQueueProps) -> Element {
    let file = file.into_value();
    once::component(move || {
        let c = use_chatcn();
        let q = Queue {
            c,
            props: Rc::new(props.clone()),
            meters: Signal::new(Vec::new()),
            first: Rc::new(Vec::new()),
        };
        let (f1, f2) = (file.clone(), file);
        let read: Read<UploadQueueFile> = Rc::new(move || crate::read(&f1));
        let rate: Read<Option<f64>> = Rc::new(move || crate::read(&f2).bytes_per_second.map(float));
        item(&q, read, rate, Rc::new(|| true))
    })
    .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_left_rounds_more_coarsely_as_it_grows() {
        assert_eq!(format_time_left(3.2), "4\u{a0}s left");
        assert_eq!(format_time_left(23.0), "25\u{a0}s left");
        assert_eq!(format_time_left(130.0), "3\u{a0}min left");
        assert_eq!(format_time_left(4000.0), "2\u{a0}h left");
        assert_eq!(format_bytes_of(31_352_000, 50_541_363), "29.9 of 48.2\u{a0}MB");
    }

    #[test]
    fn a_measured_rate_is_smoothed_and_shown_at_most_once_a_second() {
        let f = |p: f32| {
            vec![
                UploadQueueFile::new("a", ComposerFile::new("a.csv", "text/csv", 1_000_000))
                    .status(UploadStatus::Uploading)
                    .progress(p),
            ]
        };
        let m = sample(&[], &f(0.0), Duration::ZERO);
        let m = sample(&m, &f(0.1), Duration::from_millis(500));
        let first = m.first().map(|m| m.shown).unwrap_or_default();
        assert!((first - 200_000.0).abs() < 1.0, "{first}");
        let m = sample(&m, &f(0.4), Duration::from_millis(1000));
        assert!(
            (m.first().map(|m| m.shown).unwrap_or_default() - first).abs() < 1.0,
            "held under a second"
        );
        let m = sample(&m, &f(0.5), Duration::from_millis(1600));
        let shown = m.first().map(|m| m.shown).unwrap_or_default();
        assert!(shown > first, "smoothed toward the faster samples: {shown}");
    }
}
