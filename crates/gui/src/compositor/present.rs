//! The render thread's present records (ADR-0051 §4.3, research note
//! `docs/research-2026-12-10-field-present.md`): one per frame it draws,
//! in every build, joined by key and never by position.
//!
//! **Inputs.** The render thread takes every input (ADR-0033), so it numbers
//! them ([`Ledger::input`], [`Ledger::wheel`]). One handed on to the UI
//! belongs to the next main frame granted after it (the UI handles its
//! channel in order); a wheel the compositor applies belongs to the next
//! frame drawn.
//!
//! **Shown-by (the token rule, Chromium's `PopPendingCallbacks`).** A
//! commit answering grant `k` that is drawn shows every input span of a
//! grant at or below `k` first: a commit superseded before it was drawn
//! leaves its inputs to the later one. A draw whose present failed hands
//! its spans on to the next draw. So each input is shown by exactly one
//! present. Shown-by is when the next acquire returns ([`Ledger::shown`]);
//! a draw with nothing new to present shows from its target vblank; when
//! the thread idles first, the vsync's prediction stands in
//! ([`Ledger::idle`], flagged [`PresentRecord::ESTIMATED`]).
//!
//! **GPU time** joins by the frame's timing tag ([`Ledger::gpu`]), including
//! callbacks that finish out of order.
//!
//! **Scroll gestures.** Wheels are grouped by the platform's phases; at its
//! end a gesture is one [`Gesture`] for the observer.
//!
//! Grants, input chains, pending records and handoff queues are bounded and
//! preallocated (D300).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Weak};

use super::latch::Boundary;
use crate::profile::record::{PRESENT_RECORD_BYTES, PresentRecord};

/// Records waiting for shown-by or their GPU time.
pub(crate) const PENDING: usize = 8;
/// A gesture's latency spread: 1 ms buckets, the last one open.
const BUCKETS: usize = 128;

mod members;
use crate::observe::{InputKind, PresentInput};
use crate::profile::{DrawnCounts, Shows};
use members::{Chain, Members};

/// A present and its exact member inputs. Missing membership means the whole
/// present must be counted as dropped.
pub(crate) struct Delivery<'a> {
    pub(crate) drawn: Option<DrawnCounts>,
    pub(crate) record: PresentRecord,
    pub(crate) members: Option<&'a [PresentInput]>,
    pub(crate) interval_ns: u64,
    pub(crate) gesture: Option<Gesture>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Span {
    chain: Chain,
    incomplete: bool,
    /// How many.
    count: u32,
    /// When the oldest came.
    oldest_ns: u64,
}

impl Span {
    fn add(&mut self, seq: u32, at_ns: u64, kind: InputKind, members: &mut Members) {
        if seq != 0 {
            members.add(
                &mut self.chain,
                PresentInput {
                    input_seq: seq,
                    arrival_ns: at_ns,
                    kind,
                },
            );
        }
        self.oldest_ns = if self.count == 0 {
            at_ns
        } else {
            self.oldest_ns.min(at_ns)
        };
        self.count = self.count.saturating_add(1);
    }

    fn merge(&mut self, other: Self, members: &mut Members) {
        self.incomplete |= other.incomplete;
        if other.count == 0 {
            return;
        }
        if self.count == 0 {
            *self = Self {
                incomplete: self.incomplete,
                ..other
            };
            return;
        }
        members.append(&mut self.chain, other.chain);
        self.count = self.count.saturating_add(other.count);
        self.oldest_ns = self.oldest_ns.min(other.oldest_ns);
    }
}

/// Where a wheel went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WheelTo {
    /// The compositor scrolled by it: shown by the next draw.
    Compositor,
    /// Handed on to the UI: shown with the commit answering its grant.
    Ui,
    /// It moved nothing: no frame shows it (a gesture's all the same).
    Nowhere,
}

/// How a draw ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Presented: shown once the next acquire returns.
    Presented,
    /// Nothing new to present: on screen from its target vblank.
    Same,
    /// Its present failed (no texture): owed, its inputs go on to the next.
    Failed,
    /// Drawn offscreen for a hidden window a devtools request waits on
    /// (ADR-0056): in the timeline from its target vblank, as `Same`, its
    /// record flagged [`PresentRecord::OFFSCREEN`] (no photon came of it).
    Offscreen,
}

