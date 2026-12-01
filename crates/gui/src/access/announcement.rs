//! Window-owned speech and the AccessKit delta each reader has received.
use std::cell::RefCell;
use std::rc::{Rc, Weak};

use accesskit::{Node, NodeId, Role};

use crate::{clock, engine, focus, reactive};

/// Shared, immutable announcement text.
pub type SharedString = Rc<str>;

/// How urgently assistive technology should speak an announcement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    /// Announce when assistive technology next has an opportunity.
    Polite,
    /// Request an immediate announcement that can interrupt current speech.
    Assertive,
}

// Tag 3 is outside the retained-node domains and the text-run domain.
pub(super) const REGIONS: [NodeId; 2] = [NodeId(3 << 62), NodeId((3 << 62) + 1)];
const LIFETIME: std::time::Duration = std::time::Duration::from_secs(7);

struct Entry {
    id: NodeId,
    owner: Option<reactive::OwnerId>,
    text: SharedString,
    label: Option<SharedString>,
    live: Live,
    timer: clock::TimerId,
    revision: u64,
}

#[derive(Default)]
pub(crate) struct Speech {
    entries: Vec<Entry>,
    owners: foldhash::HashSet<reactive::OwnerId>,
    next: u64,
    /// Highest identity the adapter has received. Its label is sealed.
    published: u64,
    revision: u64,
    wake: bool,
    // A user timer's captured handle can drop while the clock is borrowed.
    // Retire its timer from the window's next idle turn.
    cancelled: Vec<clock::TimerId>,
}

impl Speech {
    pub(crate) fn close() {
        if let Some(queue) = focus::speech_queue() {
            *queue.borrow_mut() = Self::default();
        }
    }

    fn changed(&mut self) {
        self.revision = self.revision.checked_add(1).unwrap_or_else(|| engine::exhausted_ids());
        self.wake = true;
    }

    pub(crate) fn idle(&mut self) {
        if engine::forking() {
            return;
        }
        for timer in self.cancelled.drain(..) {
            clock::cancel(timer);
        }
    }

    pub(crate) fn pending(&self) -> bool {
        !engine::forking() && self.wake
    }

    fn remove_owner(&mut self, owner: reactive::OwnerId) {
        self.owners.remove(&owner);
        let old = self.entries.len();
        self.entries.retain(|entry| {
            if entry.owner == Some(owner) {
                self.cancelled.push(entry.timer);
                return false;
            }
            true
        });
        if old != self.entries.len() {
            self.changed();
        }
    }

    fn withdraw(&mut self, id: NodeId) -> Option<clock::TimerId> {
        let i = self.entries.binary_search_by_key(&id, |e| e.id).ok()?;
        self.changed();
        Some(self.entries.remove(i).timer)
    }
}

struct Withdrawal {
    queue: Weak<RefCell<Speech>>,
    id: NodeId,
}

impl engine::Ending for Withdrawal {
    fn end(self) {
        if let Some(queue) = self.queue.upgrade() {
            let mut q = queue.borrow_mut();
            if let Some(timer) = q.withdraw(self.id) {
                q.cancelled.push(timer);
            }
        }
    }
}

/// A queued announcement. Dropping it withdraws the message.
#[must_use]
pub struct Announcement(Option<engine::Ends<Withdrawal>>);

impl Announcement {
    /// Set the provider name before publication. A late change is ignored and diagnosed in debug builds.
    pub fn label(self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        if !engine::forking()
            && let Some(h) = &self.0
            && let Some(queue) = h.queue.upgrade()
        {
            let mut q = queue.borrow_mut();
            if h.id.0 <= q.published {
                #[cfg(debug_assertions)]
                eprintln!("gui: Announcement::label called after publication; the spoken label is sealed");
                return self;
            }
            if let Ok(i) = q.entries.binary_search_by_key(&h.id, |e| e.id)
                && let Some(entry) = q.entries.get_mut(i)
                && entry.label.as_deref() != Some(&*label)
            {
                entry.revision = entry.revision.checked_add(1).unwrap_or_else(|| engine::exhausted_ids());
                entry.label = Some(label);
                q.changed();
            }
        }
        self
    }
}

