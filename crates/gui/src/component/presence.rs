//! The leaving list of a control node (ADR-0026, "Leaving"; K4d).
//!
//! A branch of `show` or `dynamic_view`, or a row of `each`, that leaves its
//! node's source and has an exit to play is not unmounted: it becomes an
//! [`Exit`] of its node, frozen (no binding, effect or hook of it runs),
//! inert, still painted, at the place it held. Its scope lives on. Its exit
//! ends either way it can:
//!
//! - **revived**: its identity comes back to the source before the exit
//!   ends; it is taken out of the list ([`Exits::revive_where`]) and is
//!   present again, the same instance with its state;
//! - **ended**: its exit played out; it is taken out ([`Exits::end_where`])
//!   and torn down, its cleanups run once.
//!
//! A node keeps any number of exits: `dynamic_view` going A→B→C while A and
//! B still leave holds two, clearing every toast holds them all. One slot
//! per node (Floem's `dyn_container`) is what loses a child.
//!
//! **Where an exit stands.** An exit keeps the place it held when it left:
//! it stands just before the identity that followed it then (present or
//! leaving), or last when nothing did. So the node's order, present rows and
//! exits together, is the present rows in source order with each exit put
//! back before what it stood before ([`Exits::order_into`]). This is React
//! Transition Group's `mergeChildMappings` rule, kept by identity rather than
//! recomputed from two key lists: an exit whose follower leaves too stays
//! before it, one whose follower ends or comes back elsewhere takes the
//! follower's own place ([`Exits::end_where`], [`Exits::revive_where`]).
//!
//! The list is a value: a cold frame takes the live node's state whole, the
//! ledger with it, and replays it (ADR-0026, "What a cold frame runs").
//! It holds no time and runs nothing: when an exit ends is motion's to say.

use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;

use crate::element::Element;

/// When the exits `out` declares, started at `since`, have all ended
/// (nanoseconds on the frame clock): the latest end of a fixed
/// [`crate::motion::MotionStyle::exit`] on any of its nodes, through
/// layers. `None` when none declares one that takes time (none, an endless
/// one, or one of no length): such a row is torn down at once.
pub(crate) fn exit_until(out: &[Element], since: u64) -> Option<u64> {
    let mut until: Option<u64> = None;
    let mut todo: Vec<&Element> = out.iter().collect();
    while let Some(el) = todo.pop() {
        if let Element::Deferred(d) = el {
            todo.push(&d.child);
            continue;
        }
        if let Some(end) = el
            .common()
            .and_then(|c| c.style.motion.as_deref())
            .and_then(|m| m.exit_end(since))
            .filter(|&end| end > since)
        {
            until = Some(until.map_or(end, |u| u.max(end)));
        }
        if let Some(kids) = el.kids() {
            todo.extend(kids);
        }
    }
    until
}

/// `el` as a leaving row shows it (ADR-0026, "Leaving"): inert (no
/// handlers, no focus, the pointer passes through, out of the layer stack
/// and the reader's tree, [`crate::Div::inert`]), each exit it declares
/// playing. Until K4e's paths carry a leave mark (`Common.leaving`, staged),
/// an exit plays as the node's animation, started the frame the row left,
/// and is no exit any more: the node leaves the tree, once torn down, with
/// nothing more to play. Its bindings are held with `owner`, the row's
/// (ADR-0036, [`crate::engine::Site::Binding`]): they keep what they last
/// gave while it leaves.
pub(crate) fn leaving_copy(el: &mut Element, owner: Option<crate::reactive::OwnerId>) {
    let mut todo = vec![(el, true)];
    while let Some((el, root)) = todo.pop() {
        if let Element::Deferred(d) = el {
            todo.push((&mut Rc::make_mut(d).child, root));
            continue;
        }
        if let Some(c) = el.common_mut() {
            let already_leaving = c.held_by.is_some();
            c.held_by = owner;
            c.fix("node_ref", |a| a.semantics.node = None);
            if root {
                c.exit_root = owner;
            }
            // Inert, but the same node: the instance its root is placed by
            // is what the retained tree keeps it by (`Evidence`), so it
            // stays, and with it the node and what its bindings last gave.
            let instance = c.handlers.instance;
            c.handlers = crate::element::Handlers {
                instance,
                ..crate::element::Handlers::default()
            };
            c.focus = None;
            c.focusable = false;
            c.pass_through = true;
            c.fix("inert", |a| a.inert = true);
            if let Some(m) = c.style.motion.as_mut()
                && !already_leaving
                && (m.exit.is_some() || m.animation.is_some())
            {
                let m = Rc::make_mut(m);
                // An entry cannot delay a listener's exit. Only a finite
                // exit contributes to this retained row's lifetime.
                let plays = m.exit_end(0).is_some_and(|end| end > 0);
                m.animation = m.exit.take().filter(|_| plays);
            }
        }
        if let Some(kids) = el.kids_mut() {
            todo.extend(kids.iter_mut().map(|kid| (kid, false)));
        }
    }
}