/// What a draw was, as the render thread drew it (session ns).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Draw {
    pub(crate) drawn: Option<DrawnCounts>,
    /// Composed the current scroll state; a resize fallback copies the previous canvas.
    pub(crate) composed: bool,
    /// The last commit it shows.
    pub(crate) commit: u64,
    /// The grant the commit it applied answers, if it applied one.
    pub(crate) answers: Option<u64>,
    /// Drawn while the UI owed a commit.
    pub(crate) without_ui: bool,
    /// It made a lost device again first.
    pub(crate) renewed: bool,
    pub(crate) vblank_ns: u64,
    pub(crate) target_ns: u64,
    pub(crate) drawing_ns: u64,
    pub(crate) submitted_ns: u64,
    /// The display's interval.
    pub(crate) interval_ns: u64,
    pub(crate) outcome: Outcome,
    /// Its GPU timing tag, when its passes were timed.
    pub(crate) gpu_tag: Option<u64>,
    /// Its presented tag, when the OS reports when it reached the screen (D488).
    pub(crate) presented_tag: Option<u64>,
}

/// One scroll gesture as one unit (ADR-0051 §7, a RUM scroll action).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Gesture {
    /// Interned site of the first scroller the gesture moved, falling back to its latched scroller at an edge.
    /// Zero when the site is unknown.
    pub scroller_site: u32,
    pub(crate) scroller: Option<crate::layout::Slot>,
    /// Its first input's sequence (the render thread's numbering).
    pub first_input_seq: u32,
    /// The wheel events it was made of.
    pub inputs: u32,
    /// The frames shown while it went on.
    pub frames: u32,
    /// The vblanks they missed.
    pub missed: u32,
    /// How far its wheels moved, as the platform gave them (logical pixels
    /// for a precise device, its own steps for a notched wheel).
    pub distance: f32,
    /// The 95th percentile of its frames' input-to-shown, microseconds
    /// (1 ms buckets: its bucket's end, at most the worst seen; the last
    /// bucket is open).
    pub latency_p95_us: u64,
    /// When its first input came (session ns, `gui::clock::nanos`).
    pub began_ns: u64,
    /// Interval of the final shown draw, for a standalone close delivery.
    pub(crate) interval_ns: u64,
}

#[derive(Clone, Copy, Debug)]
struct OpenGesture {
    g: Gesture,
    moved_scroller: bool,
    /// No more wheels: it ends once its last frame is shown.
    closing: bool,
    /// Its frames' input-to-shown, by millisecond.
    hist: [u32; BUCKETS],
    worst_us: u64,
    /// Its id, for the records drawn while it went on.
    id: u32,
    /// Latest wheel handled by the UI waits for a grant, then for its commit.
    ui_wait: Option<UiWheel>,
}

#[derive(Clone, Copy, Debug)]
enum UiWheel {
    Ungranted,
    Granted(u64),
}

#[derive(Clone, Copy, Debug, Default)]
struct Pending {
    pub(crate) drawn: Option<DrawnCounts>,
    rec: PresentRecord,
    shows: Span,
    /// Shown-by still to come.
    wait_shown: bool,
    /// Its GPU time still to come, under this tag.
    gpu_tag: Option<u64>,
    /// When it reached the screen still to come from the OS, under this tag:
    /// shown-by is that time, not the next acquire or a prediction (D488).
    presented_tag: Option<u64>,
    /// When its oldest input came, if it shows one first.
    oldest_ns: Option<u64>,
    /// The display's interval when drawn.
    interval_ns: u64,
    /// The gesture it was drawn in, if one.
    gesture: Option<u32>,
    ended: Option<Gesture>,
}

impl Pending {
    fn lose_gpu(&mut self) {
        if self.gpu_tag.take().is_some() {
            self.rec.flags |= PresentRecord::GPU_LOST;
        }
    }

    fn resolved(&self) -> bool {
        !self.wait_shown && self.gpu_tag.is_none() && self.presented_tag.is_none()
    }
}

/// The render thread's present bookkeeping (see the module).
#[derive(Debug)]
pub(crate) struct Ledger {
    pub(crate) ids: Arc<InputIds>,
    handled_recovery: Span,
    committed_recovery: Span,
    present_seq: u32,
    /// Latest draw that can be shown. A failed draw does not supersede a held gesture present.
    last_success: u32,
    members: Members,
    /// Inputs handed on since the last grant.
    open: Span,
    /// Grants and the inputs handed on before each, oldest first.
    grants: VecDeque<(u64, Span)>,
    /// Interval of grants for which even the bounded grant queue had no slot.
    lost_grants: Option<(u64, u64)>,
    /// Inputs of a draw whose present failed.
    carried: Span,
    // An applied commit owns its attempts up to its first showing present.
    unshown_draw: Option<(u64, Option<DrawnCounts>)>,
    /// Wheels the compositor applied since the last draw.
    wheels: Span,
    pending: [Pending; PENDING],
    head: usize,
    len: usize,
    gesture: Option<OpenGesture>,
    gestures_made: u32,
    /// A gesture that ended, for the observer.
    ended: Option<Gesture>,
    forced_gesture: Option<Gesture>,
    /// Records forced out before they resolved (the ring was full).
    forced: u64,
    /// Tests: the referee's broken variant, which resolves only the grant a
    /// commit answers, not those at or below it (a superseded commit's
    /// inputs are then never shown).
    #[cfg(test)]
    pub(crate) broken: bool,
    #[cfg(test)]
    test_latch: super::latch::WheelGesture<(), ()>,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            ids: Arc::default(),
            handled_recovery: Span::default(),
            committed_recovery: Span::default(),
            present_seq: 0,
            last_success: 0,
            members: Members::with_capacity(PENDING),
            open: Span::default(),
            grants: VecDeque::with_capacity(PENDING),
            lost_grants: None,
            carried: Span::default(),
            unshown_draw: None,
            wheels: Span::default(),
            pending: [Pending::default(); PENDING],
            head: 0,
            len: 0,
            gesture: None,
            gestures_made: 0,
            ended: None,
            forced_gesture: None,
            forced: 0,
            #[cfg(test)]
            broken: false,
            #[cfg(test)]
            test_latch: Default::default(),
        }
    }
}

