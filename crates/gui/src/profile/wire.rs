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

/// What a frame gathers besides its tally, reset at its end.
#[derive(Debug)]
struct Acc {
    writes: u64,
    inputs: u32,
    first_input_seq: u32,
    seqs: [u32; super::pool::HANDLED_MAX],
    cause_bits: u16,
    input_ns: u64,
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
        self.first_mark_ns = match (self.first_mark_ns, other.first_mark_ns) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
    }

    /// Whether it gathered nothing.
    fn is_empty(&self) -> bool {
        self.writes == 0 && self.inputs == 0 && self.cause_bits == 0 && self.first_mark_ns.is_none()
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
    on: Cell<bool>,
    pub(super) profiler: Profiler,
    /// The window whose gathering is live.
    window: Cell<u64>,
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
            on: Cell::new(true),
            profiler: Profiler::new(),
            window: Cell::new(0),
            parked: RefCell::new(Vec::new()),
            sites: RefCell::new(Sites::new()),
            names: RefCell::new(Names::default()),
            pages: RefCell::new(Pages::default()),
            row_flags: Cell::new(0),
            site: Cell::new(Site::ROOT),
            cause: Cell::new(Cause::UNKNOWN),
            input: Cell::new(None),
            handler: Cell::new(false),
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
        if !self.on.get() || crate::engine::forking() {
            // Off, nothing is gathered ([`set_on`] emptied it all); a
            // fork's profile is dropped with it: neither keeps windows apart.
            self.window.set(salt);
            return;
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
            *slot.acc = Acc::default();
        }
    }

    /// Drop everything gathered, live and parked (buffers kept).
    fn clear(&self) {
        if let Ok(mut d) = self.detectors.try_borrow_mut() {
            d.clear();
        }
        self.binding.set(None);
        self.profiler.reset();
        if let Ok(mut acc) = self.acc.try_borrow_mut() {
            **acc = Acc::default();
        }
        if let Ok(mut parked) = self.parked.try_borrow_mut() {
            for p in parked.iter_mut() {
                p.detectors.clear();
                p.held.clear();
                *p.acc = Acc::default();
                // A claim made before the switch would outlive its token,
                // whose drop does nothing while off.
                p.pages.reset();
            }
        }
        if let Ok(mut pages) = self.pages_now.try_borrow_mut() {
            pages.reset();
        }
        self.page.set(Page::NONE);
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

/// The session's real clock, nanoseconds: what spans and the frame's
/// work start read (never the frame clock a UI turn pins).
pub(crate) fn real_ns() -> u64 {
    crate::clock::nanos(std::time::Instant::now())
}

/// Switch this thread's profile on or off (D300's "telemetry off"):
/// either way what was gathered so far is dropped, so a record never
/// mixes what ran on with what ran off.
pub(crate) fn set_on(on_: bool) {
    FIELD
        .try_with_arena(|f| {
            if f.on.replace(on_) != on_ {
                f.clear();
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
            }
            if let Ok(mut parked) = f.parked.try_borrow_mut() {
                parked.retain(|p| p.salt != salt);
            }
        })
        .ok();
}

/// Attach a pool's UI side: the interners so far are sent first.
pub(crate) fn attach(out: Out) {
    FIELD
        .try_with_arena(|f| {
            if let Ok(mut slot) = f.out.try_borrow_mut() {
                *slot = Some(out);
            }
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
    on!(|f| {
        let (site, grew) = match f.sites.try_borrow_mut() {
            Ok(mut sites) => {
                let before = sites.len();
                let site = sites.intern(parent, name);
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
    /// The input routed before, and when this one started; `None` off.
    prev: Option<(Option<Cause>, u64)>,
}

impl Drop for Routing {
    fn drop(&mut self) {
        let Some((prev, start)) = self.prev else { return };
        let took = real_ns().saturating_sub(start);
        FIELD
            .try_with_arena(|f| {
                f.input.set(prev);
                if let Ok(mut acc) = f.acc.try_borrow_mut() {
                    acc.input_ns = acc.input_ns.saturating_add(took);
                }
            })
            .ok();
    }
}

/// Route an input of `kind`: its sequence is the thread's next.
pub(crate) fn input(kind: InputKind) -> Routing {
    let prev = on!(|f| {
        let start = real_ns();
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
        }
        (f.input.replace(Some(Cause::input(kind, seq))), start)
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
/// guard drops: what it writes is caused by the delivery, and the frame's
/// causes name it.
fn deliver(f: &Field, site: Site, cause: Cause) -> Within {
    if let Ok(mut acc) = f.acc.try_borrow_mut() {
        acc.cause_bits |= cause.kind().bit();
        if acc.first_mark_ns.is_none() {
            acc.first_mark_ns = Some(real_ns());
        }
    }
    enter_with(f, site, cause, None)
}

/// A value is delivered to the handler of the mailbox made at `site`.
pub(crate) fn mail(site: Site) -> Within {
    on!(|f| deliver(f, site, Cause::mail(site))).unwrap_or(Within::NONE)
}

/// A due timer owned by `owner` runs (`clock::run_timer`, inside its
/// window): named by its owner's site.
pub(crate) fn timer(owner: Option<crate::reactive::OwnerId>) -> Within {
    on!(|f| {
        let site = owner.map_or(Site::ROOT, crate::reactive::OwnerId::site);
        deliver(f, site, Cause::timer(site))
    })
    .unwrap_or(Within::NONE)
}

/// What `app` knows of a frame as it ends, for its record.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FrameEnd {
    pub(crate) window_px: u64,
    pub(crate) window: u16,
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
            window_px: 0,
            window: 0,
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
    let done = on!(|f| {
        f.flush_binding();
        f.absorb_thread();
        let mut record = FrameRecord {
            window: end.window,
            frame: end.frame,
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
        if let Ok(mut d) = f.detectors.try_borrow_mut() {
            d.finish(&mut record, &frame.entries, end.window_px);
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
            **acc = Acc::default();
        }
    });
    if done.is_none() {
        *frame = super::Frame::default();
    }
}

/// Every UI time is set by [`end_frame`] but shape and timers-mail (FIELD-ATTR's, the gate's).
const _: () = assert!(UI_TIMES.len() == 10);

#[cfg(test)]
pub(crate) fn site_path(site: Site) -> String {
    on!(|f| f.sites.borrow().path(site)).unwrap_or_default()
}

#[cfg(test)]
pub(crate) fn name_of(cause: Cause) -> Option<Name> {
    on!(|f| f.names.borrow().get(NameId::from_raw(cause.id()))).flatten()
}

#[cfg(test)]
pub(crate) fn faults() -> super::span::Faults {
    on!(|f| f.profiler.faults()).unwrap_or_default()
}

#[cfg(test)]
pub(crate) fn depth() -> usize {
    on!(|f| f.profiler.depth()).unwrap_or_default()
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
