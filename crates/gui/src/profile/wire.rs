//! FIELD-WIRE (ADR-0051 §3, §4): the UI thread's profile and the hooks the
//! engine's counting sites call.
//!
//! One [`Field`] per thread, a `[Fresh]` engine piece: a cold frame or a
//! check gets an empty one of its own, dropped with it, so what a check
//! runs (setups, bindings) is never charged to the live frame (class 12).
//!
//! **Where.** What runs now runs at a [`Site`] ([`Field::site`]): a
//! component's setup at its instance's site, an effect or a render at the
//! site its node was made at (the reactive runtime stamps every node with
//! the site current when it is made). An op is charged where it ran.
//!
//! **Why.** A write takes the cause of what runs now when that is itself
//! caused (an effect woken by `Signal(a)` that writes `b` passes `Signal(a)`
//! on): propagated work names the write at the root of its chain. Code that
//! is a root (a handler, a timer, mail, code outside any op) runs with an
//! unknown cause, and its write is `Signal(its name)`. The runtime marks
//! each node a write wakes with that cause, the first mark winning until
//! the node runs (§3.2).
//!
//! Every hook does nothing while profiling is off ([`super::enable`]), and
//! nothing once the thread's state is gone (a thread ending).

use std::cell::{Cell, RefCell};
use std::panic::Location;

use super::pool::Out;
use super::record::{BlockScratch, COUNTS, Count, FrameRecord, UI_TIMES, UiTime};
use super::site::{Name, NameId, Names, Page, PageName, Pages, Site, Sites};
use super::span::{Boundary, Held, Profiler, Token};
use super::{Cause, CauseKind, InputKind, Key, Op, Phase};

/// The distinct signals a frame's write table keeps apart; past them,
/// writes are counted under `<other>` (class 13).
const WRITE_SLOTS: usize = 64;

/// What a window's UI time is charged to (D334 D2): the outermost of its
/// open inputs and deliveries, else the rest of its turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Cat {
    /// Neither: the rest of the turn ([`resolve`] gives it a category).
    #[default]
    Other,
    /// An input routed ([`input`]).
    Input,
    /// A timer run or a mail answer ([`timer`], [`mail`]).
    Mail,
}

impl Cat {
    fn index(self) -> usize {
        match self {
            Self::Other => 0,
            Self::Input => 1,
            Self::Mail => 2,
        }
    }

    /// Its bit in [`Acc::turn_cats`].
    fn bit(self) -> u8 {
        match self {
            Self::Other => 1,
            Self::Input => 2,
            Self::Mail => 4,
        }
    }
}

/// What a frame gathers besides its tally, reset at its end.
#[derive(Debug)]
struct Acc {
    writes: u64,
    inputs: u32,
    first_input_seq: u32,
    seqs: [u32; super::pool::HANDLED_MAX],
    cause_bits: u16,
    /// Inputs routed, for the next record (self time: what they run is
    /// theirs, a timer they drain included, D334 D2).
    input_ns: u64,
    /// Timers run and mail answered, for the next record (D334).
    timers_mail_ns: u64,
    /// The window's live time in the turn under way, by [`Cat`]: each
    /// nanosecond once, in the window whose code ran (D2), until the turn
    /// ends ([`turn_end`]).
    turn_ns: [u64; 3],
    /// The categories opened in the turn under way (bit [`Cat::index`]):
    /// what its handlers were, however short they ran.
    turn_cats: u8,
    /// How many of `inputs`, the last ones, the turn under way routed.
    turn_inputs: u32,
    /// What its time is charged to now.
    cat: Cat,
    /// A frame is due and not drawn yet (D1): set where what the window
    /// shows changed ([`frame_requested_in`]), until a frame is drawn.
    pending: bool,
    /// A frame was drawn in the turn under way: the turn's rest is that
    /// frame's, never the next record's.
    drew: bool,
    /// The number of the window's last record: the next is numbered after
    /// it (D4). Kept across the reset.
    last_frame: u64,
    /// When the first invalidation since the last frame was made.
    first_mark_ns: Option<u64>,
    /// Writes per signal name, in first-write order.
    top: [(NameId, u32); WRITE_SLOTS],
    top_len: usize,
}

impl Default for Acc {
    fn default() -> Self {
        Self {
            writes: 0,
            inputs: 0,
            first_input_seq: 0,
            seqs: [0; super::pool::HANDLED_MAX],
            cause_bits: 0,
            input_ns: 0,
            timers_mail_ns: 0,
            turn_ns: [0; 3],
            turn_cats: 0,
            turn_inputs: 0,
            cat: Cat::Other,
            pending: false,
            drew: false,
            last_frame: 0,
            first_mark_ns: None,
            top: [(NameId::OTHER, 0); WRITE_SLOTS],
            top_len: 0,
        }
    }
}

impl Acc {
    fn handled(&self) -> super::Handled<'_> {
        let count = usize::try_from(self.inputs).unwrap_or(usize::MAX);
        super::Handled::new(self.seqs.get(..count).unwrap_or(&self.seqs), count > self.seqs.len())
    }

    fn wrote(&mut self, name: NameId) {
        self.writes = self.writes.saturating_add(1);
        self.named(name, 1);
    }

    /// Fold `other` (the thread's own gathering, no window's) into this one.
    fn absorb(&mut self, other: &Self) {
        self.writes = self.writes.saturating_add(other.writes);
        for &(name, n) in other.top() {
            self.named(name, n);
        }
        if self.inputs == 0 {
            self.first_input_seq = other.first_input_seq;
        }
        if let Some(space) = self.seqs.get_mut(usize::try_from(self.inputs).unwrap_or(usize::MAX)..) {
            for (slot, seq) in space.iter_mut().zip(other.handled().seqs) {
                *slot = *seq;
            }
        }
        self.inputs = self.inputs.saturating_add(other.inputs);
        self.cause_bits |= other.cause_bits;
        self.input_ns = self.input_ns.saturating_add(other.input_ns);
        self.timers_mail_ns = self.timers_mail_ns.saturating_add(other.timers_mail_ns);
        self.first_mark_ns = match (self.first_mark_ns, other.first_mark_ns) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
    }

    /// Whether it gathered nothing.
    fn is_empty(&self) -> bool {
        self.writes == 0
            && self.inputs == 0
            && self.cause_bits == 0
            && self.first_mark_ns.is_none()
            && self.input_ns == 0
            && self.timers_mail_ns == 0
    }

    /// Empty it for the next record, which follows record `last_frame`.
    /// A category open now stays open: its guard closes it.
    fn restart(&mut self, last_frame: u64) {
        let cat = self.cat;
        *self = Self::default();
        self.cat = cat;
        self.last_frame = last_frame;
    }

    /// `ns` of the window's time passed in its category now: to the
    /// record's input or timers and mail, and to the turn's ledger while a
    /// turn runs (D2).
    fn charge(&mut self, ns: u64, in_turn: bool) {
        match self.cat {
            Cat::Input => self.input_ns = self.input_ns.saturating_add(ns),
            Cat::Mail => self.timers_mail_ns = self.timers_mail_ns.saturating_add(ns),
            Cat::Other => {}
        }
        if in_turn && let Some(t) = self.turn_ns.get_mut(self.cat.index()) {
            *t = t.saturating_add(ns);
        }
    }

    /// Count `by` writes of `name` in the write table.
    fn named(&mut self, name: NameId, by: u32) {
        let len = self.top_len.min(WRITE_SLOTS);
        if let Some(slot) = self
            .top
            .get_mut(..len)
            .and_then(|t| t.iter_mut().find(|(n, _)| *n == name))
        {
            slot.1 = slot.1.saturating_add(by);
            return;
        }
        // A new name: its own slot while one is left, else `<other>`'s.
        let name = if len < WRITE_SLOTS.saturating_sub(1) {
            name
        } else {
            NameId::OTHER
        };
        if name == NameId::OTHER
            && let Some(slot) = self
                .top
                .get_mut(..len)
                .and_then(|t| t.iter_mut().find(|(n, _)| *n == NameId::OTHER))
        {
            slot.1 = slot.1.saturating_add(by);
            return;
        }
        if let Some(slot) = self.top.get_mut(len) {
            *slot = (name, by);
            self.top_len = len.saturating_add(1);
        }
    }

    fn top(&self) -> &[(NameId, u32)] {
        self.top.get(..self.top_len.min(WRITE_SLOTS)).unwrap_or(&[])
    }
}

