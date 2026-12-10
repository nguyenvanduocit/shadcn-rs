//! Where a frame's retired instructions go, by phase (STEADY-INSTR, D333).
//!
//! The bench's `best_instructions` is the whole process over a steady frame
//! ([`crate::instructions`]), so it says how much a frame costs and not where.
//! A sampler is unavailable on a machine without developer tools, so the
//! frame's phases mark themselves: [`mark`] charges what the counter read
//! since the last mark to the phase that was running, and names the next.
//! Marks are only in `testing` builds and do nothing until [`arm`] is called
//! on this thread. Each mark reads the counter once: what a mark costs is
//! measured at [`arm`] and taken off each interval, so an interval holds what
//! its phase ran.
//!
//! A phase is a name; [`Spent::phases`] lists them in the order the frame
//! first reached them.

use std::cell::RefCell;

use crate::instructions::Instructions;

/// What one phase ran.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Phase {
    /// The phase's name.
    pub name: &'static str,
    /// Instructions retired in it, the marks' own cost taken off.
    pub instructions: u64,
    /// Times it ran.
    pub marks: u64,
}

/// What [`take`] returns.
#[derive(Clone, Debug, Default)]
pub struct Spent {
    /// Every phase marked, in the order first reached.
    pub phases: Vec<Phase>,
    /// What one mark costs: taken off each interval.
    pub per_mark: u64,
}

impl Spent {
    /// The instructions `name` ran.
    #[must_use]
    pub fn of(&self, name: &str) -> u64 {
        self.phases
            .iter()
            .find(|p| p.name == name)
            .map_or(0, |p| p.instructions)
    }

    /// How many times `name` ran.
    #[must_use]
    pub fn marks_of(&self, name: &str) -> u64 {
        self.phases.iter().find(|p| p.name == name).map_or(0, |p| p.marks)
    }

    /// Instructions in every phase.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.phases.iter().fold(0, |a, p| a.saturating_add(p.instructions))
    }
}

struct Probe {
    counter: Instructions,
    last: u64,
    current: &'static str,
    per_mark: u64,
    into: Vec<Phase>,
}

impl Probe {
    /// Charge what ran since the last mark to the running phase, less one
    /// mark's cost; the raw count is what a calibration reads.
    fn step(&mut self, next: &'static str) -> u64 {
        let now = self.counter.read().unwrap_or(self.last);
        let raw = now.saturating_sub(self.last);
        let spent = raw.saturating_sub(self.per_mark);
        let current = self.current;
        match self.into.iter_mut().find(|p| p.name == current) {
            Some(p) => {
                p.instructions = p.instructions.saturating_add(spent);
                p.marks = p.marks.saturating_add(1);
            }
            None => self.into.push(Phase {
                name: current,
                instructions: spent,
                marks: 1,
            }),
        }
        self.current = next;
        self.last = now;
        raw
    }
}

crate::engine_local! {
    [Shared("a test's instruction probe: read only by the thread that armed it")] static PROBE: RefCell<Option<Probe>> =
        const { RefCell::new(None) };
}

/// The phase a frame is in while no mark names one.
pub const OUTSIDE: &str = "outside";

/// Count this thread's frames by phase from now, until [`take`].
///
/// # Errors
/// Why the counter is unavailable on this machine.
pub fn arm() -> Result<(), String> {
    let mut probe = Probe {
        counter: Instructions::start()?,
        last: 0,
        current: OUTSIDE,
        per_mark: 0,
        into: Vec::new(),
    };
    // One mark's cost: the least a mark right after a mark retires.
    probe.step(OUTSIDE);
    probe.per_mark = (0..64).map(|_| probe.step(OUTSIDE)).min().unwrap_or_default();
    probe.into.clear();
    PROBE.with_borrow_mut(|p| *p = Some(probe));
    Ok(())
}

/// Charge the instructions since the last mark to the phase running, and
/// start `next`. Nothing when the thread is not counting.
pub fn mark(next: &'static str) {
    PROBE.with_borrow_mut(|p| {
        if let Some(probe) = p.as_mut() {
            probe.step(next);
        }
    });
}

/// Stop counting and hand over what each phase ran since [`arm`].
#[must_use]
pub fn take() -> Spent {
    mark(OUTSIDE);
    PROBE
        .with_borrow_mut(Option::take)
        .map(|p| Spent {
            phases: p.into,
            per_mark: p.per_mark,
        })
        .unwrap_or_default()
}
