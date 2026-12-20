use crate::geometry::Bounds;

/// One frame node a pass wrote in place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Changed {
    pub(crate) index: u32,
    /// Its box before.
    pub(crate) before: Bounds,
    /// Its look or content changed.
    pub(crate) repainted: bool,
    pub(crate) scroll_only: bool,
    pub(crate) interest_changed: bool,
}

/// Where a reader of the slot journal read up to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReadAt {
    epoch: u64,
    /// How many entries since the rebuild it read.
    at: usize,
    /// It has read a frame.
    read: bool,
}

/// What a reader of the slot journal reads since it last read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Since<'a, Entry> {
    /// The slot deltas since the reader's last cursor, in order.
    Logged(&'a [Entry]),
    /// The frame is new to this reader or began a new publication.
    Rebuilt,
    /// The same frame, but a trim dropped entries the reader had not read:
    /// it reads the whole frame.
    FellBehind,
}

pub(super) fn frame_epoch() -> u64 {
    static EPOCHS: crate::engine::IdKind = crate::engine::IdKind::new("frame epoch");
    crate::engine::unique_id(&EPOCHS)
}

impl ReadAt {
    fn read<'a, Entry>(&mut self, epoch: u64, dropped: usize, entries: &'a [Entry]) -> Since<'a, Entry> {
        let end = dropped.saturating_add(entries.len());
        let same = self.read && self.epoch == epoch && self.at <= end;
        let from = self.at.checked_sub(dropped);
        *self = Self {
            epoch,
            at: end,
            read: true,
        };
        if !same {
            return Since::Rebuilt;
        }
        match from.and_then(|at| entries.get(at..)) {
            Some(changes) => Since::Logged(changes),
            None => Since::FellBehind,
        }
    }
}

mod slot_journal {
    use super::{Bounds, ReadAt, Since};
    use crate::geometry::NodeId;
    use crate::layout::identity::Slot;