/// One automatic page claim (D315, ADR-0051 §3.6).
#[derive(Clone, Copy, Debug)]
struct Claim {
    /// The thread's claim count when it was made: an earlier claim's is less.
    id: u32,
    /// The reactive owner depth of the scope that claimed, from the root.
    depth: u32,
    /// What it names: [`Page::NONE`] until it is named, and once cleared.
    label: Page,
}

/// A window's pages (D315): the explicit page the app set, the automatic
/// claims its live scopes hold, and the page its records carry, made again
/// at each change, so a frame reads one cell.
#[derive(Debug, Default)]
struct PageSlots {
    explicit: Option<Page>,
    claims: Vec<Claim>,
    shown: Page,
}

impl PageSlots {
    /// The page shown: the explicit one until it is cleared; else the claim
    /// nearest the root, the earliest among equals, its label even when
    /// that is none (an inner claim never shows through an outer one).
    fn recompute(&mut self) {
        self.shown = match self.explicit {
            Some(page) => page,
            None => self
                .claims
                .iter()
                .min_by_key(|c| (c.depth, c.id))
                .map_or(Page::NONE, |c| c.label),
        };
    }

    fn reset(&mut self) {
        self.explicit = None;
        self.claims.clear();
        self.shown = Page::NONE;
    }
}

/// What a window that is not the current one gathered so far: its tally
/// and its [`Acc`], set aside until its code runs again (class 16), and
/// its pages (D315).
struct Parked {
    detectors: Box<WindowDetectors>,
    recording: crate::layout::engine::attr::Attr,
    binding: Option<(Site, Cause)>,
    /// Its window's salt (`focus::window_id`; 0, no window's turn).
    salt: u64,
    held: Held,
    acc: Box<Acc>,
    pages: PageSlots,
    seq: u32,
    input: Option<Cause>,
    handler: bool,
    site: Site,
    row_flags: u16,
    cause: Cause,
    last_body: Cause,
    /// Its number in the attached session; 0 before its first record
    /// there ([`Field::window_number`]).
    number: u16,
}

/// A thread's profile: the profiler (tally and span stack), the
/// interners, what runs now, the frame's gathering and, once attached, the
/// pool its records go to. Allocated in full at its first touch.
///
/// **Whose.** What is gathered for a record (its writes, causes, inputs,
/// tally) is the window's whose turn did it, not the thread's: the live
/// tally and [`Acc`] are those of [`Field::window`], the window whose code
/// runs now, and each other window's are [`Parked`] until a turn enters it
/// again ([`window`], as `focus`'s window stack moves). So a window's
/// frame never takes what another window's turn wrote. What runs in no
/// window's turn (the thread's own, salt 0: a test's top level) is folded
/// into the next record drawn on the thread, once.
pub(crate) struct Field {
    detectors: RefCell<Box<WindowDetectors>>,
    pub(crate) recording: RefCell<crate::layout::engine::attr::Attr>,
    #[cfg(test)]
    drop_record_cause: Cell<bool>,
    /// Keep the time of short turns that changed nothing (a broken variant
    /// for the referee, tests).
    #[cfg(test)]
    keep_idle_mail: Cell<bool>,
    on: Cell<bool>,
    pub(super) profiler: Profiler,
    /// The window whose gathering is live.
    window: Cell<u64>,
    /// The live window's number in the attached session; 0 before its
    /// first record there ([`Field::window_number`]).
    number: Cell<u16>,
    /// The other windows' gatherings, one per window seen and not gone.
    parked: RefCell<Vec<Parked>>,
    pub(super) sites: RefCell<Sites>,
    pub(super) names: RefCell<Names>,
    pub(super) pages: RefCell<Pages>,
    row_flags: Cell<u16>,
    site: Cell<Site>,
    cause: Cell<Cause>,
    /// The input being routed: a handler reached under it is an op.
    input: Cell<Option<Cause>>,
    /// A handler's op is open: what it reaches is part of it.
    handler: Cell<bool>,
    /// An outermost turn runs ([`turn_start`] to [`turn_end`]): windows'
    /// live time goes to their turn ledgers.
    turn_on: Cell<bool>,
    /// The span clock at the last charge ([`Field::charge`]).
    mark: Cell<u64>,
    /// Another window was entered in the turn under way: parked windows
    /// may hold turn time to resolve.
    crossed: Cell<bool>,
    /// The buffer of the records of turns that make no frame (D334).
    unframed: RefCell<super::Frame>,
    /// A binding counted whose tracked run has not started yet.
    binding: Cell<Option<(Site, Cause)>>,
    /// The cause the last body ran with: what its commit mounts by.
    last_body: Cell<Cause>,
    /// Inputs routed on this thread.
    seq: Cell<u32>,
    /// The live window's page, as its records carry it ([`PageSlots::shown`]).
    page: Cell<Page>,
    /// The live window's pages (D315).
    pages_now: RefCell<PageSlots>,
    /// Automatic page claims made on this thread: the next one's id.
    claims: Cell<u32>,
    /// Page calls made outside any window's turn: they do nothing (D315).
    pages_outside: Cell<u32>,
    acc: RefCell<Box<Acc>>,
    out: RefCell<Option<Out>>,
    scratch: RefCell<BlockScratch>,
}

impl crate::engine::FreshValue for Field {}

impl Field {
    fn new() -> Self {
        Self {
            detectors: RefCell::new(Box::default()),
            recording: RefCell::new(crate::layout::engine::attr::Attr::new()),
            #[cfg(test)]
            drop_record_cause: Cell::new(false),
            #[cfg(test)]
            keep_idle_mail: Cell::new(false),
            on: Cell::new(true),
            profiler: Profiler::new(),
            window: Cell::new(0),
            number: Cell::new(0),
            parked: RefCell::new(Vec::new()),
            sites: RefCell::new(Sites::new()),
            names: RefCell::new(Names::sized()),
            pages: RefCell::new(Pages::default()),
            row_flags: Cell::new(0),
            site: Cell::new(Site::ROOT),
            cause: Cell::new(Cause::UNKNOWN),
            input: Cell::new(None),
            handler: Cell::new(false),
            turn_on: Cell::new(false),
            mark: Cell::new(0),
            crossed: Cell::new(false),
            unframed: RefCell::new(super::Frame::default()),
            binding: Cell::new(None),
            last_body: Cell::new(Cause::UNKNOWN),
            seq: Cell::new(0),
            page: Cell::new(Page::NONE),
            pages_now: RefCell::new(PageSlots::default()),
            claims: Cell::new(0),
            pages_outside: Cell::new(0),
            acc: RefCell::new(Box::default()),
            out: RefCell::new(None),
            scratch: RefCell::new(BlockScratch::new()),
        }
    }

    /// Send what the interners added, if a pool is attached.
    fn send_names(&self) {
        if let (Ok(mut out), Ok(sites), Ok(names), Ok(pages)) = (
            self.out.try_borrow_mut(),
            self.sites.try_borrow(),
            self.names.try_borrow(),
            self.pages.try_borrow(),
        ) && let Some(out) = out.as_mut()
        {
            out.send_names(&sites, &names, &pages);
        }
    }

    /// The number a record of window `salt` names it by: the attached
    /// session's ([`super::pool`], issue 927), and whether it saturated.
    /// Given at the window's first record of the session and kept with its
    /// own gathering (live, or [`Parked`]), so naming a window grows
    /// nothing (D300: a warm window's first record to a new pool allocates
    /// as its next one does; review F1). With no session, or off, nothing
    /// is sent and no number is given: the id itself, clipped and flagged
    /// past `u16`. A window with no gathering here (a borrow, never left
    /// by a caller) is `u16::MAX`, flagged.
    fn window_number(&self, salt: u64) -> (u16, bool) {
        if salt == 0 {
            return (0, false);
        }
        let Ok(mut out) = self.out.try_borrow_mut() else {
            return super::clip_u16(salt);
        };
        let Some(out) = out.as_mut().filter(|_| self.on.get()) else {
            return super::clip_u16(salt);
        };
        let number = |kept: u16, out: &mut Out| if kept == 0 { out.next_window() } else { kept };
        let n = if salt == self.window.get() {
            let n = number(self.number.get(), out);
            self.number.set(n);
            n
        } else if let Ok(mut parked) = self.parked.try_borrow_mut()
            && let Some(p) = parked.iter_mut().find(|p| p.salt == salt)
        {
            p.number = number(p.number, out);
            p.number
        } else {
            u16::MAX
        };
        (n, n == u16::MAX)
    }