/// A branch or row that left its node's source and plays its exit.
#[derive(Clone, Debug)]
pub(crate) struct Exit<I, R> {
    /// The row's identity among its node's children (its instance).
    pub(crate) id: I,
    /// What the node keeps of the row (its key, its signals, its instance).
    pub(crate) row: R,
    /// The identity it stands before; `None`: last.
    before: Option<I>,
    /// When it started leaving, nanoseconds on the frame clock.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "K4f's devtools show when an exit started; tests now")
    )]
    since: u64,
}

#[cfg(test)]
impl<I: Copy, R> Exit<I, R> {
    /// The identity it stands before; `None` when it stands last.
    pub(crate) fn before(&self) -> Option<I> {
        self.before
    }

    /// When it started leaving, nanoseconds on the frame clock.
    pub(crate) fn since(&self) -> u64 {
        self.since
    }
}

/// A control node's exits, in the order they started (K4d r1, D: every
/// step on one exit is O(1) expected, a step on k of them O(k), however
/// many leave: reviving or ending a cleared list of n rows is O(n)).
#[derive(Clone, Debug)]
pub(crate) struct Exits<I, R> {
    /// The exits in the order they started; `None` where one was taken
    /// out (compacted once most are).
    slots: Vec<Option<Exit<I, R>>>,
    /// Each leaving identity's slot.
    at: HashMap<I, usize>,
    /// The exits standing before each identity (present or leaving).
    standing: HashMap<I, Vec<I>>,
}

impl<I, R> Default for Exits<I, R> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            at: HashMap::new(),
            standing: HashMap::new(),
        }
    }
}

impl<I: Copy + Eq + Hash, R> Exits<I, R> {
    /// None leaving.
    pub(crate) fn is_empty(&self) -> bool {
        self.at.is_empty()
    }

    /// How many leave.
    pub(crate) fn len(&self) -> usize {
        self.at.len()
    }

    /// Whether `id` leaves.
    #[cfg(test)]
    pub(crate) fn contains(&self, id: I) -> bool {
        self.at.contains_key(&id)
    }

