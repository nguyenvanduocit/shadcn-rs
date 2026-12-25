//! Datadog RUM events for one telemetry session.
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use gui::observe::{InputKind, InputSeen};
use serde_json::{Map, Value, json};

use crate::encode::{Head, Present};
use crate::random_id;
use crate::wall::{Sample, Wall};

/// Datadog takes only its SDKs' names, and the application is registered as this one.
pub(crate) const SOURCE: &str = "flutter";
const KEEP_EVENTS: usize = 2000;
const KEEP_VISITS: usize = 4096;
const KEEP_COMMITS: usize = 4096;
const KEEP_PRESENTED_INPUTS: usize = 65_536;

pub(crate) fn uuid() -> String {
    let hex = random_id();
    let part = |from: usize, to: usize| hex.get(from..to).unwrap_or_default();
    format!(
        "{}-{}-4{}-a{}-{}",
        part(0, 8),
        part(8, 12),
        part(13, 16),
        part(17, 20),
        part(20, 32)
    )
}

pub(crate) struct Request {
    pub(crate) path: &'static str,
    pub(crate) content_type: &'static str,
    pub(crate) encoding: Option<&'static str>,
    pub(crate) body: Vec<u8>,
}

struct View {
    page: u16,
    id: String,
    name: String,
    started_ns: u64,
    /// The visit's date, fixed when it began: every snapshot repeats it (D2), whatever anchors come later.
    started_date: u64,
    ended_ns: Option<u64>,
    version: u64,
    actions: u64,
    errors: u64,
    long_tasks: u64,
}

/// The events waiting to be spooled, serialised ([`Rum::take_lines`]).
#[derive(Default)]
pub(crate) struct Lines {
    /// Each view snapshot: its view and its line.
    snapshots: Vec<(String, String)>,
    /// Where each view's first snapshot is in `snapshots`.
    first: BTreeMap<String, usize>,
    /// Each other event: its view, whether it is an action, and its line.
    events: Vec<(String, bool, String)>,
}

impl Lines {
    pub(crate) fn is_empty(&self) -> bool {
        self.snapshots.is_empty() && self.events.is_empty()
    }
}

/// Which of a [`Lines`] go ([`Rum::decide`]), in its order, and the views they hold a snapshot of.
pub(crate) struct Decision {
    snapshots: Vec<bool>,
    events: Vec<bool>,
    views: BTreeSet<String>,
}

