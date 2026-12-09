//! Pending input chains. Grants, failed draws and waiting presents transfer a
//! chain by its endpoints. Only insertion and final delivery visit its members.

use crate::observe::PresentInput;
pub(super) const CAPACITY: usize = 4096;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Chain {
    head: Option<usize>,
    tail: Option<usize>,
}

#[derive(Debug)]
struct Entry {
    member: PresentInput,
    next: Option<usize>,
}

#[derive(Debug)]
pub(super) struct Members {
    entries: Vec<Entry>,
    free: Option<usize>,
    gathered: Vec<PresentInput>,
}

impl Members {
    pub(super) fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
            free: None,
            gathered: Vec::with_capacity(capacity),
        }
    }

    pub(super) fn attach(&mut self) {
        self.entries.reserve_exact(CAPACITY.saturating_sub(self.entries.len()));
        self.gathered
            .reserve_exact(CAPACITY.saturating_sub(self.gathered.len()));
    }

    pub(super) fn add(&mut self, chain: &mut Chain, member: PresentInput) {
        let entry = Entry { member, next: None };
        let index = if let Some(index) = self.free {
            let Some(slot) = self.entries.get_mut(index) else {
                return;
            };
            self.free = slot.next;
            *slot = entry;
            index
        } else {
            let index = self.entries.len();
            if index == self.entries.capacity() {
                // Span still counts this input. Delivery detects the mismatch
                // and drops the complete present with an explicit loss count.
                return;
            }
            self.entries.push(entry);
            index
        };
        self.append(
            chain,
            Chain {
                head: Some(index),
                tail: Some(index),
            },
        );
    }

    pub(super) fn append(&mut self, chain: &mut Chain, other: Chain) {
        if other.head.is_none() {
            return;
        }
        if let Some(last) = chain.tail.and_then(|i| self.entries.get_mut(i)) {
            last.next = other.head;
        } else {
            chain.head = other.head;
        }
        chain.tail = other.tail;
    }

    pub(super) fn take(&mut self, chain: Chain, expected: u32) -> Option<&[PresentInput]> {
        self.gathered.clear();
        let mut next = chain.head;
        while let Some(index) = next {
            let entry = self.entries.get_mut(index)?;
            self.gathered.push(entry.member);
            next = entry.next;
            entry.next = self.free;
            self.free = Some(index);
        }
        (usize::try_from(expected).ok() == Some(self.gathered.len())).then_some(&self.gathered)
    }
}