    /// A delta names the full slot, including its generation. Removal keeps
    /// the old node and box for readers that run after the slot is retired.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) enum SlotChange {
        Inserted(Slot),
        Removed {
            slot: Slot,
            parent: Option<Slot>,
            id: NodeId,
            before: Bounds,
            what: Option<crate::inspect::What>,
        },
        Moved {
            slot: Slot,
            previous_parent: Option<Slot>,
        },
        Changed {
            slot: Slot,
            before: Bounds,
            repainted: bool,
            scroll_only: bool,
            interest_changed: bool,
        },
    }

    impl SlotChange {
        pub(crate) fn slot(self) -> Slot {
            match self {
                Self::Inserted(slot)
                | Self::Removed { slot, .. }
                | Self::Moved { slot, .. }
                | Self::Changed { slot, .. } => slot,
            }
        }
    }

    #[derive(Clone, Debug)]
    pub(crate) struct SlotChanges {
        epoch: u64,
        dropped: usize,
        log: Vec<SlotChange>,
        reported: Option<usize>,
        pending_report: Vec<SlotChange>,
    }

    impl Default for SlotChanges {
        fn default() -> Self {
            Self {
                epoch: super::frame_epoch(),
                dropped: 0,
                log: Vec::new(),
                reported: None,
                pending_report: Vec::new(),
            }
        }
    }

    impl SlotChanges {
        pub(crate) fn end(&self) -> usize {
            self.dropped.saturating_add(self.log.len())
        }

        #[cfg(test)]
        pub(crate) fn discarded(&self) -> usize {
            self.dropped
        }
        pub(crate) fn since(&self, cursor: &mut ReadAt) -> Since<'_, SlotChange> {
            cursor.read(self.epoch, self.dropped, &self.log)
        }

        pub(crate) fn push(&mut self, change: SlotChange) {
            self.log.push(change);
        }

        pub(crate) fn take_report(&mut self, changes: &mut Vec<SlotChange>) -> bool {
            changes.clear();
            let end = self.dropped.saturating_add(self.log.len());
            let previous = self.reported.replace(end);
            if previous.is_none() && self.dropped > 0 {
                return false;
            }
            changes.append(&mut self.pending_report);
            let start = previous.unwrap_or_default().saturating_sub(self.dropped);
            changes.extend_from_slice(self.log.get(start..).unwrap_or_default());
            true
        }

        /// Start a new publication after a cold rebuild or recovery.
        #[cfg(test)]
        pub(crate) fn reset(&mut self) {
            self.epoch = super::frame_epoch();
            self.dropped = 0;
            self.log.clear();
            self.pending_report.clear();
            self.reported = None;
        }

        pub(crate) fn trim(&mut self, live: usize) {
            let limit = live.saturating_mul(2).saturating_add(64);
            if self.log.len() > limit {
                let cut = self.log.len().saturating_sub(limit / 2);
                if let Some(reported) = self.reported {
                    let start = reported.saturating_sub(self.dropped);
                    self.pending_report
                        .extend_from_slice(self.log.get(start..cut).unwrap_or_default());
                }
                self.log.drain(..cut);
                self.dropped = self.dropped.saturating_add(cut);
            }
            // Leave room for the next pass to retire every live slot (a
            // hidden subtree) and make a small edit besides, so hiding
            // allocates alike at every size (D046 §3).
            let room = limit.saturating_add(live);
            if self.log.capacity() < room {
                self.log
                    .reserve_exact(room.saturating_add(64).saturating_sub(self.log.len()));
            }
        }
    }

    #[cfg(test)]
    #[test]
    fn frame_slot_journal_preserves_order_and_generation_across_reader_turns() {
        let mut table = crate::layout::identity::SlotTable::default();
        let old = table.insert(()).expect("first slot");
        let mut journal = SlotChanges::default();
        let mut paint = ReadAt::default();
        let mut access = ReadAt::default();
        assert_eq!(journal.since(&mut paint), Since::Rebuilt);
        assert_eq!(journal.since(&mut access), Since::Rebuilt);
        journal.push(SlotChange::Inserted(old));
        assert_eq!(journal.since(&mut paint), Since::Logged(&[SlotChange::Inserted(old)]));
        table.remove(old);
        let new = table.insert(()).expect("reused slot");
        let removed = SlotChange::Removed {
            slot: old,
            parent: None,
            id: NodeId::from_published(1).expect("fixture id"),
            before: Bounds::default(),
            what: None,
        };
        let moved = SlotChange::Moved {
            slot: new,
            previous_parent: None,
        };
        let changed = SlotChange::Changed {
            slot: new,
            before: Bounds::default(),
            repainted: true,
            scroll_only: false,
            interest_changed: false,
        };
        journal.push(removed);
        journal.push(SlotChange::Inserted(new));
        journal.push(moved);
        journal.push(changed);
        assert_ne!(new, old);
        assert_eq!(
            journal.since(&mut paint),
            Since::Logged(&[removed, SlotChange::Inserted(new), moved, changed])
        );
        assert_eq!(
            journal.since(&mut access),
            Since::Logged(&[
                SlotChange::Inserted(old),
                removed,
                SlotChange::Inserted(new),
                moved,
                changed
            ])
        );
        for _ in 0..100 {
            journal.push(changed);
        }
        journal.trim(1);
        assert_eq!(journal.since(&mut paint), Since::FellBehind);
        assert_eq!(journal.since(&mut paint), Since::Logged(&[]));
        assert_eq!(SlotChanges::default().since(&mut paint), Since::Rebuilt);
        assert_eq!(journal.since(&mut paint), Since::Rebuilt);
        journal.reset();
        journal.push(SlotChange::Inserted(new));
        assert_eq!(journal.since(&mut paint), Since::Rebuilt);
        assert_eq!(journal.since(&mut paint), Since::Logged(&[]));
    }
}

pub(crate) use slot_journal::{SlotChange, SlotChanges};