    /// The exits, in the order they started.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Exit<I, R>> {
        self.slots.iter().flatten()
    }

    /// The row's exit state, found by identity without walking other exits.
    pub(crate) fn row_mut(&mut self, id: I) -> Option<&mut R> {
        let slot = *self.at.get(&id)?;
        self.slots.get_mut(slot)?.as_mut().map(|exit| &mut exit.row)
    }

    /// Row `id` starts leaving at `since`, standing before `before` (what
    /// followed it in the node's last order, [`successors`]). An exit of
    /// `id` already there is replaced: a row leaves once at a time.
    pub(crate) fn leave(&mut self, id: I, row: R, before: Option<I>, since: u64) {
        if self.at.contains_key(&id) {
            // Replaced: what stood before it stands where it stood.
            let _ = self.take(id);
        }
        // An exit never stands before itself.
        let before = before.filter(|b| *b != id);
        if let Some(b) = before {
            self.standing.entry(b).or_default().push(id);
        }
        self.at.insert(id, self.slots.len());
        self.slots.push(Some(Exit { id, row, before, since }));
    }

    /// Exit `id`, taken out: its identity is back in the source before its
    /// exit ended. The exits that stood before it take its place.
    pub(crate) fn revive(&mut self, id: I) -> Option<Exit<I, R>> {
        let back = self.take(id)?;
        let mut gone = HashMap::with_capacity(1);
        gone.insert(back.id, back.before);
        self.reanchor(&gone);
        self.compact();
        Some(back)
    }

    /// The exits `ended` takes (their exit played out), taken out in the
    /// order they started; the exits that stood before one of them take its
    /// place. One pass, however many end: clearing a thousand toasts ends a
    /// thousand exits in one frame.
    pub(crate) fn end_where(&mut self, mut ended: impl FnMut(&Exit<I, R>) -> bool) -> Vec<Exit<I, R>> {
        let ids: Vec<I> = self.iter().filter(|e| ended(e)).map(|e| e.id).collect();
        if ids.is_empty() {
            return Vec::new();
        }
        let out: Vec<Exit<I, R>> = ids.into_iter().filter_map(|id| self.take(id)).collect();
        let gone: HashMap<I, Option<I>> = out.iter().map(|e| (e.id, e.before)).collect();
        self.reanchor(&gone);
        self.compact();
        out
    }

    /// Exit `id`, ended.
    #[cfg(test)]
    pub(crate) fn end(&mut self, id: I) -> Option<Exit<I, R>> {
        self.end_where(|e| e.id == id).pop()
    }

    /// Present rows `gone` left with no exit, each with what followed it
    /// (`gone[id]`): the exits that stood before one take its place.
    pub(crate) fn removed(&mut self, gone: &HashMap<I, Option<I>>) {
        if !gone.is_empty() {
            self.reanchor(gone);
        }
    }

    /// Every exit, taken out in the order they started: the node itself
    /// unmounts, and its exits with it (the node's teardown takes its rows
    /// as children; tests).
    #[cfg(test)]
    pub(crate) fn take_all(&mut self) -> Vec<Exit<I, R>> {
        self.at.clear();
        self.standing.clear();
        std::mem::take(&mut self.slots).into_iter().flatten().collect()
    }

    /// Exit `id` out of its slot and out of what it stands before; what
    /// stands before it is left for [`Self::reanchor`].
    fn take(&mut self, id: I) -> Option<Exit<I, R>> {
        let slot = self.at.remove(&id)?;
        let e = self.slots.get_mut(slot).and_then(Option::take)?;
        if let Some(b) = e.before
            && let Some(list) = self.standing.get_mut(&b)
        {
            if let Some(k) = list.iter().position(|x| *x == id) {
                list.remove(k);
            }
            if list.is_empty() {
                self.standing.remove(&b);
            }
        }
        Some(e)
    }

    /// Each exit that stood before an identity of `gone` stands where that
    /// one stood (`gone[id]`), followed through a run of gone ones; a run
    /// that loops (never made by the node) ends last. O(|gone| + what
    /// stood before them): each identity's end of run is found once.
    fn reanchor(&mut self, gone: &HashMap<I, Option<I>>) {
        let mut end: HashMap<I, Option<I>> = HashMap::with_capacity(gone.len());
        for &g in gone.keys() {
            if !self.standing.contains_key(&g) {
                continue;
            }
            let target = Self::end_of_run(g, gone, &mut end);
            let Some(moved) = self.standing.remove(&g) else {
                continue;
            };
            for &m in &moved {
                if let Some(e) = self
                    .at
                    .get(&m)
                    .and_then(|&s| self.slots.get_mut(s))
                    .and_then(Option::as_mut)
                {
                    e.before = target.filter(|t| *t != m);
                }
            }
            if let Some(t) = target {
                let list = self.standing.entry(t).or_default();
                list.extend(moved.into_iter().filter(|m| *m != t));
                if list.is_empty() {
                    self.standing.remove(&t);
                }
            }
        }
    }

    /// Where the run of gone identities from `from` ends: the first one
    /// after it not gone, `None` for last (or a loop). Memoized in `end`.
    fn end_of_run(from: I, gone: &HashMap<I, Option<I>>, end: &mut HashMap<I, Option<I>>) -> Option<I> {
        let mut path = Vec::new();
        let mut at = Some(from);
        let target = loop {
            let Some(id) = at else { break None };
            if let Some(&known) = end.get(&id) {
                break known;
            }
            match gone.get(&id) {
                Some(&next) => {
                    if path.len() > gone.len() {
                        break None;
                    }
                    path.push(id);
                    at = next;
                }
                None => break Some(id),
            }
        };
        for id in path {
            end.insert(id, target);
        }
        target
    }

    /// Slots of exits taken out are let go of once they are most of them.
    fn compact(&mut self) {
        let live = self.at.len();
        if self.slots.len() < 32 || self.slots.len() < live.saturating_mul(2) {
            return;
        }
        self.slots.retain(Option::is_some);
        for (n, e) in self.slots.iter().enumerate() {
            if let Some(e) = e {
                self.at.insert(e.id, n);
            }
        }
    }

    /// The node's order: `present` (its rows in source order) with each
    /// exit put back before what it stands before, written to `out`. An
    /// exit standing before an identity neither present nor leaving, or in
    /// a cycle, goes last, so each identity is given exactly once. O(present
    /// + exits); with none leaving, a copy.
    pub(crate) fn order_into(&self, present: &[I], out: &mut Vec<I>) {
        out.clear();
        if self.is_empty() {
            out.extend_from_slice(present);
            return;
        }
        out.reserve(present.len().saturating_add(self.len()));
        // What stands before each identity, in the order the exits started.
        let mut before: HashMap<I, Vec<usize>> = HashMap::with_capacity(self.len());
        let mut last = Vec::new();
        for (at, e) in self.slots.iter().enumerate() {
            let Some(e) = e else { continue };
            match e.before {
                Some(b) => before.entry(b).or_default().push(at),
                None => last.push(at),
            }
        }
        let mut done = vec![false; self.slots.len()];
        for &p in present {
            self.emit(p, &before, &mut done, out);
        }
        for at in last {
            self.emit_exit(at, &before, &mut done, out);
        }
        // Standing before what is not here: last, in the order they started.
        for at in 0..self.slots.len() {
            self.emit_exit(at, &before, &mut done, out);
        }
    }

    /// Exit `at`, with what stands before it, unless given already.
    fn emit_exit(&self, at: usize, before: &HashMap<I, Vec<usize>>, done: &mut [bool], out: &mut Vec<I>) {
        let (Some(d), Some(Some(e))) = (done.get_mut(at), self.slots.get(at)) else {
            return;
        };
        if *d {
            return;
        }
        *d = true;
        self.emit(e.id, before, done, out);
    }

    /// `root`, after the exits that stand before it (each after its own),
    /// depth first without recursion: a cleared list of ten thousand rows
    /// is one chain of ten thousand.
    fn emit(&self, root: I, before: &HashMap<I, Vec<usize>>, done: &mut [bool], out: &mut Vec<I>) {
        let mut stack: Vec<(I, usize)> = vec![(root, 0)];
        while let Some(top) = stack.last_mut() {
            let (id, next) = *top;
            match before.get(&id).and_then(|v| v.get(next)).copied() {
                Some(at) => {
                    top.1 = next.saturating_add(1);
                    if let (Some(d), Some(Some(e))) = (done.get_mut(at), self.slots.get(at))
                        && !*d
                    {
                        *d = true;
                        stack.push((e.id, 0));
                    }
                }
                None => {
                    stack.pop();
                    out.push(id);
                }
            }
        }
    }
}

