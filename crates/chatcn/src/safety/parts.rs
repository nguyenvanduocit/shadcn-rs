//! What the Safety elements share: the answer to an action the app takes (a stop, an undo, a revoke, a report),
//! the one timer of a behaviour, a windowed list of rows, a polite announcer, and the chrome from the other
//! categories' homes.

use std::fmt;

use gui::list::{ListState, virtual_each};
use gui::prelude::*;
use gui::{Computed, Div, Signal};

// The chrome, the timer and the guards every category shares have one home each.
pub(crate) use crate::agents::parts::Latest;
pub(crate) use crate::computer_use::parts::announcer;
pub(crate) use crate::generative_ui::parts::Timer;
pub(crate) use crate::evals::scores_parts::{OnePress, sr_text};
pub(crate) use crate::observability::parts::{col, glyph, row};

/// Where an action sent to the app stands.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Pending<T> {
    /// Not sent.
    Idle,
    /// Sent as attempt `n`; waiting for the answer.
    Busy(u64),
    /// Done, with what the app answered.
    Done(T),
    /// Failed: what happened.
    Failed(String),
}

impl<T> Default for Pending<T> {
    fn default() -> Self {
        Self::Idle
    }
}

impl<T> Pending<T> {
    /// Whether it waits for its answer.
    pub(crate) const fn busy(&self) -> bool {
        matches!(self, Self::Busy(_))
    }

    /// What went wrong, when it failed.
    pub(crate) fn error(&self) -> Option<String> {
        match self {
            Self::Failed(e) => Some(e.clone()),
            _ => None,
        }
    }
}

/// The answer to one action sent to the app: [`Self::done`] or [`Self::failed`], once, now or later. An answer to an
/// older attempt, one the element has let go (a cancel, a close), or one after the element is gone is dropped.
pub struct Reply<T: 'static> {
    state: Signal<Pending<T>>,
    attempt: u64,
}

impl<T: 'static> Clone for Reply<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Reply<T> {}

impl<T: 'static> fmt::Debug for Reply<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reply").field("attempt", &self.attempt).finish()
    }
}

impl<T: Clone + PartialEq + 'static> Reply<T> {
    /// Start the attempt after the last on `state`, and the reply that answers it.
    pub(crate) fn start(state: Signal<Pending<T>>, attempts: Signal<u64>) -> Self {
        let attempt = attempts.get_untracked().saturating_add(1);
        attempts.set(attempt);
        state.set(Pending::Busy(attempt));
        Self { state, attempt }
    }

    fn answer(self, to: Pending<T>) {
        if self.is_pending() {
            self.state.set(to);
        }
    }

    /// It went through; `value` is what the element shows of it (a receipt).
    pub fn done(self, value: T) {
        self.answer(Pending::Done(value));
    }

    /// It failed; `message` says what happened, shown beside a way to try again.
    pub fn failed(self, message: impl Into<String>) {
        self.answer(Pending::Failed(message.into()));
    }

    /// Whether this attempt still waits for its answer.
    #[must_use]
    pub fn is_pending(self) -> bool {
        self.state.is_alive() && self.state.with_untracked(|s| *s == Pending::Busy(self.attempt))
    }
}

/// The rows of `rows`, windowed (only those in view are built), keyed by `key`, sized by their rows up to `max`
/// pixels. A row reads its item through the `Computed` it is given, which follows the row's place in the data.
pub(crate) fn windowed<T: Clone + PartialEq + Default + 'static>(
    estimate: f32,
    max: f32,
    rows: Computed<Vec<T>>,
    key: impl Fn(&T) -> String + 'static,
    view: impl Fn(Computed<T>) -> Div + 'static,
) -> Div {
    let list = ListState::new(estimate);
    list.fit_rows(Some(max));
    virtual_each(
        &list,
        move || u64::try_from(rows.with(Vec::len)).unwrap_or(u64::MAX),
        move |i| {
            rows.with(|r| {
                let k = usize::try_from(i).ok().and_then(|i| r.get(i)).map(&key).unwrap_or_default();
                gui::key_of(&k)
            })
        },
        move |row| {
            let item = Computed::new(move || {
                let at = usize::try_from(row.index()).unwrap_or(usize::MAX);
                rows.with(|r| r.get(at).cloned()).unwrap_or_default()
            });
            view(item)
        },
    )
}

/// `n` of something, with the plural when `n` is not one (`1 agent`, `2 agents`).
pub(crate) fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Names in a line: `A`, `A and B`, `A, B and C`, and past `max` names `A, B, C and 2 more`.
pub(crate) fn names(all: &[String], max: usize) -> String {
    let max = max.max(1);
    match all {
        [] => String::new(),
        [a] => a.clone(),
        _ if all.len() > max => {
            let shown = all.get(..max).unwrap_or(all).join(", ");
            format!("{shown} and {} more", all.len().saturating_sub(max))
        }
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// A coordinate from a count (exact up to 65,535; larger counts are past any drawn size).
pub(crate) fn fcount(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_join_and_cut_with_a_count() {
        let n = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(names(&n(&[]), 3), "");
        assert_eq!(names(&n(&["Mail"]), 3), "Mail");
        assert_eq!(names(&n(&["Mail", "Drive"]), 3), "Mail and Drive");
        assert_eq!(names(&n(&["A", "B", "C"]), 3), "A, B and C");
        assert_eq!(names(&n(&["A", "B", "C", "D", "E"]), 3), "A, B, C and 2 more");
    }

    #[test]
    fn counts_take_the_plural() {
        assert_eq!(count(1, "agent", "agents"), "1 agent");
        assert_eq!(count(3, "agent", "agents"), "3 agents");
    }
}