/// The render thread's per-window identity source, shared with its diversion route.
#[derive(Default, Debug)]
pub(crate) struct InputIds(pub(super) AtomicU32);

impl InputIds {
    pub(crate) fn next(&self) -> u32 {
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |last| last.checked_add(1))
            .map_or(0, |last| last.saturating_add(1))
    }
}

impl Ledger {
    pub(crate) fn attach(&mut self) {
        self.members.attach();
        self.grants
            .reserve_exact(members::CAPACITY.saturating_sub(self.grants.len()));
    }

    /// The UI accepted a diverted input, after any wait for its latch.
    pub(crate) fn handled_recovery(&mut self, input: PresentInput) {
        self.handled_recovery
            .add(input.input_seq, input.arrival_ns, input.kind, &mut self.members);
    }

    /// Only an accepted commit includes the UI input handled before it.
    pub(crate) fn recovery_commit(&mut self) {
        self.committed_recovery
            .merge(std::mem::take(&mut self.handled_recovery), &mut self.members);
    }

    /// An input handed on to the UI at `at_ns`: its sequence.
    pub(crate) fn input(&mut self, at_ns: u64, kind: InputKind) -> u32 {
        let seq = self.ids.next();
        self.open.add(seq, at_ns, kind, &mut self.members);
        seq
    }

    /// Number a wheel and observe the gesture boundary supplied by its routing latch.
    pub(crate) fn wheel_observed(&mut self, at_ns: u64, boundary: Boundary, delta: (f32, f32), to: WheelTo) -> u32 {
        let seq = self.ids.next();
        match to {
            WheelTo::Ui => self.open.add(seq, at_ns, InputKind::Scroll, &mut self.members),
            WheelTo::Compositor => self.wheels.add(seq, at_ns, InputKind::Scroll, &mut self.members),
            WheelTo::Nowhere => {}
        }
        if self
            .gesture
            .as_ref()
            .is_none_or(|g| g.closing || g.g.began_ns != boundary.began)
        {
            // The one before ends now, its frames shown or not: a new one began.
            if let Some(g) = &mut self.gesture {
                g.closing = true;
            }
            self.end_gesture(true);
            self.gestures_made = self.gestures_made.wrapping_add(1);
            self.gesture = Some(OpenGesture {
                g: Gesture {
                    first_input_seq: seq,
                    began_ns: boundary.began,
                    ..Gesture::default()
                },
                closing: false,
                moved_scroller: false,
                hist: [0; BUCKETS],
                worst_us: 0,
                id: self.gestures_made,
                ui_wait: None,
            });
        }
        if let Some(g) = &mut self.gesture {
            let moved = to == WheelTo::Compositor && boundary.moved;
            if !g.moved_scroller && (moved || boundary.scroller.is_some() || boundary.site != 0) {
                g.g.scroller = boundary.scroller;
                g.g.scroller_site = boundary.site;
                g.moved_scroller = moved;
            }
            if to == WheelTo::Ui {
                g.ui_wait = Some(UiWheel::Ungranted);
            }
            g.g.inputs = g.g.inputs.saturating_add(1);
            let moved = delta.0.hypot(delta.1);
            if moved.is_finite() {
                g.g.distance += moved;
            }
        }
        if !boundary.open {
            self.close_gesture();
        }
        seq
    }

    /// The gesture under way takes no more wheels; it ends once the frames
    /// drawn in it are shown.
    pub(crate) fn close_gesture(&mut self) {
        if let Some(g) = &mut self.gesture {
            g.closing = true;
        }
        self.end_gesture_if_shown();
    }

    fn end_gesture_if_shown(&mut self) {
        self.end_gesture(false);
    }

