//! What a text field's edits replaced, to undo and redo them. Pure: the text
//! belongs to [`super::TextEdit`], which records each replacement here and
//! applies the ones handed back.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

/// An edit this soon after the last one continues its step.
const JOIN: Duration = Duration::from_secs(1);

/// The most text the steps hold together; the oldest go first.
const MOST_BYTES: usize = 4 * 1024 * 1024;

/// A selection: its anchor and its caret.
pub(super) type Ends = (usize, usize);

/// One undo step: `removed` stood at `at` where `inserted` stands now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Step {
    pub at: usize,
    pub removed: String,
    pub inserted: String,
    /// The selection before the step and after it.
    pub before: Ends,
    pub after: Ends,
}

impl Step {
    fn bytes(&self) -> usize {
        self.removed.len().saturating_add(self.inserted.len())
    }

    /// This step with `next`, made on the text this one left, as one step;
    /// `None` when the two do not touch.
    fn joined(&self, next: &Step) -> Option<Step> {
        let end = self.at.saturating_add(self.inserted.len());
        let next_end = next.at.saturating_add(next.removed.len());
        if next.at > end || next_end < self.at {
            return None;
        }
        // What `next` removed outside this step's text stood there before it.
        let front = next.removed.get(..self.at.saturating_sub(next.at))?;
        let back = next.removed.get(end.saturating_sub(next.at)..).unwrap_or_default();
        let kept = self.inserted.get(..next.at.saturating_sub(self.at))?;
        let rest = self
            .inserted
            .get(next_end.saturating_sub(self.at)..)
            .unwrap_or_default();
        Some(Step {
            at: self.at.min(next.at),
            removed: [front, &self.removed, back].concat(),
            inserted: [kept, &next.inserted, rest].concat(),
            before: self.before,
            after: next.after,
        })
    }
}

/// How a replacement counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Typed or deleted by a key: continues the last step when it follows on.
    Typed,
    /// A step of its own (a paste, a composition, an indent).
    Whole,
}

/// The steps made and the steps undone. Each is shared, so a copy of an edit
/// copies no text.
#[derive(Clone, Debug, Default)]
pub(super) struct History {
    done: VecDeque<Arc<Step>>,
    undone: Vec<Arc<Step>>,
    /// The text `done` holds, in bytes.
    bytes: usize,
    /// When the last step may still be continued until.
    open: Option<Duration>,
}

impl History {
    /// Record `step`, made at `now`.
    pub fn record(&mut self, step: Step, kind: Kind, now: Duration) {
        self.undone.clear();
        let follows = kind == Kind::Typed && self.open.is_some_and(|until| now <= until);
        // A line break ends its step, and starts none.
        let breaks = step.inserted.contains('\n');
        let last = self
            .done
            .back()
            .filter(|last| follows && !breaks && last.after == step.before);
        let joined = last.and_then(|last| last.joined(&step));
        let step = match joined {
            Some(joined) => {
                self.drop_last();
                joined
            }
            None => step,
        };
        self.open = (kind == Kind::Typed && !breaks).then(|| now.saturating_add(JOIN));
        // Typed and deleted again: nothing to undo, and nothing to continue.
        if step.removed == step.inserted {
            self.open = None;
            return;
        }
        self.bytes = self.bytes.saturating_add(step.bytes());
        self.done.push_back(Arc::new(step));
        while self.bytes > MOST_BYTES
            && let Some(oldest) = self.done.pop_front()
        {
            self.bytes = self.bytes.saturating_sub(oldest.bytes());
        }
    }

    /// The last step left the selection at `after`, not behind its text.
    pub fn ended_at(&mut self, after: Ends) {
        if let Some(last) = self.done.back_mut() {
            Arc::make_mut(last).after = after;
        }
    }

    fn drop_last(&mut self) -> Option<Arc<Step>> {
        let step = self.done.pop_back()?;
        self.bytes = self.bytes.saturating_sub(step.bytes());
        Some(step)
    }

    /// The last step, now undone: its caller puts `removed` back.
    pub fn undo(&mut self) -> Option<Arc<Step>> {
        let step = self.drop_last()?;
        self.open = None;
        self.undone.push(Arc::clone(&step));
        Some(step)
    }

    /// The step undone last, now done again: its caller puts `inserted` back.
    pub fn redo(&mut self) -> Option<Arc<Step>> {
        let step = self.undone.pop()?;
        self.open = None;
        self.bytes = self.bytes.saturating_add(step.bytes());
        self.done.push_back(Arc::clone(&step));
        Some(step)
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
}