/// The id of the view an event is of.
fn view_id(event: &Value) -> String {
    event
        .pointer("/view/id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[derive(Clone, Copy)]
struct Shown {
    ui_commit: Option<u64>,
    present_seq: u32,
    shown_ns: u64,
    arrival_ns: u64,
}

pub(crate) struct Rum {
    application: String,
    service: String,
    version: String,
    session: String,
    /// Session-monotonic ns to dates, re-anchored after a sleep (R3).
    wall: Wall,
    /// The record feed sends the UI thread's anchors: the worker's samples are no longer taken (D1).
    fed: bool,
    /// One Feed belongs to one profiled OS window. A later attach has no feed.
    window: Option<u16>,
    views: VecDeque<View>,
    first_view: usize,
    dirty: BTreeSet<usize>,
    commits: BTreeMap<u64, u64>,
    /// At most one observation per input. Compositor-only gestures arrive after their first present.
    shown: BTreeMap<u32, Shown>,
    /// Inputs waiting for their present: when received, the anchor in effect then (their date is fixed by it, D2),
    /// whether profiled, the input.
    pending: VecDeque<(u64, u64, bool, InputSeen)>,
    /// Errors waiting for the first view: when, their date (fixed when received, D2), message, context.
    early_errors: VecDeque<(u64, u64, String, Value)>,
    events: VecDeque<Value>,
    view_events: VecDeque<Value>,
    /// Views with a snapshot in an admitted group not lost since: how many such groups (issue 901).
    admitted_views: BTreeMap<String, u32>,
    dropped: u64,
    unknown_targets: u64,
}

impl Rum {
    pub(crate) fn new(application: String, service: &str, version: &str, session: String, wall: Wall) -> Self {
        Self {
            application,
            service: service.to_owned(),
            version: version.to_owned(),
            session,
            wall,
            fed: false,
            window: None,
            views: VecDeque::new(),
            first_view: 0,
            dirty: BTreeSet::new(),
            commits: BTreeMap::new(),
            shown: BTreeMap::new(),
            pending: VecDeque::new(),
            early_errors: VecDeque::new(),
            events: VecDeque::new(),
            view_events: VecDeque::new(),
            admitted_views: BTreeMap::new(),
            dropped: 0,
            unknown_targets: 0,
        }
    }

    /// The epoch ms of session-monotonic `at_ns`, on the anchor of its stretch of the session.
    fn date(&self, at_ns: u64) -> u64 {
        self.wall.date(at_ns)
    }

    /// The worker woke: sample both clocks before what it drains is dated. Only while no record feed sends the UI
    /// thread's anchors (a session with no window profiled).
    pub(crate) fn take_clocks(&mut self, at: Sample) {
        if !self.fed {
            self.wall.take(at);
        }
    }

    /// The UI thread's wall anchor, from the record feed (D1): from now on it alone dates the session.
    pub(crate) fn anchor(&mut self, from_ns: u64, epoch_ms: u64) {
        self.fed = true;
        self.wall.anchor(from_ns, epoch_ms);
    }

    pub(crate) fn frame(&mut self, head: Head, page_name: impl FnOnce() -> String) {
        self.window = Some(head.window);
        if self.views.back().is_none_or(|view| view.page != head.page) {
            self.visit(head.page, page_name(), head.t0_ns);
        }
        if head.commit != 0 {
            self.commits.insert(head.commit, head.frame);
            if self.commits.len() > KEEP_COMMITS {
                self.commits.pop_first();
            }
        }
    }

    fn visit(&mut self, page: u16, name: String, mut at_ns: u64) {
        let index = self.first_view.saturating_add(self.views.len());
        if let Some(old) = self.views.back_mut() {
            at_ns = at_ns.max(old.started_ns);
            old.ended_ns = Some(at_ns);
            self.dirty.insert(index.saturating_sub(1));
        }
        self.views.push_back(View {
            page,
            id: uuid(),
            name,
            started_ns: at_ns,
            started_date: self.wall.date(at_ns),
            ended_ns: None,
            version: 0,
            actions: 0,
            errors: 0,
            long_tasks: 0,
        });
        self.dirty.insert(index);
        while let Some((at, date, message, context)) = self.early_errors.pop_front() {
            self.error_dated(at, date, &message, context);
        }
        if self.views.len() > KEEP_VISITS {
            if self.dirty.remove(&self.first_view) {
                self.snapshot(self.first_view, at_ns);
            }
            self.views.pop_front();
            self.first_view = self.first_view.saturating_add(1);
        }
    }

    fn view_at(&self, at_ns: u64) -> Option<usize> {
        let first = self.views.front()?;
        if self.first_view != 0 && at_ns < first.started_ns {
            return None;
        }
        Some(
            self.first_view.saturating_add(
                self.views
                    .partition_point(|view| view.started_ns <= at_ns)
                    .saturating_sub(1),
            ),
        )
    }

    fn view_mut(&mut self, index: usize) -> Option<&mut View> {
        self.views.get_mut(index.checked_sub(self.first_view)?)
    }

    pub(crate) fn present(&mut self, present: &Present) {
        let shown_ns = present.shown_ns();
        if shown_ns == 0 {
            return;
        }
        for member in &present.members {
            self.shown.entry(member.input_seq).or_insert(Shown {
                ui_commit: present.ui_commit(),
                present_seq: present.sequence(),
                shown_ns,
                arrival_ns: member.arrival_ns,
            });
        }
        while self.shown.len() > KEEP_PRESENTED_INPUTS {
            self.shown.pop_first();
        }
    }

    pub(crate) fn input(&mut self, received: u64, profiled: bool, input: InputSeen, names: &crate::window::Names) {
        if self.pending.len() == KEEP_EVENTS
            && let Some((received, anchor, profiled, input)) = self.pending.pop_front()
        {
            self.emit_input(received, anchor, profiled, &input, names);
        }
        let anchor = self.wall.anchor_at(received);
        self.pending.push_back((received, anchor, profiled, input));
    }

    pub(crate) fn pending(&self) -> bool {
        !self.views.is_empty() && !self.pending.is_empty()
    }

    fn event(&self, kind: &str, date: u64, index: usize) -> Map<String, Value> {
        let mut event = Map::new();
        let view = index
            .checked_sub(self.first_view)
            .and_then(|offset| self.views.get(offset));
        if let Value::Object(fields) = json!({
            "type": kind,
            "date": date,
            "application": { "id": self.application },
            "session": { "id": self.session, "type": "user" },
            "service": self.service,
            "version": self.version,
            "source": SOURCE,
            "os": { "name": std::env::consts::OS, "version": "-", "version_major": "-" },
            "device": { "type": "desktop", "architecture": std::env::consts::ARCH },
            "_dd": { "format_version": 2 },
        }) {
            event.extend(fields);
        }
        if let Some(view) = view {
            event.insert(
                "view".to_owned(),
                json!({
                    "id": view.id, "url": format!("app://{}/{}", self.service, view.name), "name": view.name,
                }),
            );
        }
        event
    }

    fn push(&mut self, event: Map<String, Value>) {
        let queue = if event.get("type").is_some_and(|kind| kind == "view") {
            &mut self.view_events
        } else {
            &mut self.events
        };
        queue.push_back(Value::Object(event));
        if self.events.len().saturating_add(self.view_events.len()) > KEEP_EVENTS {
            if self.view_events.pop_front().is_none() {
                self.events.pop_front();
            }
            self.dropped = self.dropped.saturating_add(1);
        }
    }

    /// An action on the latest view.
    #[cfg(test)]
    pub(crate) fn fixture_action(&mut self) -> usize {
        let latest = self.first_view.saturating_add(self.views.len().saturating_sub(1));
        let event = self.event("action", 2, latest);
        let bytes = crate::encode::json_len(&event);
        self.push(event);
        bytes
    }

    pub(crate) fn take_dropped(&mut self) -> u64 {
        std::mem::take(&mut self.dropped)
    }

    pub(crate) fn take_unknown_targets(&mut self) -> u64 {
        std::mem::take(&mut self.unknown_targets)
    }

    pub(crate) fn error(&mut self, at_ns: u64, message: &str, context: Value) {
        let date = self.date(at_ns);
        self.error_dated(at_ns, date, message, context);
    }

    fn error_dated(&mut self, at_ns: u64, date: u64, message: &str, mut context: Value) {
        if self.views.is_empty() {
            if self.early_errors.len() == KEEP_EVENTS {
                self.early_errors.pop_front();
                self.dropped = self.dropped.saturating_add(1);
            }
            self.early_errors.push_back((at_ns, date, message.to_owned(), context));
            return;
        }
        let Some(index) = self.view_at(at_ns) else {
            self.dropped = self.dropped.saturating_add(1);
            return;
        };
        let mut event = self.event("error", date, index);
        event.insert(
            "error".to_owned(),
            json!({ "id": uuid(), "message": message, "source": "source" }),
        );
        // The session's own time beside the date: readers join on it, and a sleep moves only the date (R3).
        if let Some(context) = context.as_object_mut() {
            context.insert("mono_ns".to_owned(), at_ns.into());
        }
        event.insert("context".to_owned(), context);
        if let Some(view) = self.view_mut(index) {
            view.errors = view.errors.saturating_add(1);
            self.dirty.insert(index);
        }
        self.push(event);
    }

    pub(crate) fn long_task(&mut self, head: Head, took: Duration) {
        let Some(index) = self.view_at(head.t0_ns) else {
            self.dropped = self.dropped.saturating_add(1);
            return;
        };
        let mut event = self.event("long_task", self.date(head.t0_ns), index);
        let nanos = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        event.insert("long_task".to_owned(), json!({ "id": uuid(), "duration": nanos }));
        event.insert(
            "context".to_owned(),
            json!({ "window": head.window, "frame": head.frame, "mono_ns": head.t0_ns }),
        );
        if let Some(view) = self.view_mut(index) {
            view.long_tasks = view.long_tasks.saturating_add(1);
            self.dirty.insert(index);
        }
        self.push(event);
    }

    /// `anchor`: the epoch ms at session-monotonic 0 when the input was received, which dates it (D2).
    fn emit_input(
        &mut self,
        received: u64,
        anchor: u64,
        profiled: bool,
        input: &InputSeen,
        names: &crate::window::Names,
    ) {
        let (kind, input_kind) = match input.kind {
            InputKind::Click => ("click", "click"),
            InputKind::SecondaryClick => ("click", "secondary_click"),
            InputKind::Hover => ("custom", "hover"),
            InputKind::Drag => ("custom", "drag"),
            InputKind::Key => ("custom", "key"),
            InputKind::Text => ("custom", "text"),
            InputKind::Scroll if input.gesture.is_some() => ("scroll", "scroll"),
            // Routed wheel events belong to the compositor's completed gesture. A direct wheel has no gesture.
            InputKind::Scroll if input.seq == 0 => ("scroll", "scroll"),
            _ => return,
        };
        let shown = if profiled {
            self.shown.get(&input.seq).copied()
        } else {
            None
        };
        let frame = shown.and_then(|shown| self.commits.get(&shown.ui_commit?).copied());
        let mono_ns = shown.map_or(input.at_ns, |shown| shown.arrival_ns);
        let latency_ms = if let Some(gesture) = &input.gesture {
            Some(millis_from_micros(gesture.latency_p95_us))
        } else {
            shown.map(|shown| Duration::from_nanos(shown.shown_ns.saturating_sub(mono_ns)).as_secs_f64() * 1_000.0)
        };
        let at_ns = if mono_ns == 0 { received } else { mono_ns };
        let Some(index) = self.view_at(at_ns) else {
            self.dropped = self.dropped.saturating_add(1);
            return;
        };
        let key = if input.secure {
            Some("•")
        } else {
            input.key.as_deref()
        };
        let site_path = input
            .gesture
            .filter(|_| profiled)
            .and_then(|g| names.components(g.scroller_site));
        let components = site_path.as_deref().unwrap_or(&input.path);
        if input.gesture.is_some_and(|gesture| gesture.scroller_site == 0) && components.is_empty() {
            self.unknown_targets = self.unknown_targets.saturating_add(1);
        }
        let mut context = json!({
            "window": if profiled { self.window } else { None },
            "frame": frame, "input_seq": input.seq, "mono_ns": at_ns,
            "present_seq": shown.map(|shown| shown.present_seq), "shown_ns": shown.map(|shown| shown.shown_ns),
            "latency_ms": latency_ms, "components": components, "input_kind": input_kind,
            "label": input.label, "x": input.at.map(|(x, _)| x), "y": input.at.map(|(_, y)| y), "key": key,
            "to_label": input.to_label, "to_components": input.to_path,
            "to_x": input.to.map(|(x, _)| x), "to_y": input.to.map(|(_, y)| y),
            "duration_ms": input.took.map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX)),
        });
        if let Some(gesture) = &input.gesture
            && let Some(context) = context.as_object_mut()
        {
            context.insert("frames".to_owned(), gesture.frames.into());
            context.insert("missed".to_owned(), gesture.missed.into());
            context.insert("distance_px".to_owned(), gesture.distance.into());
        }
        let date = anchor.saturating_add(at_ns.checked_div(1_000_000).unwrap_or(0));
        let mut event = self.event("action", date, index);
        event.insert(
            "action".to_owned(),
            json!({
                "id": uuid(), "type": kind, "target": { "name": components.join(" > ") },
            }),
        );
        event.insert("context".to_owned(), context);
        if let Some(view) = self.view_mut(index) {
            view.actions = view.actions.saturating_add(1);
        }
        self.dirty.insert(index);
        self.push(event);
    }

    /// Materialize events and count evictions before the worker spools the next window.
    pub(crate) fn prepare(&mut self, last: bool, flush_inputs: bool, names: &crate::window::Names) {
        if last {
            self.dropped = self
                .dropped
                .saturating_add(u64::try_from(self.early_errors.len()).unwrap_or(u64::MAX));
            self.early_errors.clear();
        }
        let mut waiting = VecDeque::new();
        while let Some((at, anchor, profiled, input)) = self.pending.pop_front() {
            if (last || !self.views.is_empty())
                && (last || flush_inputs || !profiled || input.seq == 0 || self.shown.contains_key(&input.seq))
            {
                self.emit_input(at, anchor, profiled, &input, names);
            } else {
                waiting.push_back((at, anchor, profiled, input));
            }
        }
        self.pending = waiting;
        let now = gui::clock::nanos(Instant::now());
        if last && let Some(view) = self.views.back_mut() {
            view.ended_ns = Some(now);
            self.dirty
                .insert(self.first_view.saturating_add(self.views.len().saturating_sub(1)));
        }
        for index in std::mem::take(&mut self.dirty) {
            self.snapshot(index, now);
        }
    }

    /// What waits, serialised for [`Self::decide`] and [`Self::admit_lines`]; the queues are left empty.
    pub(crate) fn take_lines(&mut self) -> Lines {
        let mut lines = Lines::default();
        for view in self.view_events.drain(..) {
            let id = view_id(&view);
            lines.first.entry(id.clone()).or_insert(lines.snapshots.len());
            lines.snapshots.push((id, view.to_string()));
        }
        for event in self.events.drain(..) {
            let action = event.get("type").is_some_and(|kind| kind == "action");
            lines.events.push((view_id(&event), action, event.to_string()));
        }
        lines
    }

    /// Which of `lines` go, asking `charge` for the bytes of each: events first, an action together with the first
    /// snapshot of its view when no group holds one yet (D327), then the other snapshots. Changes nothing.
    pub(crate) fn decide(&self, lines: &Lines, charge: &mut dyn FnMut(usize) -> bool) -> Decision {
        let mut paid = BTreeSet::new();
        let mut views = BTreeSet::new();
        let mut missing = BTreeSet::new();
        let mut events = Vec::with_capacity(lines.events.len());
        for (id, action, line) in &lines.events {
            let needs_view = *action && !self.admitted_views.contains_key(id) && !views.contains(id);
            events.push(if needs_view {
                let snapshot = lines
                    .first
                    .get(id)
                    .and_then(|&at| Some((at, &lines.snapshots.get(at)?.1)));
                match snapshot {
                    Some((at, snapshot)) if charge(snapshot.len().saturating_add(line.len())) => {
                        paid.insert(at);
                        views.insert(id.clone());
                        true
                    }
                    _ => {
                        missing.insert(id);
                        false
                    }
                }
            } else {
                charge(line.len())
            });
        }
        let mut snapshots = Vec::with_capacity(lines.snapshots.len());
        #[cfg(test)]
        if broken::drops_views() {
            return Decision {
                snapshots,
                events,
                views,
            };
        }
        for (at, (id, line)) in lines.snapshots.iter().enumerate() {
            let goes = paid.contains(&at) || ((!missing.contains(id) || views.contains(id)) && charge(line.len()));
            if goes {
                views.insert(id.clone());
            }
            snapshots.push(goes);
        }
        Decision {
            snapshots,
            events,
            views,
        }
    }

    /// The lines `decision` lets go, view snapshots first, and the views they hold a snapshot of. The rest count as
    /// dropped.
    pub(crate) fn admit_lines(&mut self, lines: Lines, decision: Decision) -> (Vec<String>, BTreeSet<String>) {
        let snapshots = lines
            .snapshots
            .into_iter()
            .map(|(_, line)| line)
            .zip(decision.snapshots);
        let events = lines.events.into_iter().map(|(_, _, line)| line).zip(decision.events);
        let mut out = Vec::new();
        for (line, goes) in snapshots.chain(events) {
            if goes {
                out.push(line);
            } else {
                self.dropped = self.dropped.saturating_add(1);
            }
        }
        (out, decision.views)
    }

    /// The spool admitted a group holding a snapshot of each of `views`.
    pub(crate) fn commit_views(&mut self, views: BTreeSet<String>) {
        for id in views {
            let count = self.admitted_views.entry(id).or_default();
            *count = count.saturating_add(1);
        }
        let active: BTreeSet<_> = self.views.iter().map(|v| v.id.as_str()).collect();
        self.admitted_views.retain(|id, _| active.contains(id.as_str()));
    }

    /// `events`, of one admitted group, are gone for good (issue 901). A view they held a snapshot of has one group
    /// fewer holding it, counted by the same unit as [`Self::commit_views`] (one per view per group, however many
    /// snapshots of it the group held). When that was the last, a view still kept is snapshotted again, so the next
    /// action of it goes with it (D327); one no longer kept cannot be, and its lost line is counted where every lost
    /// RUM line is (`dropped.rum`).
    pub(crate) fn lost(&mut self, events: &[Value]) {
        #[cfg(test)]
        if broken::forgets_lost_views() {
            return;
        }
        let ids: BTreeSet<&str> = events
            .iter()
            .filter(|event| {
                event.get("type").is_some_and(|kind| kind == "view")
                    && event.pointer("/session/id").and_then(Value::as_str) == Some(self.session.as_str())
            })
            .filter_map(|event| event.pointer("/view/id").and_then(Value::as_str))
            .collect();
        for id in ids {
            let Some(count) = self.admitted_views.get_mut(id) else {
                continue;
            };
            *count = count.saturating_sub(1);
            if *count > 0 {
                continue;
            }
            self.admitted_views.remove(id);
            if let Some(offset) = self.views.iter().position(|view| view.id == id) {
                self.dirty.insert(self.first_view.saturating_add(offset));
            }
        }
    }

    fn snapshot(&mut self, index: usize, now: u64) {
        if let Some(event) = self.view_event(index, now) {
            self.push(event);
        }
    }

    /// Whether a group other than the one losing it holds an admitted snapshot of view `id` (issue 901).
    pub(crate) fn held_elsewhere(&self, id: &str) -> bool {
        #[cfg(test)]
        if broken::forgets_lost_views() {
            return true;
        }
        self.admitted_views.get(id).is_some_and(|count| *count > 1)
    }

    /// A fresh snapshot of this run's view `id`, to go before an action whose view went with a lost group (D327);
    /// `None` when the view is not kept (another run's, or gone from the history).
    pub(crate) fn snapshot_view(&mut self, id: &str) -> Option<String> {
        let offset = self.views.iter().position(|view| view.id == id)?;
        let index = self.first_view.saturating_add(offset);
        let event = self.view_event(index, gui::clock::nanos(Instant::now()))?;
        Some(Value::Object(event).to_string())
    }

    /// The group holding the snapshots [`Self::snapshot_view`] made of `views` is admitted: they count as admitted,
    /// and the snapshot [`Self::lost`] asked for is made.
    pub(crate) fn commit_paired(&mut self, views: BTreeSet<String>) {
        for id in &views {
            if let Some(offset) = self.views.iter().position(|view| &view.id == id) {
                self.dirty.remove(&self.first_view.saturating_add(offset));
            }
        }
        self.commit_views(views);
    }

    fn view_event(&mut self, index: usize, now: u64) -> Option<Map<String, Value>> {
        let view = index
            .checked_sub(self.first_view)
            .and_then(|offset| self.views.get(offset))?;
        let mut event = self.event("view", view.started_date, index);
        if let Some(view_json) = event.get_mut("view").and_then(Value::as_object_mut) {
            view_json.extend(Map::from_iter([
                (
                    "time_spent".to_owned(),
                    view.ended_ns.unwrap_or(now).saturating_sub(view.started_ns).into(),
                ),
                ("is_active".to_owned(), view.ended_ns.is_none().into()),
                ("action".to_owned(), json!({ "count": view.actions })),
                ("error".to_owned(), json!({ "count": view.errors })),
                ("long_task".to_owned(), json!({ "count": view.long_tasks })),
                ("resource".to_owned(), json!({ "count": 0 })),
            ]));
        }
        event.insert("context".to_owned(), json!({ "mono_ns": view.started_ns }));
        let version = view.version.saturating_add(1);
        event.insert(
            "_dd".to_owned(),
            json!({ "format_version": 2, "document_version": version }),
        );
        if let Some(view) = self.view_mut(index) {
            view.version = version;
        }
        Some(event)
    }

    pub(crate) fn has_events(&self) -> bool {
        !self.dirty.is_empty()
    }
}