    /// Forget every window's number: a newly attached session numbers them
    /// anew. A pause of the profile keeps them ([`Field::switch`]).
    fn forget_numbers(&self) {
        self.number.set(0);
        if let Ok(mut parked) = self.parked.try_borrow_mut() {
            for p in parked.iter_mut() {
                p.number = 0;
            }
        }
    }

    /// Charge the live window the span-clock time since the last charge,
    /// to its category now ([`Acc::charge`]). One clock read.
    fn charge(&self) {
        let now = self.profiler.now();
        let ticks = now.saturating_sub(self.mark.replace(now));
        let ns = span_ns(crate::clock::Timebase::native(), ticks);
        if let Ok(mut acc) = self.acc.try_borrow_mut() {
            acc.charge(ns, self.turn_on.get());
        }
    }

    /// Open category `cat` in the live window, charging what ran before
    /// it: `true` when this opened it (no input or delivery of the window
    /// was open: the outermost's time is its, D2).
    fn open_cat(&self, cat: Cat) -> bool {
        self.charge();
        self.acc.try_borrow_mut().is_ok_and(|mut acc| {
            let opens = acc.cat == Cat::Other;
            if opens {
                acc.cat = cat;
                if self.turn_on.get() {
                    acc.turn_cats |= cat.bit();
                }
            }
            opens
        })
    }

    /// Close what [`Self::open_cat`] opened in window `salt`, charging it
    /// its time; its window may be parked by now, or gone.
    fn close_cat(&self, salt: u64, opened: bool) {
        self.charge();
        if !opened {
            return;
        }
        if self.window.get() == salt {
            if let Ok(mut acc) = self.acc.try_borrow_mut() {
                acc.cat = Cat::Other;
            }
        } else if let Ok(mut parked) = self.parked.try_borrow_mut()
            && let Some(p) = parked.iter_mut().find(|p| p.salt == salt)
        {
            p.acc.cat = Cat::Other;
        }
    }

    /// Charge the binding counted and not yet run, as an op counted alone.
    fn flush_binding(&self) {
        if let Some((site, cause)) = self.binding.take() {
            let key = Key::new(site, cause, Phase::Layout, Op::Binding);
            self.profiler.count(key, 0, 1, 0);
        }
    }

    /// The window whose code runs now is `salt`: its gathering goes live,
    /// the one live till now is parked under its own window. Swaps, never
    /// copies: a window's first turn on the thread allocates its slot, no
    /// later one does.
    fn switch(&self, salt: u64) {
        let was = self.window.get();
        if was == salt {
            return;
        }
        if crate::engine::forking() {
            // A fork's profile is dropped with it: it keeps no windows apart.
            self.window.set(salt);
            return;
        }
        if !self.on.get() {
            // Off, nothing is gathered and nothing moves (no allocation, no
            // clock): the live gathering stays its window's, with its
            // session number, and [`set_on`] turned on again switches to
            // the window whose code runs then (review r2: a pause keeps a
            // window's number).
            return;
        }
        if self.turn_on.get() {
            // Inside a turn: the window left is charged its time so far,
            // the one entered starts now (D2).
            self.charge();
            self.crossed.set(true);
        }
        let (Ok(mut parked), Ok(mut acc), Ok(mut pages), Ok(mut recording), Ok(mut detectors)) = (
            self.parked.try_borrow_mut(),
            self.acc.try_borrow_mut(),
            self.pages_now.try_borrow_mut(),
            self.recording.try_borrow_mut(),
            self.detectors.try_borrow_mut(),
        ) else {
            return;
        };
        let at = match parked.iter().position(|p| p.salt == salt) {
            Some(at) => at,
            None => {
                parked.push(Parked {
                    detectors: Box::default(),
                    salt,
                    recording: crate::layout::engine::attr::Attr::new(),
                    binding: None,
                    held: Held::new(),
                    acc: Box::default(),
                    pages: PageSlots::default(),
                    seq: 0,
                    input: None,
                    handler: false,
                    site: Site::ROOT,
                    row_flags: 0,
                    cause: Cause::UNKNOWN,
                    last_body: Cause::UNKNOWN,
                    number: 0,
                });
                parked.len().saturating_sub(1)
            }
        };
        let Some(slot) = parked.get_mut(at) else { return };
        if !self.profiler.swap(&mut slot.held) {
            return;
        }
        recording.swap_window(&mut slot.recording);
        slot.binding = self.binding.replace(slot.binding);
        std::mem::swap(&mut *acc, &mut slot.acc);
        std::mem::swap(&mut *detectors, &mut slot.detectors);
        std::mem::swap(&mut *pages, &mut slot.pages);
        slot.seq = self.seq.replace(slot.seq);
        slot.input = self.input.replace(slot.input);
        slot.handler = self.handler.replace(slot.handler);
        slot.site = self.site.replace(slot.site);
        slot.row_flags = self.row_flags.replace(slot.row_flags);
        slot.cause = self.cause.replace(slot.cause);
        slot.last_body = self.last_body.replace(slot.last_body);
        slot.number = self.number.replace(slot.number);
        self.page.set(pages.shown);
        slot.salt = was;
        self.window.set(salt);
    }

    /// Edit window `salt`'s pages, live or parked, and show the result
    /// (D315); `false` when the window is gone (or its pages are borrowed,
    /// which no caller here leaves them).
    fn edit_pages(&self, salt: u64, edit: &mut dyn FnMut(&mut PageSlots)) -> bool {
        if salt == self.window.get() {
            let Ok(mut pages) = self.pages_now.try_borrow_mut() else {
                return false;
            };
            edit(&mut pages);
            pages.recompute();
            self.page.set(pages.shown);
            return true;
        }
        let Ok(mut parked) = self.parked.try_borrow_mut() else {
            return false;
        };
        match parked.iter_mut().find(|p| p.salt == salt) {
            Some(p) => {
                edit(&mut p.pages);
                p.pages.recompute();
                true
            }
            None => false,
        }
    }

    /// The window whose turn runs now, or `None` (counted) outside any.
    fn page_window(&self) -> Option<u64> {
        let salt = self.window.get();
        if salt == 0 {
            self.pages_outside.set(self.pages_outside.get().saturating_add(1));
            return None;
        }
        Some(salt)
    }

    /// The page of `name`, interned (sent if new).
    fn intern_page(&self, name: PageName) -> Page {
        let (page, grew) = match self.pages.try_borrow_mut() {
            Ok(mut pages) => {
                let before = pages.len();
                let page = pages.intern(name);
                (page, pages.len() > before)
            }
            Err(_) => (Page::OTHER, false),
        };
        if grew {
            self.send_names();
        }
        page
    }

    /// Fold what ran in no window's turn into the live window's frame.
    fn absorb_thread(&self) {
        if self.window.get() == 0 {
            return;
        }
        let (Ok(mut parked), Ok(mut acc)) = (self.parked.try_borrow_mut(), self.acc.try_borrow_mut()) else {
            return;
        };
        if let Some(slot) = parked.iter_mut().find(|p| p.salt == 0)
            && !(slot.held.is_empty() && slot.acc.is_empty())
        {
            self.profiler.absorb(&mut slot.held);
            acc.absorb(&slot.acc);
            let last = slot.acc.last_frame;
            slot.acc.restart(last);
        }
    }

    /// Drop everything gathered, live and parked (buffers kept).
    fn clear(&self) {
        if let Ok(mut d) = self.detectors.try_borrow_mut() {
            d.clear();
        }
        self.binding.set(None);
        self.turn_on.set(false);
        self.profiler.reset();
        // Record numbers go on from where they were (D4).
        if let Ok(mut acc) = self.acc.try_borrow_mut() {
            let last = acc.last_frame;
            acc.restart(last);
        }
        if let Ok(mut parked) = self.parked.try_borrow_mut() {
            for p in parked.iter_mut() {
                p.detectors.clear();
                p.held.clear();
                let last = p.acc.last_frame;
                p.acc.restart(last);
                // A claim made before the switch would outlive its token,
                // whose drop does nothing while off.
                p.pages.reset();
            }
        }
        if let Ok(mut pages) = self.pages_now.try_borrow_mut() {
            pages.reset();
        }
        self.page.set(Page::NONE);
        // Window numbers stay: they are the attached session's while the
        // window lives, across a pause (review r2).
    }
}

