//! FIELD-ATTR (ADR-0051 §3.2–§3.4): the layout ops a pass runs, each with
//! the site it ran at, the cause that reached it and its outcome.
//!
//! A layout run happens on the thread that lays its node out: the UI
//! thread, or a layout pool thread a job went to. So the engine does not
//! charge the UI thread's profile as it runs; it records each op here, on
//! its own thread, with its self time (its time less the ops it ran
//! inside), and the UI thread charges what was recorded once the pass is
//! done ([`take`]). A pool thread's ops travel back with its job's result
//! ([`super::parallel`]), and the time the UI thread waited on the pool is
//! not charged to the run that waited ([`waited`]).
//!
//! **Why.** A node's own mark ([`super::Node::mark_cause`], made while the
//! tree is patched this pass) names its runs; a node with none inherits
//! the cause of the run that asked it (a parent laying its children out),
//! so every op names the invalidation at the root of its chain (§3.2). A
//! mark is valid for the pass it was made in only: one no run took is
//! never read by a later pass (class 37).
//!
//! Off (the profile off, or a tree that never [`begin`]s), an op reads no
//! clock and records nothing.

use std::cell::{Cell, RefCell};

use crate::profile::site::Site;
use crate::profile::{Cause, Op};

/// One op a pass ran, as the profile charges it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ran {
    pub(crate) site: Site,
    pub(crate) cause: Cause,
    pub(crate) op: Op,
    pub(crate) phase: crate::profile::Phase,
    /// Its result equalled what it replaced (§3.3): waste.
    pub(crate) unchanged: bool,
    pub(crate) flags: u16,
    /// Its self time in native clock ticks, including on a layout worker.
    pub(crate) ticks: u64,
}

/// What a pass hands a pool thread: whether to record, the pass, the
/// site and cause its jobs inherit, and the clock its ops are timed on.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Carry {
    epoch: u32,
    flags: u16,
    on: bool,
    pass: u32,
    site: Site,
    cause: Cause,
    /// The pass's span clock (`None`: the real one).
    clock: Option<fn() -> u64>,
}

/// The ops the UI thread keeps before it charges them: past these, it
/// charges what it holds mid-pass, so recording never grows the buffer.
const KEPT: usize = 1_024;

/// The current window's recording, or a worker's recording for its assigned job.
pub(crate) struct Attr {
    epoch: Cell<u32>,
    flags: Cell<u16>,
    on: Cell<bool>,
    phase: Cell<crate::profile::Phase>,
    /// The UI thread's own (it charges the profile); a pool thread's not.
    home: Cell<bool>,
    pass: Cell<u32>,
    /// The site and cause of the op in progress: what an op it runs inherits.
    site: Cell<Site>,
    cause: Cell<Cause>,
    shape_key: Cell<Option<u64>>,
    /// Time of the ops closed so far, whose parent subtracts it.
    below: Cell<u64>,
    parked_at: Option<u64>,
    ran: RefCell<Vec<Ran>>,
    /// The clock ops are timed on: the UI thread's span clock, carried to
    /// a pool thread with its job, so a record's every time reads one clock
    /// (issue 925).
    clock: Cell<fn() -> u64>,
}

impl Attr {
    /// Suspend any layout op whose binding entered another window. On return,
    /// exclude that window's time just as a caller excludes a worker wait.
    /// Each side's stamps read its own recording's clock, so a park and its
    /// resume are one clock's ticks even when the two recordings began on
    /// different clocks (review N2).
    pub(crate) fn swap_window(&mut self, slot: &mut Self) {
        self.parked_at = self.on.get().then(|| self.clock.get()());
        if let Some(start) = slot.parked_at.take() {
            let now = slot.clock.get()();
            slot.below
                .set(slot.below.get().saturating_add(now.saturating_sub(start)));
        }
        std::mem::swap(self, slot);
    }

    pub(crate) fn new() -> Self {
        Self {
            epoch: Cell::new(0),
            flags: Cell::new(0),
            on: Cell::new(false),
            phase: Cell::new(crate::profile::Phase::Layout),
            home: Cell::new(false),
            pass: Cell::new(0),
            site: Cell::new(Site::ROOT),
            cause: Cell::new(Cause::UNKNOWN),
            shape_key: Cell::new(None),
            below: Cell::new(0),
            parked_at: None,
            ran: RefCell::new(Vec::with_capacity(KEPT)),
            clock: Cell::new(crate::clock::ticks),
        }
    }
}