/// Deliberately broken RUM for the referees' class-11 tests: a view whose admitted snapshot is lost is neither
/// snapshotted again nor paired with the actions its group's rest keeps (issue 901, Codex r1 finding 1, as it was);
/// or actions are admitted without their view snapshots at all (D327 broken).
#[cfg(test)]
pub(crate) mod broken {
    use std::cell::Cell;

    thread_local! {
        static FORGETS_LOST_VIEWS: Cell<bool> = const { Cell::new(false) };
    }

    /// Forget lost views on this thread until the guard drops.
    pub(crate) fn forget_lost_views() -> Remembers {
        FORGETS_LOST_VIEWS.set(true);
        Remembers
    }

    pub(super) fn forgets_lost_views() -> bool {
        FORGETS_LOST_VIEWS.get()
    }

    /// Lost views are snapshotted again when this drops.
    pub(crate) struct Remembers;

    impl Drop for Remembers {
        fn drop(&mut self) {
            FORGETS_LOST_VIEWS.set(false);
        }
    }

    thread_local! {
        static DROPS_VIEWS: Cell<bool> = const { Cell::new(false) };
    }

    /// Admit actions without their view snapshots (D327 broken) on this thread until the guard drops.
    pub(crate) fn drop_views() -> Mended {
        DROPS_VIEWS.set(true);
        Mended
    }