crate::engine::engine_local! {
    /// The thread's profile (ADR-0051). A cold frame's is its own, empty,
    /// dropped with it: nothing a check runs is charged to the live frame.
    [Fresh] pub(crate) static FIELD: Field = Field::new();
}

/// `f` on the thread's profile while it is on; `None` when it is off or
/// gone. The runtime's own bookkeeping reaches here (a signal made in a
/// Shared init), so the read is the arena's unchecked one. A macro, so each
/// hook is its own non-generic fn (D262: no fn generic over a closure).
macro_rules! on {
    (|$f:ident| $body:expr) => {
        FIELD
            .try_with_arena(|$f: &Field| $f.on.get().then(|| $body))
            .ok()
            .flatten()
    };
}

mod detectors;
use detectors::WindowDetectors;
pub(crate) use detectors::{mounted, remember_row, row_epoch, unmounted};

/// The session's real clock, nanoseconds: what the frame's work start
/// reads (never the frame clock a UI turn pins).
pub(crate) fn real_ns() -> u64 {
    crate::clock::nanos(std::time::Instant::now())
}

/// A moment on the clock spans read (native ticks, D334): a frame's phase
/// times are spans between two of these, so one clock times a record's
/// phases and its ops, and a measure that scripts the span clock scripts
/// every time its records hold (issue 925).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stamp(u64);

impl Stamp {
    /// Now, one read of this thread's span clock.
    pub(crate) fn now() -> Self {
        Self(
            FIELD
                .try_with_arena(|f| f.profiler.now())
                .unwrap_or_else(|_| crate::clock::ticks()),
        )
    }

    /// The time from `earlier` to this moment (zero if it is later).
    pub(crate) fn since(self, earlier: Self) -> std::time::Duration {
        let ticks = self.0.saturating_sub(earlier.0);
        std::time::Duration::from_nanos(span_ns(crate::clock::Timebase::native(), ticks))
    }

    /// The time from this moment to now.
    pub(crate) fn elapsed(self) -> std::time::Duration {
        Self::now().since(self)
    }
}

/// `ticks` of the span clock in nanoseconds on `base`. A timebase the host
/// did not give (denominator 0) times nothing: 0, never `u64::MAX` for
/// every span (review N4); a span past `u64` nanoseconds saturates.
fn span_ns(base: crate::clock::Timebase, ticks: u64) -> u64 {
    if base.1 == 0 {
        return 0;
    }
    base.nanos(ticks).unwrap_or(u64::MAX)
}

/// The clock this thread's spans read: a layout pass times its ops on it
/// and carries it to its pool threads.
pub(crate) fn span_clock() -> fn() -> u64 {
    FIELD
        .try_with_arena(|f| f.profiler.clock())
        .unwrap_or(crate::clock::ticks)
}

/// Switch this thread's profile on or off (D300's "telemetry off"):
/// either way what was gathered so far is dropped, so a record never
/// mixes what ran on with what ran off.
pub(crate) fn set_on(on_: bool) {
    FIELD
        .try_with_arena(|f| {
            if f.on.replace(on_) != on_ {
                f.clear();
                if on_ {
                    // Windows' turns that ran while off moved nothing: the
                    // window whose code runs now takes its gathering back.
                    f.switch(crate::focus::window_id().get());
                }
            }
        })
        .ok();
}

/// Whether this thread's profile is on: a caller that reads a clock only
/// for the profile asks first (D300: off reads none).
pub(crate) fn is_on() -> bool {
    on!(|_f| ()).is_some()
}

/// The window whose code runs now is `salt` (`focus`'s window stack, as a
/// turn enters or leaves one, or a closing window is struck out): what is
/// gathered from now on is that window's (class 16).
pub(crate) fn window(salt: u64) {
    FIELD.try_with_arena(|f| f.switch(salt)).ok();
}

/// The window `salt` is gone (its last handle dropped): what it gathered
/// and never drew goes with it.
pub(crate) fn window_gone(salt: u64) {
    FIELD
        .try_with_arena(|f| {
            if salt != 0 && f.window.get() == salt {
                f.switch(0);
                if f.window.get() == salt {
                    // Off nothing moves ([`Field::switch`]): the live
                    // gathering, empty while off, is no window's from now.
                    f.window.set(0);
                    f.number.set(0);
                }
            }
            if let Ok(mut parked) = f.parked.try_borrow_mut() {
                parked.retain(|p| p.salt != salt);
            }
        })
        .ok();
}

/// The number this thread's session names window `salt` by in what it
/// sends (a record's `window`, a resize cause): [`Field::window_number`].
pub(crate) fn window_number(salt: u64) -> u16 {
    FIELD.try_with_arena(|f| f.window_number(salt).0).unwrap_or(u16::MAX)
}

/// Attach a pool's UI side: the interners so far are sent first.
pub(crate) fn attach(out: Out) {
    FIELD
        .try_with_arena(|f| {
            if let Ok(mut slot) = f.out.try_borrow_mut() {
                *slot = Some(out);
            }
            f.forget_numbers();
            f.send_names();
        })
        .ok();
}

/// Set the current window's explicit page (`None`: clear it, D315): it
/// wins over every automatic claim until cleared. Outside any window's
/// turn, nothing (counted).
pub(crate) fn set_page(name: Option<&'static str>) {
    on!(|f| {
        let Some(salt) = f.page_window() else { return };
        let explicit = name.map(|name| f.intern_page(PageName::Named(name)));
        f.edit_pages(salt, &mut |p| p.explicit = explicit);
    });
}

/// A claim on window `salt`'s automatic page (D315): `(window, id)`, or
/// `None` off or outside any window's turn (counted). Made at the depth of
/// the current reactive owner; it may allocate (a mount).
pub(crate) fn claim_page() -> Option<(u64, u32)> {
    on!(|f| {
        let salt = f.page_window()?;
        let mut depth = 0u32;
        if let Some(owner) = crate::reactive::field_owner() {
            crate::reactive::field_owners(owner, |_| {
                depth = depth.saturating_add(1);
                true
            });
        }
        let id = f.claims.get();
        f.claims.set(id.wrapping_add(1));
        let claim = Claim {
            id,
            depth,
            label: Page::NONE,
        };
        f.edit_pages(salt, &mut |p| p.claims.push(claim)).then_some((salt, id))
    })
    .flatten()
}

/// Label claim `id` of window `salt` (`None`: cleared). A gone window or
/// claim takes nothing.
pub(crate) fn label_page(salt: u64, id: u32, name: Option<PageName>) {
    on!(|f| {
        f.edit_pages(salt, &mut |p| {
            if let Some(c) = p.claims.iter_mut().find(|c| c.id == id) {
                c.label = name.map_or(Page::NONE, |n| f.intern_page(n));
            }
        });
    });
}

/// Release claim `id` of window `salt` (its token dropped).
pub(crate) fn release_page(salt: u64, id: u32) {
    on!(|f| {
        f.edit_pages(salt, &mut |p| p.claims.retain(|c| c.id != id));
    });
}

/// The site of the component whose code runs now, as a page's label.
pub(crate) fn page_site() -> Site {
    site()
}

/// The page window `salt`'s records carry now (tests).
#[cfg(test)]
pub(crate) fn shown_page(salt: u64) -> Option<PageName> {
    on!(|f| {
        let page = if salt == f.window.get() {
            f.page.get()
        } else {
            f.parked
                .borrow()
                .iter()
                .find(|p| p.salt == salt)
                .map_or(Page::NONE, |p| p.pages.shown)
        };
        f.pages.borrow().get(page)
    })
    .flatten()
}

/// The live claims window `salt` holds (tests).
#[cfg(test)]
pub(crate) fn claims_of(salt: u64) -> usize {
    on!(|f| {
        if salt == f.window.get() {
            f.pages_now.borrow().claims.len()
        } else {
            f.parked
                .borrow()
                .iter()
                .find(|p| p.salt == salt)
                .map_or(0, |p| p.pages.claims.len())
        }
    })
    .unwrap_or_default()
}

/// The name of `page` (tests).
#[cfg(test)]
pub(crate) fn page_name(page: Page) -> Option<PageName> {
    on!(|f| f.pages.borrow().get(page)).flatten()
}