// Worker jobs borrow their thread's slot. UI work borrows the current window's
// slot; the borrow covers bookkeeping only and ends before running user code.
macro_rules! recording {
    (|$a:ident| $body:expr) => {
        crate::profile::wire::FIELD
            .try_with_arena(|f| f.recording.try_borrow().map(|$a| $body).map_err(|_| ()))
            .map_err(|_| ())
            .and_then(|value| value)
    };
}

/// Whether a pass keeps its jobs on this thread because its span clock is
/// a test's script (`gui::profile::set_span_clock`, testing only): pool
/// threads would read the script in work-stealing order and shape with
/// caches of their own, so the records would not be the workload's alone
/// (issue 925). Never true in a build without the `testing` feature.
pub(crate) fn scripted() -> bool {
    crate::profile::wire::span_clock_scripted()
}

/// Now on the recording's clock ([`Attr::clock`]).
fn now() -> u64 {
    recording!(|a| a.clock.get()).unwrap_or(crate::clock::ticks)()
}

/// A tree's pass begins on the UI thread: from here, until the next, its
/// marks and ops are this pass's; `cause` is what an op with no mark and
/// no asker runs for (a resize; else unknown). Returns the pass.
pub(crate) fn begin(cause: Cause) -> u32 {
    let on = crate::profile::wire::is_on();
    recording!(|a| {
        let pass = a.pass.get().wrapping_add(1);
        a.pass.set(pass);
        a.epoch.set(crate::profile::wire::row_epoch());
        a.flags.set(0);
        a.on.set(on);
        a.home.set(true);
        a.site.set(Site::ROOT);
        a.cause.set(cause);
        a.shape_key.set(None);
        a.phase.set(crate::profile::Phase::Layout);
        a.below.set(0);
        a.clock.set(crate::profile::wire::span_clock());
        pass
    })
    .unwrap_or(0)
}

/// What an op of this pass with no mark and no asker runs for, once the
/// pass knows (a resize).
pub(crate) fn base(cause: Cause) {
    recording!(|a| a.cause.set(cause)).ok();
}

/// The cause of the op in progress, else the pass's base.
pub(crate) fn cause_now() -> Cause {
    recording!(|a| a.cause.get()).unwrap_or_default()
}

/// The pass this thread's ops are recorded for (a pool thread's: the one
/// carried to it).
pub(crate) fn pass() -> u32 {
    recording!(|a| a.pass.get()).unwrap_or(0)
}

/// Whether ops are recorded here now.
pub(crate) fn on() -> bool {
    recording!(|a| a.on.get()).unwrap_or(false)
}

/// What a job sent to the pool now carries.
pub(crate) fn carry() -> Carry {
    recording!(|a| Carry {
        epoch: a.epoch.get(),
        flags: a.flags.get(),
        on: a.on.get(),
        pass: a.pass.get(),
        site: a.site.get(),
        cause: a.cause.get(),
        clock: Some(a.clock.get()),
    })
    .unwrap_or_default()
}

/// A pool thread takes up `carry` for the jobs it runs now.
pub(crate) fn adopt(carry: Carry) {
    recording!(|a| {
        a.on.set(carry.on);
        a.epoch.set(carry.epoch);
        a.flags.set(carry.flags);
        a.home.set(false);
        a.pass.set(carry.pass);
        a.site.set(carry.site);
        a.cause.set(carry.cause);
        a.below.set(0);
        a.clock.set(carry.clock.unwrap_or(crate::clock::ticks));
    })
    .ok();
}

/// A pool thread's ops so far, taken (they travel back with its job).
pub(crate) fn take_foreign() -> Vec<Ran> {
    recording!(|a| {
        a.on.set(false);
        a.ran
            .try_borrow_mut()
            .map(|mut r| std::mem::take(&mut *r))
            .unwrap_or_default()
    })
    .unwrap_or_default()
}

/// The time the UI thread waited on the pool since `since` ([`clock`]): the
/// pool threads' ops are timed there, so the run that waited is not
/// charged it as its own.
pub(crate) fn waited(since: Option<u64>) {
    let Some(since) = since else { return };
    let took = now().saturating_sub(since);
    recording!(|a| a.below.set(a.below.get().saturating_add(took))).ok();
}

/// The clock, when ops are recorded here (none read otherwise, D300).
pub(crate) fn clock() -> Option<u64> {
    on().then(now)
}

/// Ops recorded on the pool, handed back to the UI thread: charged now.
pub(crate) fn absorb(ran: &[Ran]) {
    if !ran.is_empty() {
        crate::profile::wire::charge_ran(ran);
    }
}

/// Charge what the UI thread recorded (the pass's end, or a full buffer).
pub(crate) fn take() {
    recording!(|a| {
        if let Ok(mut ran) = a.ran.try_borrow_mut()
            && !ran.is_empty()
        {
            crate::profile::wire::charge_ran(&ran);
            ran.clear();
        }
    })
    .ok();
}