/// For each place of `order` (a node's last order, exits included), the
/// first identity after it that `stays` (still in the node's order after the
/// commit: kept, leaving, or starting to leave), `None` when none does:
/// where a row that starts leaving stands. One pass from the end.
pub(crate) fn successors<I: Copy>(order: &[I], mut stays: impl FnMut(I) -> bool) -> Vec<Option<I>> {
    let mut out = vec![None; order.len()];
    let mut next = None;
    for (slot, &id) in out.iter_mut().zip(order).rev() {
        *slot = next;
        if stays(id) {
            next = Some(id);
        }
    }
    out
}

/// The failure classes K4d touches, through control nodes and a pipeline
/// (docs/failure-classes.md), and the referee's proofs.
#[cfg(test)]
mod k4d;

#[cfg(test)]
mod tests {
    use super::*;

    fn order(exits: &Exits<u32, &'static str>, present: &[u32]) -> Vec<u32> {
        let mut out = Vec::new();
        exits.order_into(present, &mut out);
        out
    }

    /// Rows `left` of `old` start leaving at once, each before what
    /// followed it among the rows that stay or leave.
    fn leave_all(exits: &mut Exits<u32, &'static str>, old: &[u32], left: &[u32], now: u64) {
        let next = successors(old, |_| true);
        for (id, n) in old.iter().zip(next) {
            if left.contains(id) {
                exits.leave(*id, "row", n, now);
            }
        }
    }

    #[test]
    fn an_exit_keeps_its_place_among_the_rows_that_stay() {
        let mut e = Exits::default();
        leave_all(&mut e, &[1, 2, 3, 4], &[2], 0);
        assert_eq!(order(&e, &[1, 3, 4]), [1, 2, 3, 4]);
        // The rows around it move: it stays before its follower.
        assert_eq!(order(&e, &[4, 3, 1]), [4, 2, 3, 1]);
        // A row inserted where it was goes after it, before its follower.
        assert_eq!(order(&e, &[1, 9, 3, 4]), [1, 9, 2, 3, 4]);
        // The last row leaving stays last.
        let mut e = Exits::default();
        leave_all(&mut e, &[1, 2], &[2], 0);
        assert_eq!(order(&e, &[1, 5]), [1, 5, 2]);
    }