/// Page calls made outside any window's turn so far (tests).
#[cfg(test)]
pub(crate) fn pages_outside() -> u32 {
    on!(|f| f.pages_outside.get()).unwrap_or_default()
}

/// The site and cause of what runs now.
pub(crate) fn now() -> (Site, Cause) {
    on!(|f| (f.site.get(), f.cause.get())).unwrap_or_default()
}

/// The site of what runs now: what a node made now is stamped with.
pub(crate) fn site() -> Site {
    on!(|f| f.site.get()).unwrap_or_default()
}

/// The site of `name` under `parent` (a mount: the one place a new site
/// may allocate, D300).
pub(crate) fn intern_site(parent: Site, name: &'static str) -> Site {
    intern_key(parent, super::site::Key::Engine(name))
}

/// The site of `key` under `parent` ([`Sites::intern_as`], D392): at
/// mount, as [`intern_site`].
pub(crate) fn intern_key(parent: Site, key: super::site::Key) -> Site {
    on!(|f| {
        let (site, grew) = match f.sites.try_borrow_mut() {
            Ok(mut sites) => {
                let before = sites.len();
                let site = sites.intern_as(parent, key);
                (site, sites.len() > before)
            }
            Err(_) => (Site::OTHER, false),
        };
        if grew {
            f.send_names();
        }
        site
    })
    .unwrap_or_default()
}

/// The cause a write to a signal named `label`, made at `at`, is (§3.2):
/// interned as the signal is made, so its writes intern nothing.
pub(crate) fn signal_cause(label: Option<&'static str>, at: &'static Location<'static>) -> Cause {
    on!(|f| {
        let name = label.map_or(Name::At(at), Name::Label);
        let (id, grew) = match f.names.try_borrow_mut() {
            Ok(mut names) => {
                let before = names.len();
                let id = names.intern(name);
                (id, names.len() > before)
            }
            Err(_) => (NameId::OTHER, false),
        };
        if grew {
            f.send_names();
        }
        Cause::signal(id)
    })
    .unwrap_or_default()
}

/// A signal whose cause is `own` was written; `wakes` when anything reads
/// it. Counted for the frame; what the write propagates: the cause of what
/// runs now if that is caused, else `own` (a root, whose kind joins the
/// frame's causes when it wakes anything).
pub(crate) fn wrote(own: Cause, wakes: bool) -> Cause {
    on!(|f| {
        let inherited = f.cause.get();
        if let Ok(mut acc) = f.acc.try_borrow_mut() {
            acc.wrote(NameId::from_raw(own.id()));
            if wakes {
                if f.input.get().is_some() {
                    acc.cause_bits |= CauseKind::Input.bit();
                }
                if acc.first_mark_ns.is_none() {
                    acc.first_mark_ns = Some(real_ns());
                }
                if inherited == Cause::UNKNOWN {
                    acc.cause_bits |= own.kind().bit();
                }
            }
        }
        if inherited == Cause::UNKNOWN { own } else { inherited }
    })
    .unwrap_or_default()
}

/// A root cause of the frame that is not a write (a resize, a scroll).
pub(crate) fn caused(kind: CauseKind) {
    on!(|f| {
        if let Ok(mut acc) = f.acc.try_borrow_mut() {
            acc.cause_bits |= kind.bit();
            if acc.first_mark_ns.is_none() {
                acc.first_mark_ns = Some(real_ns());
            }
        }
    });
}

/// What runs now is at `site` for `cause`, until the guard drops; with an
/// op, the op is charged when it does (timed if it is, §3.4).
#[must_use = "what runs is at its site and cause until the guard drops"]
pub(crate) struct Within {
    prev_site: Site,
    prev_cause: Cause,
    prev_handler: bool,
    prev_row_flags: u16,
    token: Option<Token>,
    entered: bool,
}

impl Within {
    /// No site, cause or op entered.
    pub(crate) const NONE: Self = Self {
        prev_site: Site::ROOT,
        prev_cause: Cause::UNKNOWN,
        prev_handler: false,
        prev_row_flags: 0,
        token: None,
        entered: false,
    };

    /// Record the op's outcome (§3.3).
    pub(crate) fn unchanged(&mut self, unchanged: bool) {
        if let Some(t) = &mut self.token {
            t.unchanged(unchanged);
        }
    }

    /// Close now. An immediately adjacent sibling may consume the end time.
    pub(crate) fn finish(&mut self) -> Option<Boundary> {
        if !std::mem::take(&mut self.entered) {
            return None;
        }
        FIELD
            .try_with_arena(|f| {
                let end = self.token.as_ref().and_then(|t| f.profiler.close(t));
                f.site.set(self.prev_site);
                f.cause.set(self.prev_cause);
                f.handler.set(self.prev_handler);
                f.row_flags.set(self.prev_row_flags);
                end
            })
            .ok()
            .flatten()
    }
}

impl Drop for Within {
    fn drop(&mut self) {
        self.finish();
    }
}

fn enter_with(f: &Field, site: Site, cause: Cause, op: Option<(Phase, Op)>) -> Within {
    enter_after(f, site, cause, op, None)
}

fn enter_after(f: &Field, site: Site, cause: Cause, op: Option<(Phase, Op)>, boundary: Option<Boundary>) -> Within {
    let within = Within {
        prev_site: f.site.replace(site),
        prev_cause: f.cause.replace(cause),
        prev_handler: f.handler.get(),
        prev_row_flags: f.row_flags.get(),
        token: op.map(|(phase, op)| {
            let mut token = f.profiler.open_after(Key::new(site, cause, phase, op), boundary);
            token.flag(f.row_flags.get());
            token
        }),
        entered: true,
    };
    if op.is_some_and(|(_, op)| op == Op::Body) {
        f.last_body.set(cause);
    }
    within
}

/// What runs until the guard drops is at `site` for `cause` (an unknown
/// cause inherits what runs now).
pub(crate) fn enter(site: Site, cause: Cause) -> Within {
    on!(|f| {
        let cause = if cause == Cause::UNKNOWN { f.cause.get() } else { cause };
        enter_with(f, site, cause, None)
    })
    .unwrap_or(Within::NONE)
}

/// Enter the node being resolved, so its bindings have the node's row age.
pub(crate) fn enter_node(site: Site, cause: Cause, row: crate::layout::engine::attr::RowStamp) -> Within {
    on!(|f| {
        let cause = if cause == Cause::UNKNOWN { f.cause.get() } else { cause };
        let within = enter_with(f, site, cause, None);
        f.row_flags
            .set(row.flags(f.detectors.try_borrow().map_or(0, |d| d.finished)));
        within
    })
    .unwrap_or(Within::NONE)
}

/// Run op `op` of `phase` at `site` for `cause` until the guard drops: an
/// unknown cause inherits what runs now (an effect's first run takes its
/// maker's). The site is the op's own: one made outside any instance is
/// at the root, never at whatever site runs when it does.
pub(crate) fn run(site: Site, cause: Cause, phase: Phase, op: Op) -> Within {
    on!(|f| {
        let cause = if cause == Cause::UNKNOWN { f.cause.get() } else { cause };
        enter_with(f, site, cause, Some((phase, op)))
    })
    .unwrap_or(Within::NONE)
}

/// A tracked run of a render node at `site`, marked for `cause`, in the
/// reactive `phase`: a body in the render phase, the binding just counted
/// in layout or paint ([`binding`]), and no op otherwise (a frame's own
/// tracker).
pub(crate) fn tracked(site: Site, cause: Cause, rendering: bool) -> Within {
    on!(|f| {
        let (site, base, op) = if rendering {
            (site, f.cause.get(), (Phase::Build, Op::Body))
        } else if let Some((maker, base)) = f.binding.take() {
            (maker, base, (Phase::Layout, Op::Binding))
        } else {
            return Within::NONE;
        };
        let cause = if cause == Cause::UNKNOWN { base } else { cause };
        enter_with(f, site, cause, Some(op))
    })
    .unwrap_or(Within::NONE)
}

/// A binding is about to run (`component::count_binding`, the one counter
/// of bindings): charged as the next tracked run's op, or alone.
pub(crate) fn binding() {
    on!(|f| {
        f.flush_binding();
        f.binding.set(Some((f.site.get(), f.cause.get())));
    });
}

/// A phase's own tracker is about to run: a binding counted and not run
/// tracked is charged alone, never as that tracker.
pub(crate) fn settle_binding() {
    on!(|f| f.flush_binding());
}