/// Finish recording even if the caller leaves early or unwinds. Shapes
/// requested outside this window's layout and paint do not enter its tally.
pub(crate) struct Finish;

impl Drop for Finish {
    fn drop(&mut self) {
        take();
        recording!(|a| a.on.set(false)).ok();
    }
}

/// An op in progress: recorded when it drops (a panic's unwind included,
/// as changed), with the site and cause it entered with put back.
#[must_use = "the op is recorded when the guard drops"]
pub(crate) struct Open {
    /// `None` while off.
    at: Option<At>,
    op: Op,
    unchanged: bool,
}

#[derive(Clone, Copy)]
struct At {
    start: u64,
    below: u64,
    prev_site: Site,
    prev_cause: Cause,
    prev_shape: Option<u64>,
    prev_phase: crate::profile::Phase,
    prev_flags: u16,
}

impl Open {
    pub(crate) fn resume_shape(&self, key: Option<u64>) {
        if self.active() {
            recording!(|a| a.shape_key.set(key)).ok();
        }
    }

    pub(crate) fn shape_key(&self) -> Option<u64> {
        recording!(|a| a.shape_key.get()).ok().flatten()
    }
    /// Its result equalled what it replaced.
    pub(crate) fn unchanged(&mut self, unchanged: bool) {
        self.unchanged = unchanged;
    }

    pub(crate) fn active(&self) -> bool {
        self.at.is_some()
    }
}

/// Open op `op` at `site` for `own`, the node's mark, if it was made in
/// pass `own_pass` (this one); else for the cause of the op in progress.
pub(crate) fn open(op: Op, site: Site, own: Cause, own_pass: u32) -> Open {
    open_row(op, site, own, own_pass, RowStamp::default())
}

/// Zero outside a row, otherwise the window recording epoch at node creation plus one.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct RowStamp(u32);

// Profiling metadata is invisible to frame equivalence.
impl PartialEq for RowStamp {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl RowStamp {
    pub(crate) fn new() -> Self {
        Self(crate::profile::wire::row_epoch().wrapping_add(1).max(1))
    }
    pub(crate) fn is_row(self) -> bool {
        self.0 != 0
    }
    pub(crate) fn flags(self, epoch: u32) -> u16 {
        if self.0 == 0 {
            0
        } else if self.0 == epoch.wrapping_add(1).max(1) {
            crate::profile::ENTERING
        } else {
            crate::profile::RESIDENT
        }
    }
}

pub(crate) fn open_row(op: Op, site: Site, own: Cause, own_pass: u32, row: RowStamp) -> Open {
    let at = recording!(|a| {
        if !a.on.get() {
            return None;
        }
        let cause = if own == Cause::UNKNOWN || own_pass != a.pass.get() {
            a.cause.get()
        } else {
            own
        };
        Some(At {
            prev_flags: a.flags.replace(if op == Op::Shape {
                a.flags.get()
            } else {
                row.flags(a.epoch.get())
            }),
            prev_phase: a.phase.replace(match op {
                Op::Record => crate::profile::Phase::Paint,
                Op::LayoutRun => crate::profile::Phase::Layout,
                _ => a.phase.get(),
            }),
            start: now(),
            below: a.below.get(),
            prev_site: a.site.replace(site),
            prev_cause: a.cause.replace(cause),
            prev_shape: a.shape_key.replace(None),
        })
    })
    .ok()
    .flatten();
    Open {
        at,
        op,
        unchanged: false,
    }
}

/// Open op `op` where the op in progress is, for its cause (a shape inside
/// a leaf's measure).
pub(crate) fn open_here(op: Op) -> Open {
    let site = recording!(|a| a.site.get()).unwrap_or_default();
    open(op, site, Cause::UNKNOWN, 0)
}

/// A cache hit also sets the key this node last used.
pub(crate) fn shape(key: u64) -> bool {
    recording!(|a| a.on.get() && a.shape_key.replace(Some(key)) == Some(key)).unwrap_or(false)
}

/// Placement can request a shape without a layout cache miss.
pub(crate) struct Placing(Option<(Site, Cause, Option<u64>, u16)>);

impl Placing {
    pub(crate) fn enter(site: Site, cause: Cause, key: Option<u64>, row: RowStamp) -> Self {
        Self(
            recording!(|a| {
                a.on.get().then(|| {
                    (
                        a.site.replace(site),
                        a.cause.replace(cause),
                        a.shape_key.replace(key),
                        a.flags.replace(row.flags(a.epoch.get())),
                    )
                })
            })
            .ok()
            .flatten(),
        )
    }