/// Queue speech in the current window until drop, owner disposal or expiry.
pub fn announce(text: impl Into<SharedString>, politeness: Live) -> Announcement {
    if reactive::owner_disposed() {
        return Announcement(None);
    }
    let Some(queue) = focus::speech_queue() else {
        return Announcement(None);
    };
    let owner = reactive::owner();
    let text = text.into();
    if owner != reactive::owner() || focus::in_closed_window() {
        return Announcement(None);
    }
    let mut q = queue.borrow_mut();
    q.next = q
        .next
        .max(REGIONS[1].0)
        .checked_add(1)
        .unwrap_or_else(|| engine::exhausted_ids());
    let id = NodeId(q.next);
    q.changed();
    let revision = q.revision;
    let weak = Rc::downgrade(&queue);
    let at_timeout = weak.clone();
    let timer = reactive::detached(|| {
        clock::after(LIFETIME, move || {
            if !engine::forking()
                && let Some(q) = at_timeout.upgrade()
            {
                q.borrow_mut().withdraw(id);
            }
        })
    });
    q.entries.push(Entry {
        id,
        owner,
        text,
        label: None,
        live: politeness,
        timer,
        revision,
    });
    if let Some(owner) = owner
        && q.owners.insert(owner)
    {
        let queue = weak.clone();
        reactive::on_release(move || {
            if !engine::forking()
                && let Some(q) = queue.upgrade()
            {
                q.borrow_mut().remove_owner(owner);
            }
        });
    }
    Announcement(Some(engine::Ends::new(Withdrawal { queue: weak, id })))
}

#[derive(Default, PartialEq)]
pub(super) struct Sent {
    /// Live readers admit one addition per delta. A full inspection has no limit.
    pub(super) through: Option<u64>,
    revision: u64,
    lanes: [Vec<(NodeId, u64)>; 2],
}

impl Sent {
    pub(super) fn admit_next(&mut self, q: &mut Speech, initial: bool) {
        if initial {
            // Install the live regions before dispatching additions into them.
            self.through = Some(0);
            q.wake = !q.entries.is_empty();
            return;
        }
        let last = self.through.unwrap_or(0);
        let next = q.entries.partition_point(|e| e.id.0 <= last);
        let id = q.entries.get(next).map_or(last, |e| e.id.0);
        self.through = Some(id);
        q.published = q.published.max(id);
        q.wake = q.entries.last().is_some_and(|e| e.id.0 > id);
    }

    pub(super) fn update(&mut self, full: bool, nodes: &mut Vec<(NodeId, Node)>) -> usize {
        let queue = focus::speech_queue();
        let q = queue.as_ref().map(|q| q.borrow());
        let revision = q.as_ref().map_or(0, |q| q.revision);
        let entries = q.as_ref().map_or(&[][..], |q| q.entries.as_slice());
        let entries = if let Some(last) = self.through {
            entries.split_at(entries.partition_point(|e| e.id.0 <= last)).0
        } else {
            entries
        };
        if full || revision != self.revision || self.lanes.iter().map(Vec::len).sum::<usize>() != entries.len() {
            let regions = [
                (Live::Polite, accesskit::Live::Polite),
                (Live::Assertive, accesskit::Live::Assertive),
            ];
            for ((previous, region_id), (live, priority)) in self.lanes.iter_mut().zip(REGIONS).zip(regions) {
                let mut next = Vec::new();
                for e in entries.iter().filter(|e| e.live == live) {
                    next.push((e.id, e.revision));
                    if full || previous.binary_search(&(e.id, e.revision)).is_err() {
                        let mut child = Node::new(Role::Group);
                        child.set_label(match e.label.as_deref().filter(|s| !s.is_empty()) {
                            Some(label) => format!("{label} {}", e.text),
                            None => e.text.to_string(),
                        });
                        nodes.push((e.id, child));
                    }
                }
                if full || !next.iter().map(|e| e.0).eq(previous.iter().map(|e| e.0)) {
                    let mut region = Node::new(Role::Log);
                    region.set_live(priority);
                    region.set_children(next.iter().map(|e| e.0).collect::<Vec<_>>());
                    nodes.push((region_id, region));
                }
                *previous = next;
            }
            self.revision = revision;
        }
        REGIONS.len().saturating_add(entries.len())
    }
}