/// The resolver compares the returned value after tracking has ended.
/// Keep the span open over that comparison, including untracked sources.
pub(crate) fn binding_run(node: Option<crate::reactive::RenderNode>) -> Within {
    binding_after(node, None)
}

pub(crate) fn binding_after(node: Option<crate::reactive::RenderNode>, boundary: Option<Boundary>) -> Within {
    on!(|f| {
        if let Some((site, base)) = f.binding.take() {
            let cause = node.map_or_default(crate::reactive::RenderNode::field_cause);
            let cause = if cause == Cause::UNKNOWN { base } else { cause };
            enter_after(f, site, cause, Some((Phase::Layout, Op::Binding)), boundary)
        } else {
            Within::NONE
        }
    })
    .unwrap_or(Within::NONE)
}

/// The cause the last body ran with.
pub(crate) fn last_body() -> Cause {
    on!(|f| f.last_body.get()).unwrap_or_default()
}

/// Charge the layout and paint ops recorded where they ran
/// (`layout::engine::attr`): each timed, at its site, for its cause, in
/// its op's phase (a run and a shape in layout, a chunk recorded in paint).
pub(crate) fn charge_ran(ran: &[crate::layout::engine::attr::Ran]) {
    on!(|f| {
        for r in ran {
            #[cfg(test)]
            if r.op == Op::Record && f.drop_record_cause.get() {
                f.profiler.charge_timed(
                    Key::new(r.site, Cause::UNKNOWN, r.phase, r.op),
                    r.ticks,
                    r.unchanged,
                    r.flags,
                );
                continue;
            }
            f.profiler
                .charge_timed(Key::new(r.site, r.cause, r.phase, r.op), r.ticks, r.unchanged, r.flags);
        }
    });
}

/// Count `n` ops `op` of `phase` at `site`, for the cause of what runs now.
pub(crate) fn count(site: Site, phase: Phase, op: Op, n: u32) {
    on!(|f| {
        let key = Key::new(site, f.cause.get(), phase, op);
        f.profiler.count(key, 0, n, 0);
    });
}

/// An input of `kind` is routed until the guard drops: a handler reached
/// under it is an op ([`handler`]).
#[must_use = "the input is routed until the guard drops"]
pub(crate) struct Routing {
    /// The input routed before, the window it is routed in and whether it
    /// opened the window's input time ([`Field::open_cat`]); `None` off.
    prev: Option<(Option<Cause>, u64, bool)>,
}

impl Drop for Routing {
    fn drop(&mut self) {
        let Some((prev, salt, opened)) = self.prev else { return };
        FIELD
            .try_with_arena(|f| {
                f.input.set(prev);
                f.close_cat(salt, opened);
            })
            .ok();
    }
}

/// Route an input of `kind`: its sequence is the thread's next. Its time
/// (all it runs in its window, a timer it drains included) is the input's.
pub(crate) fn input(kind: InputKind) -> Routing {
    let prev = on!(|f| {
        let opened = f.open_cat(Cat::Input);
        let (platform, _) = crate::observe::routed();
        let seq = if platform == 0 {
            f.seq.get().wrapping_add(1)
        } else {
            platform
        };
        f.seq.set(seq);
        if let Ok(mut acc) = f.acc.try_borrow_mut() {
            if acc.inputs == 0 {
                acc.first_input_seq = seq;
            }
            let index = usize::try_from(acc.inputs).unwrap_or(usize::MAX);
            if let Some(slot) = acc.seqs.get_mut(index) {
                *slot = seq;
            }
            acc.inputs = acc.inputs.saturating_add(1);
            acc.turn_inputs = acc.turn_inputs.saturating_add(1);
        }
        (f.input.replace(Some(Cause::input(kind, seq))), f.window.get(), opened)
    });
    Routing { prev }
}

/// No input is routed until the guard drops (a refresh inside one: its
/// mounts are no handler's).
pub(crate) fn no_input() -> Suspended {
    Suspended(on!(|f| f.input.replace(None)))
}

/// [`no_input`]'s guard.
#[must_use = "no input is routed until the guard drops"]
pub(crate) struct Suspended(Option<Option<Cause>>);

impl Drop for Suspended {
    fn drop(&mut self) {
        if let Some(prev) = self.0 {
            FIELD.try_with_arena(|f| f.input.set(prev)).ok();
        }
    }
}

/// User code owned by the instance at `site` is reached: a handler's op
/// when an input is routed and no handler's op is open (what one handler
/// reaches is part of it). Its writes are roots.
pub(crate) fn handler(owner: Option<crate::reactive::OwnerId>) -> Option<Within> {
    on!(|f| {
        let input = f.input.get()?;
        if f.handler.get() {
            return None;
        }
        let site = owner.map_or(Site::ROOT, crate::reactive::OwnerId::site);
        if let Ok(mut acc) = f.acc.try_borrow_mut() {
            acc.cause_bits |= CauseKind::Input.bit();
            if acc.first_mark_ns.is_none() {
                acc.first_mark_ns = Some(real_ns());
            }
        }
        let mut within = enter_with(f, site, Cause::UNKNOWN, None);
        within.token = Some(f.profiler.open(Key::new(site, input, Phase::Input, Op::Handler)));
        f.handler.set(true);
        Some(within)
    })
    .flatten()
}

/// Delivered work runs at `site` for `cause` (mail, a timer) until the
/// guard drops, as op `op` (timed, §3.4): what it writes is caused by the
/// delivery, and the frame's causes name it. Its window's time while it
/// runs is timers and mail, unless an input or delivery of the window is
/// open around it, whose time it already is (D334 D2).
fn deliver(f: &Field, site: Site, cause: Cause, op: Op) -> Delivery {
    if let Ok(mut acc) = f.acc.try_borrow_mut() {
        acc.cause_bits |= cause.kind().bit();
        if acc.first_mark_ns.is_none() {
            acc.first_mark_ns = Some(real_ns());
        }
    }
    let opened = f.open_cat(Cat::Mail);
    Delivery {
        within: enter_with(f, site, cause, Some((Phase::Input, op))),
        salt: f.window.get(),
        opened,
    }
}

/// A value is delivered to the handler of the mailbox made at `site`.
pub(crate) fn mail(site: Site) -> Delivery {
    on!(|f| deliver(f, site, Cause::mail(site), Op::MailAnswer)).unwrap_or(Delivery::NONE)
}

/// A due timer owned by `owner` runs (`clock::run_timer`, inside its
/// window): named by its owner's site.
pub(crate) fn timer(owner: Option<crate::reactive::OwnerId>) -> Delivery {
    on!(|f| {
        let site = owner.map_or(Site::ROOT, crate::reactive::OwnerId::site);
        deliver(f, site, Cause::timer(site), Op::TimerRun)
    })
    .unwrap_or(Delivery::NONE)
}

/// A timer's run or a mail answer ([`timer`], [`mail`]), until it drops
/// (also by a panic's unwind, class 1): its op is charged, and its
/// window's time while it runs is timers and mail when it opened that
/// category (D2). One inside another of its window (a timer that runs the
/// timers due, class 2), or inside an input, is an op of its own, its time
/// the outer one's; one of another window is that window's (its spans and
/// its time start when its window is entered).
#[must_use = "the delivery runs until the guard drops"]
pub(crate) struct Delivery {
    within: Within,
    /// The window it runs in.
    salt: u64,
    opened: bool,
}

impl Delivery {
    const NONE: Self = Self {
        within: Within::NONE,
        salt: 0,
        opened: false,
    };
}

impl Drop for Delivery {
    fn drop(&mut self) {
        if !self.within.entered {
            return;
        }
        self.within.finish();
        let (salt, opened) = (self.salt, self.opened);
        FIELD.try_with_arena(|f| f.close_cat(salt, opened)).ok();
    }
}

/// The outermost turn starts (`engine::turn`'s dispatch): the windows'
/// live time goes to their turn ledgers from now. One clock read, only
/// while the profile is on.
pub(crate) fn turn_start() {
    on!(|f| {
        if crate::engine::forking() {
            return;
        }
        f.mark.set(f.profiler.now());
        f.crossed.set(false);
        f.turn_on.set(true);
    });
}

