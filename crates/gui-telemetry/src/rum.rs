//! Datadog RUM events for one telemetry session.
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use gui::observe::{InputKind, InputSeen};
use serde_json::{Map, Value, json};

use crate::encode::{Head, Present};
use crate::random_id;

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
    ended_ns: Option<u64>,
    version: u64,
    actions: u64,
    errors: u64,
    long_tasks: u64,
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
    mono0_epoch_ms: u64,
    /// One Feed belongs to one profiled OS window. A later attach has no feed.
    window: Option<u16>,
    views: VecDeque<View>,
    first_view: usize,
    dirty: BTreeSet<usize>,
    commits: BTreeMap<u64, u64>,
    /// At most one observation per input. Compositor-only gestures arrive after their first present.
    shown: BTreeMap<u32, Shown>,
    pending: VecDeque<(u64, bool, InputSeen)>,
    early_errors: VecDeque<(u64, String, Value)>,
    events: VecDeque<Value>,
    view_events: VecDeque<Value>,
    admitted_views: BTreeSet<String>,
    dropped: u64,
    unknown_targets: u64,
}

impl Rum {
    pub(crate) fn new(application: String, service: &str, version: &str, session: String, mono0_epoch_ms: u64) -> Self {
        Self {
            application,
            service: service.to_owned(),
            version: version.to_owned(),
            session,
            mono0_epoch_ms,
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
            admitted_views: BTreeSet::new(),
            dropped: 0,
            unknown_targets: 0,
        }
    }

    fn date(&self, at_ns: u64) -> u64 {
        self.mono0_epoch_ms.saturating_add(at_ns.saturating_div(1_000_000))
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
            ended_ns: None,
            version: 0,
            actions: 0,
            errors: 0,
            long_tasks: 0,
        });
        self.dirty.insert(index);
        while let Some((at, message, context)) = self.early_errors.pop_front() {
            self.error(at, &message, context);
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
            && let Some((received, profiled, input)) = self.pending.pop_front()
        {
            self.emit_input(received, profiled, &input, names);
        }
        self.pending.push_back((received, profiled, input));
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

    #[cfg(test)]
    pub(crate) fn fixture_action(&mut self) -> usize {
        let event = self.event("action", 2, 0);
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
        if self.views.is_empty() {
            if self.early_errors.len() == KEEP_EVENTS {
                self.early_errors.pop_front();
                self.dropped = self.dropped.saturating_add(1);
            }
            self.early_errors.push_back((at_ns, message.to_owned(), context));
            return;
        }
        let Some(index) = self.view_at(at_ns) else {
            self.dropped = self.dropped.saturating_add(1);
            return;
        };
        let mut event = self.event("error", self.date(at_ns), index);
        event.insert(
            "error".to_owned(),
            json!({ "id": uuid(), "message": message, "source": "source" }),
        );
        event.insert("context".to_owned(), context);
        if let Some(view) = self.view_mut(index) {
            view.errors = view.errors.saturating_add(1);
            self.dirty.insert(index);
        }
        self.push(event);
    }

    pub(crate) fn long_task(&mut self, head: Head, date: u64, took: Duration) {
        let Some(index) = self.view_at(head.t0_ns) else {
            self.dropped = self.dropped.saturating_add(1);
            return;
        };
        let mut event = self.event("long_task", date, index);
        let nanos = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        event.insert("long_task".to_owned(), json!({ "id": uuid(), "duration": nanos }));
        event.insert(
            "context".to_owned(),
            json!({ "window": head.window, "frame": head.frame }),
        );
        if let Some(view) = self.view_mut(index) {
            view.long_tasks = view.long_tasks.saturating_add(1);
            self.dirty.insert(index);
        }
        self.push(event);
    }

    fn emit_input(&mut self, received: u64, profiled: bool, input: &InputSeen, names: &crate::window::Names) {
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
        let mut event = self.event("action", self.date(at_ns), index);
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
        while let Some((at, profiled, input)) = self.pending.pop_front() {
            if (last || !self.views.is_empty())
                && (last || flush_inputs || !profiled || input.seq == 0 || self.shown.contains_key(&input.seq))
            {
                self.emit_input(at, profiled, &input, names);
            } else {
                waiting.push_back((at, profiled, input));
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

    pub(crate) fn admit_lines(&mut self, mut charge: impl FnMut(usize) -> bool) -> (Vec<String>, BTreeSet<String>) {
        if self.view_events.is_empty() && self.events.is_empty() {
            return Default::default();
        }
        let mut snapshots = Vec::new();
        let mut first = BTreeMap::new();
        for view in self.view_events.drain(..) {
            let id = view
                .pointer("/view/id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            first.entry(id.clone()).or_insert(snapshots.len());
            snapshots.push((id, view.to_string(), false));
        }
        let mut actions = Vec::new();
        let mut new_views = BTreeSet::new();
        let mut missing = BTreeSet::new();
        for event in self.events.drain(..) {
            let line = event.to_string();
            let id = event.pointer("/view/id").and_then(Value::as_str).unwrap_or_default();
            let needs_view = event.get("type").is_some_and(|kind| kind == "action")
                && !self.admitted_views.contains(id)
                && !new_views.contains(id);
            let admitted = if needs_view {
                if let Some((_, snapshot, paid)) = first.get(id).and_then(|i| snapshots.get_mut(*i))
                    && charge(snapshot.len().saturating_add(line.len()))
                {
                    *paid = true;
                    new_views.insert(id.to_owned());
                    true
                } else {
                    missing.insert(id.to_owned());
                    false
                }
            } else {
                charge(line.len())
            };
            if admitted {
                actions.push(line);
            } else {
                self.dropped = self.dropped.saturating_add(1);
            }
        }
        let mut lines = Vec::new();
        for (id, line, paid) in snapshots {
            if paid || ((!missing.contains(&id) || new_views.contains(&id)) && charge(line.len())) {
                new_views.insert(id);
                lines.push(line);
            } else {
                self.dropped = self.dropped.saturating_add(1);
            }
        }
        lines.extend(actions);
        (lines, new_views)
    }

    pub(crate) fn commit_views(&mut self, views: BTreeSet<String>) {
        self.admitted_views.extend(views);
        let active: BTreeSet<_> = self.views.iter().map(|v| v.id.as_str()).collect();
        self.admitted_views.retain(|id| active.contains(id.as_str()));
    }

    fn snapshot(&mut self, index: usize, now: u64) {
        let Some(view) = index
            .checked_sub(self.first_view)
            .and_then(|offset| self.views.get(offset))
        else {
            return;
        };
        let mut event = self.event("view", self.date(view.started_ns), index);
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
        let version = view.version.saturating_add(1);
        event.insert(
            "_dd".to_owned(),
            json!({ "format_version": 2, "document_version": version }),
        );
        if let Some(view) = self.view_mut(index) {
            view.version = version;
        }
        self.push(event);
    }

    pub(crate) fn has_events(&self) -> bool {
        !self.dirty.is_empty()
    }
}

pub(crate) fn millis_from_micros(us: u64) -> f64 {
    Duration::from_micros(us).as_secs_f64() * 1_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rum() -> Rum {
        Rum::new("local".to_owned(), "test", "1", "session".to_owned(), 0)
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