    pub(crate) fn finish(&self, key: &mut Option<u64>) {
        if self.0.is_some() {
            *key = recording!(|a| a.shape_key.get()).unwrap_or(*key);
        }
    }
}

impl Drop for Placing {
    fn drop(&mut self) {
        if let Some((site, cause, key, flags)) = self.0 {
            recording!(|a| {
                a.site.set(site);
                a.cause.set(cause);
                a.shape_key.set(key);
                a.flags.set(flags);
            })
            .ok();
        }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let Some(at) = self.at else { return };
        let end = now();
        let (op, unchanged) = (self.op, self.unchanged);
        let full = recording!(|a| {
            a.shape_key.set(at.prev_shape);
            let took = end.saturating_sub(at.start);
            let inside = a.below.get().saturating_sub(at.below);
            a.below.set(at.below.saturating_add(took));
            let ran = Ran {
                flags: a.flags.replace(at.prev_flags),
                phase: a.phase.replace(at.prev_phase),
                site: a.site.replace(at.prev_site),
                cause: a.cause.replace(at.prev_cause),
                op,
                unchanged,
                ticks: took.saturating_sub(inside),
            };
            let Ok(mut buf) = a.ran.try_borrow_mut() else {
                return false;
            };
            buf.push(ran);
            a.home.get() && buf.len() >= KEPT
        })
        .unwrap_or(false);
        if full {
            take();
        }
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use crate::element::{Element, IntoElement, div, text};
    use crate::layout::{LayoutTree, Schedule, UiState};
    use crate::motion::Motion;
    use crate::prelude::*;
    use crate::text::TextSystem;

    /// A column of 400 grid rows, four text cells each: a tree the pool takes.
    fn rows() -> Element {
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(900.0)
            .children((0..400).map(|i| {
                div()
                    .display(Display::Grid)
                    .grid_columns(Tracks::repeat(4, Track::Fr(1.0)))
                    .children((0..4).map(move |c| text(format!("cell {i}.{c}"))))
            }))
            .into_element()
    }

    /// Whether a parallel pass of [`rows`] handed the pool its jobs.
    fn handed() -> bool {
        let before = super::super::handed();
        let mut tree = LayoutTree::with_schedule(Schedule {
            parallel: true,
            reverse: false,
        });
        tree.layout(
            &rows(),
            1000.0,
            800.0,
            &UiState::default(),
            &mut Motion::default(),
            &mut TextSystem::new(),
        );
        assert!(tree.stats().jobs > 0, "the tree is one the pool takes");
        super::super::handed() > before
    }

    fn script() -> u64 {
        7
    }

    /// The thread's span clock is `script` until dropped, also when the
    /// test panics (review N1).
    struct Scripted;

    impl Scripted {
        fn install() -> Self {
            crate::profile::wire::set_span_clock(Some(script));
            Self
        }
    }

    impl Drop for Scripted {
        fn drop(&mut self) {
            crate::profile::wire::set_span_clock(None);
        }
    }

    /// Issue 925: a pass keeps its work on its own thread only while its
    /// span clock is a test's script. On the real clock, before and after,
    /// the live path hands the pool its jobs as ever.
    #[test]
    fn a_pass_leaves_the_pool_only_while_its_clock_is_scripted() {
        if super::super::pool().current_num_threads() < 2 {
            return;
        }
        assert!(handed(), "on the real clock the pool takes the tree");
        let clock = Scripted::install();
        let scripted = handed();
        drop(clock);
        assert!(!scripted, "on a scripted clock the pass runs here");
        assert!(handed(), "on the real clock again the pool takes it again");
    }

    fn at_10() -> u64 {
        10
    }

    fn at_15() -> u64 {
        15
    }

    fn at_1000() -> u64 {
        1000
    }

    /// Review N2: a window's recording parked on its clock is resumed on
    /// that clock, not on the clock of the recording it is swapped with.
    #[test]
    fn a_parked_recording_resumes_on_its_own_clock() {
        let mut parked = super::Attr::new();
        parked.on.set(true);
        parked.clock.set(at_10);
        let mut other = super::Attr::new();
        other.clock.set(at_1000);
        // `parked` leaves (stamped 10 on its clock), `other` goes live.
        parked.swap_window(&mut other);
        parked.clock.set(at_1000);
        other.clock.set(at_15);
        // `other` (the parked recording) comes back at 15 on its clock.
        parked.swap_window(&mut other);
        assert_eq!(parked.below.get(), 5, "5 ticks parked, on one clock");
    }
}