/// The outermost turn ends (`engine::turn`'s dispatch, its effects run):
/// each window's time in it is resolved (D334, ADR-0051 §3.4; GPUI's
/// `BlockingWork`, research gpui-hang-journal R2) by one rule
/// ([`resolve`]). One clock read; a parked window is visited only when the
/// turn entered another window.
pub(crate) fn turn_end() {
    on!(|f| {
        if !f.turn_on.get() {
            return;
        }
        f.charge();
        f.turn_on.set(false);
        let home = f.window.get();
        resolve(f, crate::component::is_due_unmarked());
        if !f.crossed.replace(false) {
            return;
        }
        // Another window's work that ran in this turn (a timer runs in the
        // window that set it, class 16) is resolved in its own.
        let windows = f.parked.try_borrow().map_or(0, |p| p.len());
        for _ in 0..windows {
            let next = f.parked.try_borrow().ok().and_then(|parked| {
                parked
                    .iter()
                    .find(|p| p.salt != home && (p.acc.turn_cats != 0 || p.acc.turn_ns.iter().any(|t| *t > 0)))
                    .map(|p| p.salt)
            });
            let Some(salt) = next else { break };
            f.switch(salt);
            if f.window.get() != salt {
                break;
            }
            resolve(f, false);
        }
        f.switch(home);
    });
}

/// What changed on screen in window `salt` (an instance of it marked, a
/// read of its last frame written): a frame is due there until one is
/// drawn (D1, a level, whatever takes the engine's due mark meanwhile).
pub(crate) fn frame_requested_in(salt: u64) {
    on!(|f| {
        if salt == 0 {
            return;
        }
        if f.window.get() == salt {
            if let Ok(mut acc) = f.acc.try_borrow_mut() {
                acc.pending = true;
            }
        } else if let Ok(mut parked) = f.parked.try_borrow_mut()
            && let Some(p) = parked.iter_mut().find(|p| p.salt == salt)
        {
            p.acc.pending = true;
        }
    });
}

/// [`frame_requested_in`] the window whose code runs now.
pub(crate) fn frame_requested() {
    on!(|f| f.window.get()).map(frame_requested_in);
}

/// Resolve the live window's turn ([`turn_end`]); `due`: the engine has a
/// frame due that no mark named a window for (the turn's own window's).
///
/// - A frame drawn in the turn has the turn: its rest is dropped.
/// - The thread's own turn (no window's): its inputs and deliveries go to
///   the next record drawn on the thread (`absorb_thread`), its rest not.
/// - A turn that routed no input and delivered nothing has no handler: its
///   rest is no one's.
/// - Otherwise the turn's rest goes to its input when it routed one and
///   delivered nothing, else to its timers and mail, and then: with a frame
///   pending, that frame's record carries it all; with none, a turn of
///   [`LONG_FRAME_NS`] or more ends a record of its own, commit 0, which
///   the worker finishes unshown; a shorter one's time and inputs are let
///   go, its ops still counted, so idle work never adds up toward a later
///   frame's budget (class 20, GPUI zed#65057) and an input that drew
///   nothing is not late for a frame it did not cause. A frame that shows
///   the answer of work the input started elsewhere (a job, a timer) is
///   that work's, not the input's.
///
/// [`LONG_FRAME_NS`]: super::detect::LONG_FRAME_NS
fn resolve(f: &Field, due: bool) {
    let salt = f.window.get();
    let Ok(mut acc) = f.acc.try_borrow_mut() else { return };
    let [rest, input, mail] = std::mem::take(&mut acc.turn_ns);
    let cats = std::mem::take(&mut acc.turn_cats);
    let inputs = std::mem::take(&mut acc.turn_inputs);
    let drew = std::mem::take(&mut acc.drew);
    acc.pending |= due;
    // A turn that routed nothing and delivered nothing (a window made or
    // closed, a refresh, a test's act) has no handler its rest is the time
    // of; what it ran times itself (build, effects).
    let (routed, delivered) = (cats & Cat::Input.bit() != 0, cats & Cat::Mail.bit() != 0);
    if salt == 0 || drew || !(routed || delivered) {
        return;
    }
    let total = rest.saturating_add(input).saturating_add(mail);
    if !acc.pending && total < super::detect::LONG_FRAME_NS {
        #[cfg(test)]
        if f.keep_idle_mail.get() {
            // The broken variant: short idle time kept for a later frame.
            return;
        }
        acc.input_ns = acc.input_ns.saturating_sub(input);
        acc.timers_mail_ns = acc.timers_mail_ns.saturating_sub(mail);
        // Nor does the next frame answer inputs that drew nothing (issue 1246).
        acc.inputs = acc.inputs.saturating_sub(inputs);
        if acc.inputs == 0 {
            acc.first_input_seq = 0;
        }
        return;
    }
    if routed && !delivered {
        acc.input_ns = acc.input_ns.saturating_add(rest);
    } else {
        acc.timers_mail_ns = acc.timers_mail_ns.saturating_add(rest);
    }
    if acc.pending {
        return;
    }
    drop(acc);
    let end = FrameEnd {
        salt,
        commit: 0,
        grant_ns: real_ns().saturating_sub(total),
        ..FrameEnd::default()
    };
    if let Ok(mut frame) = f.unframed.try_borrow_mut() {
        finish(f, &end, &mut frame, false);
    }
}

/// What `app` knows of a frame as it ends, for its record.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FrameEnd {
    /// Its window's id (`focus::window_id`; 0, no window's turn): the
    /// record names it by the session's number ([`window_number`]).
    pub(crate) salt: u64,
    pub(crate) frame: u64,
    pub(crate) commit: u64,
    /// When the frame was granted (real clock, session ns).
    pub(crate) grant_ns: u64,
    /// UI times, ns ([`UiTime`] order); effects, bindings and input are
    /// the profile's own.
    pub(crate) build_ns: u64,
    pub(crate) layout_ns: u64,
    pub(crate) paint_ns: u64,
    pub(crate) commit_ns: u64,
    pub(crate) forgiven_ns: u64,
    /// The counters the frame report already holds ([`COUNTS`] order;
    /// those the profile owns are written over).
    pub(crate) counts: [u64; COUNTS.len()],
}

impl Default for FrameEnd {
    fn default() -> Self {
        Self {
            salt: 0,
            frame: 0,
            commit: 0,
            grant_ns: 0,
            build_ns: 0,
            layout_ns: 0,
            paint_ns: 0,
            commit_ns: 0,
            forgiven_ns: 0,
            counts: [0; COUNTS.len()],
        }
    }
}

impl FrameEnd {
    /// Set count `c` to `n`.
    pub(crate) fn set(&mut self, c: Count, n: u64) {
        if let Some(slot) = COUNTS.iter().position(|x| *x == c).and_then(|i| self.counts.get_mut(i)) {
            *slot = n;
        }
    }

    /// Set count `c` to a size.
    pub(crate) fn set_len(&mut self, c: Count, n: usize) {
        self.set(c, u64::try_from(n).unwrap_or(u64::MAX));
    }
}

/// The frame ended: fill its record (the fields FIELD-WIRE owns; layout,
/// paint and present attribution are FIELD-ATTR's and FIELD-PRESENT's),
/// copy its attribution into `frame`, write both into the pool if one is
/// attached, and start the next frame's tally. Allocates nothing once
/// `frame`'s buffer has grown to the frame's entries.
pub(crate) fn end_frame(end: &FrameEnd, frame: &mut super::Frame) {
    let done = on!(|f| finish(f, end, frame, true));
    if done.is_none() {
        *frame = super::Frame::default();
    }
}