    /// End the closing gesture once nothing of it waits to be shown (a
    /// wheel not drawn yet, a frame drawn and not shown), or immediately when
    /// the latch begins a new gesture (`force`).
    fn end_gesture(&mut self, force: bool) {
        let Some(g) = self.gesture.as_ref().filter(|g| g.closing) else {
            return;
        };
        let waiting = g.ui_wait.is_some()
            || self.wheels.count > 0
            || self.carried.count > 0
            || self.iter_pending().any(|p| p.gesture == Some(g.id) && p.wait_shown);
        if waiting && !force {
            return;
        }
        let mut done = g.g;
        done.latency_p95_us = p95(&g.hist, g.worst_us);
        self.ended = Some(done);
        // GPU timing can keep several already shown presents pending. Match
        // the gesture's final draw before releasing the front of the queue.
        let last = (0..self.len).rev().map(|i| ring(self.head, i)).find(|&at| {
            self.pending
                .get(at)
                .is_some_and(|p| p.gesture == Some(g.id) && p.rec.shown_ns != 0)
        });
        if !force && let Some(p) = last.and_then(|at| self.pending.get_mut(at)) {
            p.ended = Some(done);
        } else {
            self.forced_gesture = Some(done);
        }
        self.gesture = None;
    }

    /// A main frame `grant` was granted: the inputs handed on before it are its.
    pub(crate) fn granted(&mut self, grant: u64) {
        if let Some(g) = &mut self.gesture
            && matches!(g.ui_wait, Some(UiWheel::Ungranted))
        {
            g.ui_wait = Some(UiWheel::Granted(grant));
        }
        let span = std::mem::take(&mut self.open);
        if span.count == 0 {
            return;
        }
        if self.grants.len() == self.grants.capacity() {
            // Beyond this bound at least one input already lacks an arena
            // entry. Release this group and exclude any present that could
            // consume it, including an answer inside a run of lost grants.
            self.members.take(span.chain, span.count);
            let first = self.lost_grants.map_or(grant, |(first, _)| first);
            self.lost_grants = Some((first, grant));
        } else {
            self.grants.push_back((grant, span));
        }
    }

    /// Remove only grants incorporated in this draw, including superseded ones.
    fn pop_grants(&mut self, k: u64) -> Span {
        let mut span = Span::default();
        while let Some((_grant, inputs)) = self.grants.pop_front_if(|(grant, _)| *grant <= k) {
            #[cfg(test)]
            if self.broken && _grant != k {
                self.members.take(inputs.chain, inputs.count);
                continue;
            }
            span.merge(inputs, &mut self.members);
        }
        if let Some((first, last)) = self.lost_grants
            && first <= k
        {
            span.incomplete = true;
            self.lost_grants = (k < last).then(|| (k.saturating_add(1), last));
        }
        span
    }

    pub(crate) fn attempt(&mut self, commit: u64, applied: bool, work: Option<DrawnCounts>) {
        if applied && self.unshown_draw.as_ref().is_none_or(|(owner, _)| *owner != commit) {
            self.unshown_draw = Some((commit, None));
        }
        if let Some((owner, counts)) = &mut self.unshown_draw
            && *owner == commit
            && let Some(work) = work
        {
            counts.get_or_insert_with(DrawnCounts::default).accumulate(work);
        }
    }

    fn showing_counts(&mut self, d: &Draw) -> Option<DrawnCounts> {
        if d.composed {
            self.attempt(d.commit, d.answers.is_some(), d.drawn);
        }
        // Both Presented and Same show this commit. Failed keeps its work
        // for the retry. Subsequent draws have no owner until a new commit.
        if d.outcome == Outcome::Failed || self.unshown_draw.as_ref()?.0 != d.commit {
            return None;
        }
        self.unshown_draw.take()?.1
    }