    #[test]
    fn a_to_b_to_c_while_a_and_b_leave_keeps_both() {
        // `dynamic_view`: one present row at a time.
        let mut e = Exits::default();
        leave_all(&mut e, &[10], &[10], 0);
        assert_eq!(order(&e, &[20]), [20, 10]);
        let mut now = Vec::new();
        e.order_into(&[20], &mut now);
        leave_all(&mut e, &now, &[20], 1);
        assert_eq!(order(&e, &[30]), [30, 20, 10]);
        assert_eq!(e.len(), 2, "two exits at once");
        // A ends first: B keeps its place.
        assert!(e.end(10).is_some());
        assert_eq!(order(&e, &[30]), [30, 20]);
    }

    #[test]
    fn clearing_every_row_keeps_them_all_in_order() {
        let rows: Vec<u32> = (0..5).collect();
        let mut e = Exits::default();
        leave_all(&mut e, &rows, &rows, 0);
        assert_eq!(order(&e, &[]), rows);
        let ended = e.end_where(|_| true);
        assert_eq!(
            ended.iter().map(|x| x.id).collect::<Vec<_>>(),
            rows,
            "in the order they started"
        );
        assert!(e.is_empty());
    }

    #[test]
    fn a_revived_row_leaves_the_list_and_the_exits_before_it_take_its_place() {
        let mut e = Exits::default();
        leave_all(&mut e, &[1, 2, 3], &[1, 2], 0);
        assert_eq!(order(&e, &[3]), [1, 2, 3]);
        let back = e.revive(1).map(|x| x.id);
        assert_eq!(back, Some(1));
        let back = e.revive(2).map(|x| (x.id, x.before()));
        assert_eq!(back, Some((2, Some(3))));
        assert!(e.is_empty());
        assert!(e.revive(2).is_none(), "revived once");
        // 2 comes back and moves to the front: 1, which stood before it,
        // stays where it was, before 3.
        let mut e: Exits<u32, u32> = Exits::default();
        e.leave(1, 1, Some(2), 0);
        e.leave(2, 2, Some(3), 0);
        let back = e.revive(2).map(|x| x.id);
        assert_eq!(back, Some(2));
        let mut out = Vec::new();
        e.order_into(&[2, 3], &mut out);
        assert_eq!(out, [2, 1, 3]);
        // An exit that ends lets the one before it take its place.
        let mut e = Exits::default();
        leave_all(&mut e, &[1, 2, 3], &[1, 2], 0);
        let two = e.end_where(|x| x.id == 2);
        assert_eq!(two.len(), 1);
        assert_eq!(order(&e, &[3]), [1, 3], "1 stood before 2: now before 3");
    }

    #[test]
    fn an_exit_before_a_row_gone_with_no_exit_takes_its_place() {
        let mut e = Exits::default();
        leave_all(&mut e, &[1, 2, 3], &[1], 0);
        let gone: HashMap<u32, Option<u32>> = [(2, Some(3))].into_iter().collect();
        e.removed(&gone);
        assert_eq!(order(&e, &[3]), [1, 3]);
    }

    #[test]
    fn successors_skip_what_does_not_stay() {
        let next = successors(&[1, 2, 3, 4], |id| id != 3);
        assert_eq!(next, [Some(2), Some(4), Some(4), None]);
    }

    #[test]
    fn each_identity_is_given_once_whatever_the_anchors() {
        let mut e: Exits<u32, &str> = Exits::default();
        // Before what is not here, and a cycle the node never makes.
        e.leave(1, "a", Some(99), 0);
        e.leave(2, "b", Some(3), 0);
        e.leave(3, "c", Some(2), 0);
        e.leave(4, "d", Some(4), 0);
        let mut got = order(&e, &[7]);
        assert_eq!(got.first(), Some(&7));
        got.sort_unstable();
        assert_eq!(got, [1, 2, 3, 4, 7]);
    }

    #[test]
    fn a_chain_of_ten_thousand_exits_is_ordered_without_recursion() {
        let rows: Vec<u32> = (0..10_000).collect();
        let mut e = Exits::default();
        leave_all(&mut e, &rows, &rows, 0);
        assert_eq!(order(&e, &[]), rows);
        let ended = e.end_where(|x| x.id % 2 == 0);
        assert_eq!(ended.len(), 5_000);
        let odd: Vec<u32> = rows.iter().copied().filter(|r| r % 2 == 1).collect();
        assert_eq!(order(&e, &[]), odd);
    }

    #[test]
    fn leaving_again_replaces_the_exit() {
        let mut e: Exits<u32, &str> = Exits::default();
        e.leave(1, "a", None, 0);
        e.leave(1, "a", Some(2), 5);
        assert_eq!(e.len(), 1);
        assert_eq!(e.iter().next().map(|x| (x.before(), x.since())), Some((Some(2), 5)));
        assert!(e.contains(1));
        assert!(e.take_all().len() == 1 && e.is_empty());
    }
}