/// [`end_frame`]'s work, on the thread's profile: for a frame (`drawn`),
/// or for a turn that made none ([`turn_end`]), whose record runs no
/// frame-end detector and leaves their per-frame state to the next frame.
fn finish(f: &Field, end: &FrameEnd, frame: &mut super::Frame, drawn: bool) {
    {
        f.flush_binding();
        f.absorb_thread();
        // Every record its own number, one past the window's last (D4): a
        // frame keeps the pipeline's while no turn's record took it, so
        // (window, frame) is unique and a pool drop still shows as a gap.
        let last = f.acc.try_borrow().map_or(0, |acc| acc.last_frame);
        let number = if drawn {
            end.frame.max(last.saturating_add(1))
        } else {
            last.saturating_add(1)
        };
        let (window, saturated) = f.window_number(end.salt);
        let mut record = FrameRecord {
            flags: if saturated { FrameRecord::SATURATED } else { 0 },
            window,
            frame: number,
            commit: end.commit,
            page: f.page.get(),
            ..FrameRecord::default()
        };
        for (c, n) in COUNTS.iter().zip(end.counts) {
            record.set_count(*c, n);
        }
        let (mut effects_ns, mut bindings_ns) = (0u64, 0u64);
        let mut shape_ns = 0_u64;
        let mut own = [0u64; 4];
        frame.entries.clear();
        if let Some(entries) = f.profiler.entries() {
            if frame.entries.capacity() < super::tally::TALLY_ENTRIES {
                frame.entries.reserve_exact(super::tally::TALLY_ENTRIES);
            }
            let scale = crate::clock::Timebase::native();
            for raw in entries.iter() {
                let e = raw.in_nanos(scale);
                frame.entries.push(e);
                let waste = match e.key.op {
                    Op::LayoutRun => Some(Count::LayoutUnchanged),
                    Op::Record => Some(Count::ChunksUnchanged),
                    Op::Binding => Some(Count::BindingsUnchanged),
                    Op::Shape => {
                        shape_ns = shape_ns.saturating_add(e.self_ns);
                        Some(Count::ShapedUnchanged)
                    }
                    _ => None,
                };
                if let Some(counter) = waste {
                    record.add_count(counter, u64::from(e.unchanged));
                }
                let slot = match e.key.op {
                    Op::Setup => Some(0),
                    Op::Effect => {
                        effects_ns = effects_ns.saturating_add(e.self_ns);
                        Some(1)
                    }
                    Op::Unmount => Some(2),
                    Op::Binding => {
                        bindings_ns = bindings_ns.saturating_add(e.self_ns);
                        Some(3)
                    }
                    _ => None,
                };
                if let Some(n) = slot.and_then(|s| own.get_mut(s)) {
                    *n = n.saturating_add(u64::from(e.count));
                }
            }
        }
        let [setups, effects, unmounts, bindings] = own;
        record.set_count(Count::Setups, setups);
        record.set_count(Count::Effects, effects);
        record.set_count(Count::Unmounts, unmounts);
        record.set_count(Count::BindingsRan, bindings);
        if let Ok(acc) = f.acc.try_borrow() {
            record.cause_bits = acc.cause_bits;
            record.inputs = acc.inputs;
            record.first_input_seq = acc.first_input_seq;
            record.set_count(Count::Writes, acc.writes);
            record.set_top_writes(acc.top());
            record.t0_ns = acc.first_mark_ns.map_or(end.grant_ns, |m| m.max(end.grant_ns));
            record.set_time(UiTime::Input, acc.input_ns);
            record.set_time(UiTime::TimersMail, acc.timers_mail_ns);
        }
        let times = [
            (UiTime::Effects, effects_ns),
            (UiTime::Build, end.build_ns),
            (UiTime::Bindings, bindings_ns),
            (UiTime::Shape, shape_ns),
            (UiTime::Layout, end.layout_ns),
            (UiTime::Paint, end.paint_ns),
            (UiTime::Commit, end.commit_ns),
            (UiTime::Forgiven, end.forgiven_ns),
        ];
        for (t, ns) in times {
            record.set_time(t, ns);
        }
        if drawn && let Ok(mut d) = f.detectors.try_borrow_mut() {
            d.finish(&mut record, &frame.entries);
        }
        frame.record = record;
        frame.timed = f.profiler.timed();
        frame.shared = f.profiler.shared();
        frame.touches = f.profiler.touches();
        frame.folded = f.profiler.folded();
        let detach = match (f.out.try_borrow_mut(), f.scratch.try_borrow_mut()) {
            (Ok(mut out), Ok(mut scratch)) => match out.as_mut() {
                Some(o) => f
                    .acc
                    .try_borrow()
                    .is_ok_and(|acc| !o.write(&record, &frame.entries, &mut scratch, &acc.handled(), record.t0_ns)),
                None => false,
            },
            _ => false,
        };
        if detach && let Ok(mut out) = f.out.try_borrow_mut() {
            // The consumer is gone: nothing more is written.
            drop(out.take());
        }
        f.profiler.reset();
        if let Ok(mut acc) = f.acc.try_borrow_mut() {
            acc.restart(number);
            // The rest of a turn that drew is that frame's (`resolve`).
            acc.drew = drawn && f.turn_on.get();
        }
    }
}

/// Every UI time is set by [`end_frame`] (shape from its ops, timers and
/// mail from the deliveries', D334).
const _: () = assert!(UI_TIMES.len() == 10);

/// Resolve a recorded component path for devtools when profiling is enabled.
pub(crate) fn site_path(site: Site) -> String {
    on!(|f| f.sites.borrow().path(site)).unwrap_or_default()
}

/// Whether `site` is shown as `label` (tests).
#[cfg(test)]
pub(crate) fn site_labelled(site: Site, label: &str) -> bool {
    site_name(site).is_some_and(|name| name.name() == label)
}

/// The name of `site` (tests).
#[cfg(test)]
pub(crate) fn site_name(site: Site) -> Option<super::site::SiteName> {
    on!(|f| f.sites.borrow().name(site)).flatten()
}

/// Break the live path for the referee (tests): `broken` keys, orders or
/// caps sites as a wrong interner would, and `cap` lowers [`MAX_SITES`].
#[cfg(test)]
pub(crate) fn break_sites(broken: Option<super::site::Broken>, cap: Option<usize>) {
    FIELD
        .try_with_arena(|f| {
            let mut sites = f.sites.borrow_mut();
            sites.broken = broken;
            sites.cap = cap.unwrap_or(super::site::MAX_SITES);
        })
        .ok();
}

/// How many sites are named now (tests): what the cap counts.
#[cfg(test)]
pub(crate) fn sites_named() -> usize {
    on!(|f| f.sites.borrow().named()).unwrap_or_default()
}

/// The sites whose parent is `parent`, with their names (tests): the trie
/// as the field data sends it.
#[cfg(test)]
pub(crate) fn site_children(parent: Site) -> Vec<(Site, super::site::SiteName)> {
    on!(|f| {
        f.sites
            .borrow()
            .since(0)
            .filter(|&(site, up, _)| up == parent && site != Site::ROOT)
            .map(|(site, _, name)| (site, name))
            .collect()
    })
    .unwrap_or_default()
}

/// The codes of `site`'s path from the root (tests): what an aggregation
/// keys on, comparable across sessions (D395).
#[cfg(test)]
pub(crate) fn site_codes(site: Site) -> Vec<u64> {
    on!(|f| {
        let sites = f.sites.borrow();
        let mut codes = Vec::new();
        let mut at = Some(site);
        while let Some(s) = at.filter(|&s| s != Site::ROOT && codes.len() <= sites.len()) {
            codes.push(sites.name(s).map_or(0, |n| n.code()));
            at = sites.parent(s);
        }
        codes.reverse();
        codes
    })
    .unwrap_or_default()
}

pub(crate) fn name_of(cause: Cause) -> Option<Name> {
    on!(|f| f.names.try_borrow().ok()?.get(NameId::from_raw(cause.id()))).flatten()
}

#[cfg(test)]
pub(crate) fn faults() -> super::span::Faults {
    on!(|f| f.profiler.faults()).unwrap_or_default()
}

#[cfg(test)]
pub(crate) fn depth() -> usize {
    on!(|f| f.profiler.depth()).unwrap_or_default()
}

/// The thread's spans read `now` from here on (a test's own clock; `None`,
/// the real one).
#[cfg(any(test, feature = "testing"))]
pub(crate) fn set_span_clock(now: Option<fn() -> u64>) {
    FIELD.try_with_arena(|f| f.profiler.set_clock(now)).ok();
}

/// Whether this thread's spans read a test's scripted clock: a layout pass
/// then keeps its work on this thread (`layout::engine::attr::scripted`).
pub(crate) fn span_clock_scripted() -> bool {
    FIELD.try_with_arena(|f| f.profiler.scripted()).unwrap_or(false)
}

/// Break the live path for the referee: short turns that changed nothing
/// keep their time for a later frame (tests).
#[cfg(test)]
pub(crate) fn keep_idle_mail(keep: bool) {
    FIELD.try_with_arena(|f| f.keep_idle_mail.set(keep)).ok();
}

/// Whether an input is being routed.
#[cfg(test)]
fn routing() -> bool {
    on!(|f| f.input.get().is_some()).unwrap_or_default()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod pages_tests;

#[cfg(test)]
mod turn_tests;