    /// A frame was drawn.
    pub(crate) fn drawn(&mut self, d: Draw, out: &mut dyn FnMut(&Delivery<'_>)) {
        let mut span = std::mem::take(&mut self.carried);
        if d.composed {
            span.merge(std::mem::take(&mut self.wheels), &mut self.members);
        }
        if let Some(k) = d.answers {
            span.merge(self.pop_grants(k), &mut self.members);
            span.merge(std::mem::take(&mut self.committed_recovery), &mut self.members);
            if let Some(g) = &mut self.gesture
                && matches!(g.ui_wait, Some(UiWheel::Granted(w)) if w <= k)
            {
                g.ui_wait = None;
            }
        }
        let mut flags = 0;
        if d.without_ui {
            flags |= PresentRecord::WITHOUT_UI;
        }
        if d.renewed {
            flags |= PresentRecord::RENEWED;
        }
        if d.outcome == Outcome::Offscreen {
            flags |= PresentRecord::OFFSCREEN;
        }
        let mut rec = PresentRecord {
            present_seq: next_identity(&mut self.present_seq),
            flags,
            commit: d.commit,
            vblank_ns: d.vblank_ns,
            target_ns: d.target_ns,
            drawing_ns: d.drawing_ns,
            submitted_ns: d.submitted_ns,
            ..PresentRecord::default()
        };
        let shows = match d.outcome {
            Outcome::Failed => {
                self.carried = span;
                Span::default()
            }
            Outcome::Presented | Outcome::Same | Outcome::Offscreen => {
                self.last_success = rec.present_seq;
                span
            }
        };
        if shows.count > 0 {
            rec.set_inputs(shows.count);
        }
        let mut p = Pending {
            drawn: self.showing_counts(&d),
            shows,
            rec,
            wait_shown: d.outcome == Outcome::Presented,
            gpu_tag: d.gpu_tag,
            presented_tag: d.presented_tag.filter(|_| d.outcome == Outcome::Presented),
            oldest_ns: (shows.count > 0).then_some(shows.oldest_ns),
            interval_ns: d.interval_ns,
            ended: None,
            gesture: self
                .gesture
                .as_ref()
                .filter(|g| !g.closing || shows.count > 0)
                .map(|g| g.id),
        };
        if matches!(d.outcome, Outcome::Same | Outcome::Offscreen) {
            self.show(&mut p, d.target_ns);
        }
        if self.len >= PENDING {
            // Shown-by or a GPU time never came for PENDING frames: the
            // oldest goes as it is (class 13), counted.
            if let Some(mut old) = self.pending.get(self.head).copied().filter(|p| !p.resolved()) {
                self.forced = self.forced.saturating_add(1);
                old.presented_tag = None;
                if old.wait_shown {
                    old.rec.flags |= PresentRecord::ESTIMATED;
                    let t = old.rec.target_ns;
                    self.show(&mut old, t);
                }
                old.lose_gpu();
                if let Some(slot) = self.pending.get_mut(self.head) {
                    *slot = old;
                }
            }
            self.emit(out);
            if self.len == PENDING {
                // A failed draw could not displace the held gesture present. Its
                // inputs are already carried forward. Count this omitted header.
                out(&Delivery {
                    drawn: None,
                    record: rec,
                    members: None,
                    interval_ns: d.interval_ns,
                    gesture: None,
                });
                return;
            }
        }
        let at = ring(self.head, self.len);
        if let Some(slot) = self.pending.get_mut(at) {
            *slot = p;
            self.len = self.len.saturating_add(1);
        }
        self.end_gesture_if_shown();
        self.emit(out);
    }

    /// Shown-by for `p` at `at_ns`: input-to-shown, and its gesture's frame.
    fn show(&mut self, p: &mut Pending, at_ns: u64) {
        p.wait_shown = false;
        p.rec.shown_ns = at_ns;
        let latency = p.oldest_ns.map(|o| at_ns.saturating_sub(o));
        if let Some(l) = latency {
            p.rec.set_input_to_shown(l);
        }
        if let Some(g) = self.gesture.as_mut().filter(|g| Some(g.id) == p.gesture) {
            g.g.interval_ns = p.interval_ns;
            g.g.frames = g.g.frames.saturating_add(1);
            g.g.missed = g.g.missed.saturating_add(missed(at_ns, p.rec.target_ns, p.interval_ns));
            if let Some(l) = latency {
                let us = l.checked_div(1_000).unwrap_or(0);
                let bucket = usize::try_from(us.checked_div(1_000).unwrap_or(0))
                    .unwrap_or(usize::MAX)
                    .min(BUCKETS.saturating_sub(1));
                if let Some(b) = g.hist.get_mut(bucket) {
                    *b = b.saturating_add(1);
                }
                g.worst_us = g.worst_us.max(us);
            }
        }
    }

    /// The acquire that waited for the last present returned at `at_ns`:
    /// what was presented and waits is shown by then.
    pub(crate) fn shown(&mut self, at_ns: u64, out: &mut dyn FnMut(&Delivery<'_>)) {
        self.resolve_shown(at_ns, None, out);
    }

    /// The thread goes idle with no acquire to come: what waits for
    /// shown-by is shown by `predict(submitted, target)`, flagged estimated.
    pub(crate) fn idle(&mut self, predict: &dyn Fn(u64, u64) -> u64, out: &mut dyn FnMut(&Delivery<'_>)) {
        self.resolve_shown(0, Some(predict), out);
    }

    fn resolve_shown(
        &mut self,
        at_ns: u64,
        predict: Option<&dyn Fn(u64, u64) -> u64>,
        out: &mut dyn FnMut(&Delivery<'_>),
    ) {
        for i in 0..self.len {
            let at = ring(self.head, i);
            let Some(mut p) = self.pending.get(at).copied() else {
                continue;
            };
            if !p.wait_shown || p.presented_tag.is_some() {
                continue;
            }
            let t = match predict {
                Some(f) => {
                    p.rec.flags |= PresentRecord::ESTIMATED;
                    f(p.rec.submitted_ns, p.rec.target_ns)
                }
                None => at_ns.max(p.rec.submitted_ns),
            };
            self.show(&mut p, t);
            if let Some(slot) = self.pending.get_mut(at) {
                *slot = p;
            }
        }
        self.end_gesture_if_shown();
        self.emit(out);
    }

    /// Frame `tag`'s GPU time came back.
    pub(crate) fn gpu(&mut self, tag: u64, ns: u64, out: &mut dyn FnMut(&Delivery<'_>)) {
        for i in 0..self.len {
            let at = ring(self.head, i);
            if let Some(p) = self.pending.get_mut(at)
                && p.gpu_tag == Some(tag)
            {
                p.rec.set_gpu(ns);
                p.gpu_tag = None;
            }
        }
        self.emit(out);
    }

    /// The OS reported when frame `tag` reached the screen: shown-by is
    /// `at_ns`; `None` when it never was (shown-by 0, its inputs go on).
    pub(crate) fn presented(&mut self, tag: u64, at_ns: Option<u64>, out: &mut dyn FnMut(&Delivery<'_>)) {
        for i in 0..self.len {
            let at = ring(self.head, i);
            let Some(mut p) = self.pending.get(at).copied().filter(|p| p.presented_tag == Some(tag)) else {
                continue;
            };
            p.presented_tag = None;
            match at_ns {
                Some(t) => {
                    let submitted = p.rec.submitted_ns;
                    self.show(&mut p, t.max(submitted));
                }
                None => {
                    p.wait_shown = false;
                    self.carried.merge(std::mem::take(&mut p.shows), &mut self.members);
                    p.rec.set_inputs(0);
                }
            }
            if let Some(slot) = self.pending.get_mut(at) {
                *slot = p;
            }
        }
        self.end_gesture_if_shown();
        self.emit(out);
    }

    /// No more reports of reaching the screen will come for what waits: its
    /// shown-by falls back to the next acquire or the vsync's prediction.
    pub(crate) fn presented_gone(&mut self) {
        for p in &mut self.pending {
            p.presented_tag = None;
        }
    }

    /// Whether a record waits for the OS to report it reached the screen.
    pub(crate) fn awaits_presented(&self) -> bool {
        self.iter_pending().any(|p| p.presented_tag.is_some())
    }

    /// Finish telemetry at window close after shown feedback has settled. A
    /// wheel still waiting for a grant cannot acquire a future present.
    pub(crate) fn finish(&mut self, out: &mut dyn FnMut(&Delivery<'_>)) -> Option<Gesture> {
        self.close_gesture();
        self.end_gesture(true);
        self.gpu_gone(out);
        self.forced_gesture.take()
    }

    /// No GPU time will come for what waits (the device went, or the tail
    /// gave up): those records go with none.
    pub(crate) fn gpu_gone(&mut self, out: &mut dyn FnMut(&Delivery<'_>)) {
        for p in &mut self.pending {
            p.lose_gpu();
        }
        self.emit(out);
    }

    /// Whether a record waits for its GPU time.
    pub(crate) fn awaits_gpu(&self) -> bool {
        self.iter_pending().any(|p| p.gpu_tag.is_some())
    }

    /// A gesture that ended since the last call.
    pub(crate) fn take_gesture(&mut self) -> Option<Gesture> {
        self.ended.take()
    }

    /// Records forced out unresolved.
    #[cfg(test)]
    pub(crate) fn forced(&self) -> u64 {
        self.forced
    }

    fn iter_pending(&self) -> impl Iterator<Item = &Pending> {
        (0..self.len).filter_map(|i| self.pending.get(ring(self.head, i)))
    }

    /// Hand on, oldest first, the records resolved at the front.
    pub(super) fn emit(&mut self, out: &mut dyn FnMut(&Delivery<'_>)) {
        while self.len > 0 {
            let Some(p) = self.pending.get(self.head).copied() else {
                break;
            };
            if !p.resolved()
                || (p.rec.present_seq == self.last_success
                    && self.gesture.as_ref().is_some_and(|g| p.gesture == Some(g.id))
                    && p.rec.shown_ns != 0)
            {
                break;
            }
            self.head = ring(self.head, 1);
            self.len = self.len.saturating_sub(1);
            let members = self
                .members
                .take(p.shows.chain, p.shows.count)
                .filter(|_| !p.shows.incomplete);
            out(&Delivery {
                drawn: p.drawn,
                record: p.rec,
                members,
                interval_ns: p.interval_ns,
                gesture: p.ended.or_else(|| self.forced_gesture.take()),
            });
        }
    }
}

/// Exhaustion stops issuing identities until a fresh session/window. Zero
/// cannot enter a delivered record or its membership.
fn next_identity(last: &mut u32) -> u32 {
    let Some(id) = last.checked_add(1) else { return 0 };
    *last = id;
    id
}

/// The 95th percentile of `hist` (1 ms buckets), as its bucket's end in
/// microseconds; the open last bucket gives the worst seen.
fn p95(hist: &[u32; BUCKETS], worst_us: u64) -> u64 {
    let total: u64 = hist.iter().map(|n| u64::from(*n)).sum();
    if total == 0 {
        return 0;
    }
    // The smallest bucket whose cumulative count reaches 95%.
    let want = total.saturating_mul(95).div_ceil(100);
    let mut seen = 0u64;
    for (i, n) in hist.iter().enumerate() {
        seen = seen.saturating_add(u64::from(*n));
        if seen >= want {
            let end = i.saturating_add(1);
            if end == BUCKETS {
                return worst_us;
            }
            let end_us = u64::try_from(end).unwrap_or(u64::MAX).saturating_mul(1_000);
            return end_us.min(worst_us.max(1));
        }
    }
    worst_us
}

/// The slot `by` after `head` in the pending ring.
fn ring(head: usize, by: usize) -> usize {
    head.saturating_add(by).checked_rem(PENDING).unwrap_or(0)
}

/// The vblanks missed by a frame aimed at `target_ns` and shown at
/// `shown_ns`: late by more than half an interval counts, to the nearest.
pub(crate) fn missed(shown_ns: u64, target_ns: u64, interval_ns: u64) -> u32 {
    let late = shown_ns.saturating_sub(target_ns);
    let half = interval_ns.checked_div(2).unwrap_or(0);
    if interval_ns == 0 || late <= half {
        return 0;
    }
    let n = late.saturating_add(half).checked_div(interval_ns).unwrap_or(0);
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Present records the channel holds (§4.3): four seconds at 120 Hz of
/// compositor-only frames with no UI frame to wake the consumer.
pub(crate) const PRESENT_SLOTS: usize = 512;
/// Present records waiting that wake the consumer from the render thread.
const PRESENT_WAKE: usize = PRESENT_SLOTS / 2;

/// The consumer receives a header only after all its members are queued.
type Header = (PresentRecord, usize, u64, Option<Gesture>, Option<DrawnCounts>);

/// What both sides of a present channel count.
#[derive(Debug, Default)]
struct PresentCounts {
    closed: AtomicBool,
    /// Dropped: the channel full, or the consumer gone.
    dropped: AtomicU64,
    gpu_lost: AtomicU64,
    /// Sent and not yet drained.
    pending: AtomicUsize,
    members: AtomicUsize,
}

/// A present channel with its slots made whole here (a bounded channel holds
/// them from the start, so the render thread's send allocates nothing);
/// `wake` wakes the consumer.
pub(crate) fn present_channel(wake: Arc<dyn Fn(bool) + Send + Sync>) -> (PresentSink, PresentFeed) {
    let (tx, rx) = std::sync::mpsc::sync_channel(PRESENT_SLOTS);
    let (gesture_tx, gesture_rx) = std::sync::mpsc::sync_channel(1);
    let (members_tx, members_rx) = std::sync::mpsc::sync_channel(members::CAPACITY);
    let counts = Arc::new(PresentCounts::default());
    (
        PresentSink {
            tx,
            members_tx,
            gesture_tx,
            counts: Arc::clone(&counts),
            wake,
        },
        PresentFeed {
            rx,
            members_rx,
            gesture_rx,
            counts,
            scratch: Vec::with_capacity(members::CAPACITY),
        },
    )
}

/// The render thread's side of a present channel: never blocking, never
/// allocating.
pub(crate) struct PresentSink {
    gesture_tx: SyncSender<Gesture>,
    tx: SyncSender<Header>,
    members_tx: SyncSender<PresentInput>,
    counts: Arc<PresentCounts>,
    wake: Arc<dyn Fn(bool) + Send + Sync>,
}

impl Drop for PresentSink {
    fn drop(&mut self) {
        self.counts.closed.store(true, Ordering::SeqCst);
        (self.wake)(true);
    }
}

impl std::fmt::Debug for PresentSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PresentSink")
            .field("counts", &*self.counts)
            .finish_non_exhaustive()
    }
}

impl PresentSink {
    pub(crate) fn final_gesture(&self, g: Gesture) {
        if self.gesture_tx.try_send(g).is_err() {
            self.counts.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Hand on `record`; when the channel is full or the consumer gone it
    /// is dropped and counted (class 3: never blocks). Wakes the consumer
    /// once half the channel waits (compositor-only frames come with no UI
    /// frame to wake it).
    pub(crate) fn send(&mut self, delivery: &Delivery<'_>) {
        if delivery.record.flags & PresentRecord::GPU_LOST != 0 {
            self.counts.gpu_lost.fetch_add(1, Ordering::Relaxed);
        }
        let Some(members) = delivery.members.filter(|_| delivery.record.present_seq != 0) else {
            self.counts.dropped.fetch_add(1, Ordering::Relaxed);
            return;
        };
        // This render thread is the sole writer. The reader releases capacity
        // only after removing a complete group, so it can only improve this fit.
        let queued = self.counts.members.load(Ordering::Acquire);
        if self.counts.pending.load(Ordering::Acquire) >= PRESENT_SLOTS
            || members.len() > members::CAPACITY.saturating_sub(queued)
        {
            self.counts.dropped.fetch_add(1, Ordering::Relaxed);
            return;
        }
        for member in members {
            if self.members_tx.try_send(*member).is_err() {
                // Capacity was checked above, so the reader has disconnected.
                self.counts.dropped.fetch_add(1, Ordering::Relaxed);
                return;
            }
        }
        let before = self.counts.members.fetch_add(members.len(), Ordering::AcqRel);
        let pending = self.counts.pending.fetch_add(1, Ordering::AcqRel).saturating_add(1);
        if self
            .tx
            .try_send((
                delivery.record,
                members.len(),
                delivery.interval_ns,
                delivery.gesture,
                delivery.drawn,
            ))
            .is_err()
        {
            self.counts.pending.fetch_sub(1, Ordering::AcqRel);
            self.counts.members.fetch_sub(members.len(), Ordering::AcqRel);
            self.counts.dropped.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let half = members::CAPACITY / 2;
        if pending == PRESENT_WAKE || (before < half && before.saturating_add(members.len()) >= half) {
            (self.wake)(false);
        }
    }
}

/// The consumer's side of a present channel.
#[derive(Debug)]
pub(crate) struct PresentFeed {
    gesture_rx: Receiver<Gesture>,
    rx: Receiver<Header>,
    members_rx: Receiver<PresentInput>,
    scratch: Vec<PresentInput>,
    counts: Arc<PresentCounts>,
}

pub(crate) type PresentVisitor<'a> = dyn FnMut(&[u8], &Shows<'_>) + 'a;

impl PresentFeed {
    pub(crate) fn gestures(&mut self, f: &mut dyn FnMut(&Gesture)) {
        for g in self.gesture_rx.try_iter() {
            f(&g);
        }
    }

    pub(crate) fn closed(&self) -> bool {
        self.counts.closed.load(Ordering::SeqCst)
    }
    /// Call `f` with each record sent since the last call, oldest first;
    /// how many.
    pub(crate) fn drain(&mut self, f: &mut PresentVisitor<'_>) -> usize {
        let mut n = 0usize;
        while let Ok((record, len, interval_ns, gesture, drawn)) = self.rx.try_recv() {
            self.scratch.clear();
            self.scratch.extend(self.members_rx.try_iter().take(len));
            self.counts.members.fetch_sub(len, Ordering::AcqRel);
            self.counts.pending.fetch_sub(1, Ordering::AcqRel);
            let mut bytes = [0; PRESENT_RECORD_BYTES];
            record.encode(&mut bytes);
            f(
                &bytes,
                &Shows {
                    drawn,
                    members: &self.scratch,
                    interval_ns,
                    gesture,
                },
            );
            n = n.saturating_add(1);
        }
        n
    }

    pub(crate) fn gpu_times_lost(&self) -> u64 {
        self.counts.gpu_lost.load(Ordering::Relaxed)
    }

    /// Records dropped.
    pub(crate) fn dropped(&self) -> u64 {
        self.counts.dropped.load(Ordering::Relaxed)
    }
}

crate::engine::engine_local! {
    /// Route an attached pool to the render thread serving this UI thread.
    [Shared("a weak handle to this window's render thread for live diagnostics")]
    static SERVED: std::cell::RefCell<RenderLink> = std::cell::RefCell::new(Weak::new());
}

type RenderLink = Weak<std::sync::mpsc::Sender<super::thread::ToRender>>;

/// Register the render channel before the UI constructs the app or attaches a pool.
pub(crate) fn serve(link: RenderLink) {
    SERVED
        .try_with_arena(|s| {
            if let Ok(mut s) = s.try_borrow_mut() {
                *s = link;
            }
        })
        .ok();
}

/// Transfer the pool's producer in order with the window's other render messages.
pub(crate) fn attach(sink: PresentSink) {
    if let Some(tx) = SERVED.try_with_arena(|s| s.try_borrow().ok()?.upgrade()).ok().flatten() {
        tx.send(super::thread::ToRender::Presents(sink)).ok();
    }
}

#[cfg(test)]
mod tests;