    pub(super) fn drops_views() -> bool {
        DROPS_VIEWS.get()
    }

    /// Views go with their actions again when this drops.
    pub(crate) struct Mended;

    impl Drop for Mended {
        fn drop(&mut self) {
            DROPS_VIEWS.set(false);
        }
    }
}

pub(crate) fn millis_from_micros(us: u64) -> f64 {
    Duration::from_micros(us).as_secs_f64() * 1_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rum() -> Rum {
        Rum::new("local".to_owned(), "test", "1", "session".to_owned(), Wall::fixed(0))
    }

    /// Review r1 N1: a lost group takes one count off each view it held a snapshot of, as admitting it added one,
    /// however many snapshots of the view it held. Two groups hold view 0; one lost with two of its snapshots leaves
    /// the other holding it, and no snapshot is asked for.
    #[test]
    fn a_lost_group_takes_off_what_its_admission_counted() {
        let mut rum = rum();
        let head = crate::encode::Head::read(&crate::testkit::block(1, 1, 0, 0, 1)).unwrap();
        rum.frame(head, || "page".into());
        rum.dirty.clear();
        let view = Value::Object(rum.view_event(0, 0).unwrap());
        let id = view["view"]["id"].as_str().unwrap().to_owned();
        rum.commit_views(BTreeSet::from([id.clone()]));
        rum.commit_views(BTreeSet::from([id.clone()]));
        rum.lost(&[view.clone(), view]);
        assert_eq!(rum.admitted_views.get(&id), Some(&1));
        assert!(
            rum.dirty.is_empty(),
            "a snapshot was asked for while another group holds the view"
        );
    }

    /// R3: the session's clock (`Instant`, `mach_absolute_time` on macOS) stops while the system sleeps, the wall
    /// clock does not. Every date RUM sends after a sleep of an hour is still the wall time of the moment it names,
    /// within a second: views, long tasks, errors and a view that began before the sleep alike.
    #[test]
    fn dates_after_a_sleep_are_the_wall_time() {
        const SLEPT_MS: u64 = 3_600_000;
        let mut clock = crate::testkit::FakeClock::new(1_796_000_000_000);
        let mut rum = Rum::new(
            "local".to_owned(),
            "test",
            "1",
            "session".to_owned(),
            Wall::new(clock.now()),
        );
        let mut truth = Vec::new();
        clock.run(1_000_000_000);
        rum.take_clocks(clock.now());
        let home = Head {
            page: 1,
            t0_ns: 1_000_000_000,
            ..Head::default()
        };
        rum.frame(home, || "Home".to_owned());
        truth.push(("view Home", clock.now().epoch_ms));
        clock.run(1_000_000_000);
        // The worker's last wake before the lid closes.
        rum.take_clocks(clock.now());
        clock.sleep_ms(SLEPT_MS);
        clock.run(500_000_000);
        // The first wake after it: what it drains is dated from here.
        rum.take_clocks(clock.now());
        let settings = Head {
            page: 2,
            frame: 9,
            t0_ns: 2_400_000_000,
            ..Head::default()
        };
        rum.frame(settings, || "Settings".to_owned());
        let at_settings = clock.now().epoch_ms.saturating_sub(100);
        truth.push(("view Settings", at_settings));
        rum.long_task(settings, Duration::from_millis(80));
        truth.push(("long_task", at_settings));
        rum.error(2_450_000_000, "slow", json!({}));
        truth.push(("error", clock.now().epoch_ms.saturating_sub(50)));
        rum.prepare(true, true, &crate::window::Names::default());
        let events: Vec<&Value> = rum.view_events.iter().chain(rum.events.iter()).collect();
        for (what, wall) in truth {
            let (kind, view) = what.split_once(' ').unwrap_or((what, ""));
            let event = events
                .iter()
                .find(|e| e["type"] == kind && (view.is_empty() || e["view"]["name"] == view))
                .unwrap_or_else(|| panic!("no {what} event"));
            let date = event["date"].as_u64().unwrap();
            assert!(
                date.abs_diff(wall) <= 1_000,
                "{what} dated {date}, wall time {wall}: off by {} ms",
                i128::from(date) - i128::from(wall)
            );
        }
        // Every event keeps the session's own time for joins, whatever its date.
        assert!(events.iter().all(|e| e["context"]["mono_ns"].is_u64()));
    }

    /// Review r1 (Codex 1b, D2): a view's date is fixed when the visit begins. Later snapshots of the retained
    /// view repeat it, however many sleeps come after and whatever anchors they evict.
    #[test]
    fn a_retained_view_keeps_its_first_date() {
        let mut clock = crate::testkit::FakeClock::new(1_796_000_000_000);
        let mut rum = Rum::new(
            "local".to_owned(),
            "test",
            "1",
            "session".to_owned(),
            Wall::new(clock.now()),
        );
        clock.run(200_000_000);
        clock.sleep_ms(3_600_000);
        rum.take_clocks(clock.now());
        let home = Head {
            page: 1,
            t0_ns: 200_000_000,
            ..Head::default()
        };
        rum.frame(home, || "Home".to_owned());
        rum.prepare(false, true, &crate::window::Names::default());
        let first = rum.view_events.back().unwrap()["date"].as_u64().unwrap();
        for _ in 0..70 {
            clock.run(1_000_000_000);
            clock.sleep_ms(3_600_000);
            rum.take_clocks(clock.now());
        }
        // An error in the same visit makes a new snapshot of it.
        rum.error(clock.now().mono_ns, "slow", json!({}));
        rum.prepare(false, true, &crate::window::Names::default());
        let later = rum.view_events.back().unwrap();
        assert_eq!(later["_dd"]["document_version"], 2);
        assert_eq!(later["date"].as_u64().unwrap(), first, "the visit's date moved");
    }

    /// Review r1 Codex 1a, D1 (consumer side): a frame recorded before the sleep and drained after it, by a worker
    /// that woke only after the sleep, keeps the date before the sleep. The UI thread's anchors (the feed's
    /// `NameDelta::Wall`, sent before the blocks they date) decide, not the worker's samples.
    #[test]
    fn a_frame_drained_after_a_sleep_keeps_the_date_before_it() {
        const EPOCH: u64 = 1_796_000_000_000;
        const SLEPT_MS: u64 = 3_600_000;
        let mut clock = crate::testkit::FakeClock::new(EPOCH);
        let mut rum = Rum::new(
            "local".to_owned(),
            "test",
            "1",
            "session".to_owned(),
            Wall::new(clock.now()),
        );
        // The worker's last wake before the sleep, then the UI thread's first anchor and a frame it did not wake for.
        clock.run(500_000_000);
        rum.take_clocks(clock.now());
        rum.anchor(0, EPOCH);
        let home = Head {
            page: 1,
            t0_ns: 1_000_000_000,
            ..Head::default()
        };
        let home_wall = EPOCH + 1_000;
        // The lid closes after that frame ended (1.1 s); the next frame re-anchors from just past it.
        clock.run(700_000_000);
        clock.sleep_ms(SLEPT_MS);
        rum.take_clocks(clock.now());
        rum.anchor(1_100_000_001, EPOCH + SLEPT_MS);
        let settings = Head {
            page: 2,
            t0_ns: 1_150_000_000,
            ..Head::default()
        };
        // Drained together after the sleep.
        rum.frame(home, || "Home".to_owned());
        rum.frame(settings, || "Settings".to_owned());
        rum.prepare(true, true, &crate::window::Names::default());
        let date = |name: &str| {
            rum.view_events
                .iter()
                .find(|e| e["view"]["name"] == name)
                .and_then(|e| e["date"].as_u64())
                .unwrap()
        };
        assert_eq!(
            date("Home"),
            home_wall,
            "the queued frame took the date after the sleep"
        );
        assert_eq!(date("Settings"), EPOCH + SLEPT_MS + 1_150);
    }

    /// D2: an error that waits for the first view is dated when it is received, not when the view comes, so the
    /// anchors taken meanwhile cannot move it.
    #[test]
    fn an_early_error_keeps_the_date_it_was_received_at() {
        let mut clock = crate::testkit::FakeClock::new(1_796_000_000_000);
        let mut rum = Rum::new(
            "local".to_owned(),
            "test",
            "1",
            "session".to_owned(),
            Wall::new(clock.now()),
        );
        clock.run(100_000_000);
        rum.take_clocks(clock.now());
        rum.error(clock.now().mono_ns, "early", json!({}));
        let wall = clock.now().epoch_ms;
        for _ in 0..70 {
            clock.run(1_000_000_000);
            clock.sleep_ms(3_600_000);
            rum.take_clocks(clock.now());
        }
        let home = Head {
            page: 1,
            t0_ns: 1,
            ..Head::default()
        };
        rum.frame(home, || "Home".to_owned());
        let error = rum.events.iter().find(|e| e["type"] == "error").unwrap();
        assert_eq!(error["date"].as_u64().unwrap(), wall);
    }

    #[test]
    fn field_send_b_view_lookup_before_frames_creates_no_visit() {
        let mut rum = rum();
        assert_eq!(rum.view_at(1), None);
        rum.error(1, "early", Value::Null);
        assert!(rum.views.is_empty());
        rum.frame(
            Head {
                page: 1,
                t0_ns: 2,
                ..Head::default()
            },
            || "Home".to_owned(),
        );
        assert_eq!(rum.view_at(1), Some(0));
        assert_eq!(rum.events.front().unwrap()["view"]["name"], "Home");
    }

    #[test]
    fn field_send_b_visit_history_is_bounded() {
        let mut rum = rum();
        for ordinal in 0..4_097u64 {
            rum.frame(
                Head {
                    page: u16::try_from(ordinal % 2).unwrap(),
                    t0_ns: ordinal,
                    ..Head::default()
                },
                || "Test".to_owned(),
            );
        }
        assert_eq!(rum.views.len(), 4_096);
    }

    /// Every visit is a view or a counted drop when more events wait than the queue holds: 2,001 visits and one long
    /// task leave the long task, 1,999 views and 2 drops, the oldest visits'.
    #[test]
    fn every_visit_past_the_queue_is_a_counted_drop() {
        let mut rum = rum();
        for visit in 0..2_001u64 {
            let head = Head {
                page: u16::try_from(visit % 2).unwrap(),
                t0_ns: visit,
                ..Head::default()
            };
            rum.frame(head, || format!("visit {visit}"));
            if visit == 1_000 {
                rum.long_task(head, Duration::from_millis(80));
            }
        }
        rum.prepare(true, true, &crate::window::Names::default());
        assert_eq!(rum.events.len(), 1);
        assert_eq!(rum.view_events.len(), 1_999);
        assert_eq!(rum.take_dropped(), 2);
        assert_eq!(rum.view_events.front().unwrap()["view"]["name"], "visit 2");
    }

    #[test]
    fn field_send_b_view_snapshots_yield_to_actions_and_errors() {
        let mut rum = rum();
        for _ in 0..KEEP_EVENTS {
            rum.push(Map::from_iter([("type".to_owned(), "view".into())]));
        }
        for kind in ["action", "error"] {
            rum.push(Map::from_iter([("type".to_owned(), kind.into())]));
        }
        assert_eq!(rum.view_events.len(), KEEP_EVENTS.saturating_sub(2));
        assert_eq!(rum.events.len(), 2);
        assert_eq!(rum.take_dropped(), 2);

        rum.view_events.clear();
        for _ in 2..KEEP_EVENTS {
            rum.push(Map::from_iter([("type".to_owned(), "action".into())]));
        }
        rum.push(Map::from_iter([("type".to_owned(), "view".into())]));
        assert!(rum.view_events.is_empty());
        assert_eq!(rum.events.len(), KEEP_EVENTS);
        assert_eq!(rum.take_dropped(), 1);
    }
}
