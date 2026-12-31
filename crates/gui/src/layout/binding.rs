use crate::element::{BoundText, MarkSource, MarkValue, TextMark};
use std::rc::Rc;

use crate::style::Style;
use crate::value::{Bound, Mounted};

use super::{Marks, need};

/// A closure bound to signals (ADR-0013's bindings by phase), run with a
/// tracker of its own: it runs again only when what it read changed, the
/// closure is another one, or the input `E` it runs over changed; its
/// change dirties its node alone.
pub(super) struct Tracked<K: ?Sized, T, E = ()> {
    /// Disposed in the world that made it as the binding ends (ADR-0035).
    pub(super) node: Node,
    /// The closure and input of its last run, whether that run gave or
    /// panicked: it runs again only when what that run read changes or
    /// these are others. Kept apart from what it gave, so a run that
    /// panicked (its first included) is not run again by its node
    /// resolving for another binding's sake.
    ran: Option<(Rc<K>, E)>,
    /// What it last gave; `None` before it ever gave.
    value: Option<T>,
    /// Its last run panicked in a turn: it gives what it gave before, and
    /// a cold build reuses that ([`HeldNode`]).
    held: bool,
    /// The gate held it at its node's last resolve (a leaving row's,
    /// ADR-0036, [`Holding`]): it gives what it gave before, and a cold
    /// build reuses that ([`HeldNode`]), as for a panic; it runs again at
    /// the first resolve that is not held, if what it read changed.
    frozen: bool,
}

impl<K: ?Sized, T: Clone, E: PartialEq + Clone> Tracked<K, T, E> {
    pub(super) fn new(marks: &Marks, u: u32) -> Self {
        Self::marking(&resolve_mark(marks, u))
    }

    /// One whose tracker runs `mark`: the mark a node's bindings share.
    pub(super) fn marking(mark: &crate::reactive::Mark) -> Self {
        Self {
            node: tracker(mark),
            ran: None,
            value: None,
            held: false,
            frozen: false,
        }
    }

    /// What it gives: run again when what it read changed or the closure
    /// or its input is another. A panic in a turn goes to the arbiter
    /// (ADR-0015). The mount gives the current closure's last value,
    /// or `None` before its first success, and runs again when what the
    /// closure read before the panic changes.
    fn get_over(&mut self, f: &Rc<K>, input: &E, run: impl FnOnce() -> T) -> Option<T> {
        self.update_over(f, input, run, |_, _| false);
        self.value.clone()
    }

    /// Run it again as [`Self::get_over`] says, keeping what it gives in
    /// place, copied nowhere; whether it gave a new value according to
    /// `same`, gave its first value, or cleared a replaced closure's value.
    fn update_over(
        &mut self,
        f: &Rc<K>,
        input: &E,
        run: impl FnOnce() -> T,
        same: impl FnOnce(&T, &T) -> bool,
    ) -> bool {
        // Its node shows a row that leaves (ADR-0036, K4d): the gate holds
        // the row's owner, so it keeps what it gave, still marked, and a
        // cold build reuses that as it does a panicked run's. Asked first,
        // so a binding that would not run is held too (its value is what
        // the cold build must show).
        self.frozen = Holding::held();
        if self.frozen {
            return false;
        }
        if let Some((g, e)) = &self.ran
            && Rc::ptr_eq(g, f)
            && e == input
            && !self.node.is_marked()
        {
            return false;
        }
        crate::component::count_binding();
        let node = *self.node;
        let mut op = crate::profile::wire::binding_run(Some(node));
        // Its run, from here on, is this one: a panic below leaves it
        // waiting on what it read before it panicked (its tracker keeps
        // those reads), not on its node's next resolve.
        let mut cleared = false;
        match &mut self.ran {
            Some((g, e)) => {
                if !Rc::ptr_eq(g, f) {
                    cleared = self.value.take().is_some();
                    self.held = false;
                    *g = Rc::clone(f);
                }
                if e != input {
                    e.clone_from(input);
                }
            }
            None => self.ran = Some((Rc::clone(f), input.clone())),
        }
        match crate::engine::attempt(|| node.track(run)) {
            Ok(v) => {
                self.held = false;
                let changed = self.value.as_ref().is_none_or(|old| !same(old, &v));
                op.unchanged(!changed);
                self.value = Some(v);
                changed
            }
            Err(failed) => {
                crate::component::contain_binding(failed);
                self.held = true;
                cleared
            }
        }
    }

    /// What it holds over a run that panicked in a turn, for a cold build
    /// to reuse as it is ([`HeldNode`]): `None` when it holds nothing;
    /// `Some(None)` when it holds what it gave before it ever gave.
    pub(super) fn held(&self) -> Option<Option<T>> {
        (self.held || self.frozen).then(|| self.value.clone())
    }
}

impl<K: ?Sized, T: Clone> Tracked<K, T> {
    pub(super) fn get_compared(&mut self, f: &Rc<K>, run: &dyn Fn() -> T, same: fn(&T, &T) -> bool) -> Option<T> {
        self.update_over(f, &(), run, same);
        self.value.clone()
    }
    pub(super) fn get(&mut self, f: &Rc<K>, run: impl FnOnce() -> T) -> Option<T> {
        self.get_over(f, &(), run)
    }

    /// Run it again as [`Self::get`] says, keeping what it gives in place
    /// ([`Self::value`]): whether that is another value now. Nothing is
    /// copied, so a binding that did not run costs a check.
    pub(super) fn refresh(&mut self, f: &Rc<K>, run: impl FnOnce() -> T) -> bool
    where
        T: PartialEq,
    {
        self.update_over(f, &(), run, |old, new| old == new)
    }

    /// What it last gave; `None` before it ever gave.
    pub(super) fn value(&self) -> Option<&T> {
        self.value.as_ref()
    }

    /// Whether its last run panicked in a turn: it holds what it gave
    /// before ([`HeldNode`]).
    pub(super) fn is_held(&self) -> bool {
        self.held || self.frozen
    }
}

pub(super) type MarkBinding = Tracked<dyn Fn() -> Vec<TextMark>, Rc<[TextMark]>>;

#[test]
fn compared_binding_uses_one_erased_edge_for_distinct_callers() {
    let mark: crate::reactive::Mark = Rc::new(|| {});
    let mut tracked = Tracked::marking(&mark);
    let key: Rc<dyn Fn() -> u32> = Rc::new(|| 7);
    let read = Tracked::<dyn Fn() -> u32, u32>::get_compared;
    assert_eq!(read(&mut tracked, &key, &|| 7, PartialEq::eq), Some(7));
    let other: Rc<dyn Fn() -> u32> = Rc::new(|| 8);
    assert_eq!(read(&mut tracked, &other, &|| other(), PartialEq::eq), Some(8));
}

/// Resolve marks under a node's tracker with the same panic and leave
/// handling as other retained bindings. A cold frame takes held values.
pub(super) fn resolve_marks(
    slot: &mut Option<Box<MarkBinding>>,
    source: &MarkSource,
    held: Option<&Option<Rc<[TextMark]>>>,
    previous: Option<&Rc<[TextMark]>>,
    marks: &Marks,
    u: u32,
) -> Option<Rc<[TextMark]>> {
    let MarkValue::Bound(read) = &source.value else {
        *slot = None;
        return match &source.value {
            MarkValue::Fixed(marks) => Some(marks.clone()),
            MarkValue::Bound(_) => None,
        };
    };
    if let Some(held) = held {
        return held.clone();
    }
    let value = slot.get_or_insert_with(|| Box::new(Tracked::new(marks, u)));
    match crate::engine::hold(crate::engine::Site::Binding, source.owner) {
        Some(crate::engine::Hold::Gone) => {
            *slot = None;
            None
        }
        Some(_) => {
            value.frozen = true;
            previous.cloned()
        }
        None => {
            let marks = crate::reactive::run_owned(source.owner, || {
                value.get(read, || match crate::engine::attempt(|| read()) {
                    Ok(marks) => Rc::from(marks),
                    Err(failed) => failed
                        .contextualize(format_args!("gui: text marks at {}", source.site))
                        .go_on(),
                })
            });
            if matches!(
                crate::engine::hold(crate::engine::Site::Binding, source.owner),
                Some(crate::engine::Hold::Gone)
            ) {
                *slot = None;
                return None;
            }
            marks.or_else(|| value.is_held().then_some(previous).flatten().cloned())
        }
    }
}

/// A node's tracker, owned by one binding or phase alone: disposed in the
/// world that made it as its owner ends (ADR-0035, D1), even while a panic
/// unwinds (a tracker left subscribed would mark a node gone).
pub(super) type Node = crate::engine::Ends<crate::reactive::RenderNode>;

/// One phase's subscription of one node (ADR-0013: a signal read while
/// patching or placing a node marks only that phase of that node). Made
/// by the first run that reads anything; until then the tree's probe runs
/// the phase and keeps nothing.
#[derive(Default)]
pub(super) struct Tracker(pub(super) Option<Node>);

// Inspect the last tracked runs without evaluating closures, touching values
// or subscribing the inspector itself. A source mount can have no tracker.
impl super::LayoutTree {
    pub(crate) fn binding_reads(&self, path: &crate::geometry::NodePath) -> Vec<crate::inspect::BindingRead> {
        let mut reads = Vec::new();
        let Some(e) = self.by_path.get(path).and_then(|&u| self.extra(u)) else {
            return reads;
        };
        let mut add = |phase, tracker: &Node| {
            reads.extend(
                tracker
                    .inspect_reads()
                    .into_iter()
                    .map(|(via, signal)| crate::inspect::BindingRead { phase, via, signal }),
            );
        };
        for (phase, tracker) in [
            ("resolve", e.resolve.0.as_ref()),
            ("place", e.place.0.as_ref()),
            ("text", e.text_binding.as_ref().map(|b| &b.node)),
            ("drawing", e.draw_binding.as_ref().map(|b| &b.node)),
            ("layer", e.layer_binding.as_ref().and_then(|b| b.tracker.0.as_ref())),
            ("tab", e.tab_binding.as_ref().and_then(|b| b.tracker.0.as_ref())),
        ] {
            if let Some(t) = tracker {
                add(phase, t);
            }
        }
        if let Some(attrs) = &e.attr_binding {
            for (attribute, node) in attrs.trackers() {
                add(attribute, node);
            }
        }
        for layer in &e.layers {
            if let Some(t) = layer.binding.as_ref().and_then(|b| b.tracker.0.as_ref()) {
                add("position", t);
            }
        }
        if let Some(b) = &e.input_bindings {
            for t in [
                b.readonly.as_ref().map(|x| &x.tracker),
                b.kind.as_ref().map(|x| &x.tracker),
                b.placeholder.as_ref().map(|x| &x.tracker),
                b.multiline.as_ref().map(|x| &x.tracker),
                b.line_colors.as_ref().map(|x| &x.tracker),
            ]
            .into_iter()
            .flatten()
            .filter_map(|t| t.0.as_ref())
            {
                add("input", t);
            }
        }
        for b in e
            .style_binding
            .as_deref()
            .into_iter()
            .chain(e.span_bindings.iter().flatten())
        {
            for run in &b.runs {
                if let Some(t) = run.as_ref().and_then(|r| r.node.as_ref()) {
                    add("style", t);
                }
            }
            if let Some(t) = &b.replay {
                add("restyle", t);
            }
        }
        reads
    }
}

/// A layer declaration's placement or policy, tracked in its own phase.
pub(super) struct PhaseBinding<T> {
    read: Rc<dyn Fn() -> T>,
    tracker: Tracker,
    value: Option<T>,
    failed: bool,
    frozen: bool,
}

pub(super) type PositionBinding = PhaseBinding<crate::Positioning>;
pub(super) type TabBinding = PhaseBinding<Option<crate::NodeRef>>;
pub(super) type LayerBinding = PhaseBinding<Rc<crate::Layer>>;

#[derive(Default)]
pub(super) struct InputBindings {
    readonly: Option<Box<PhaseBinding<bool>>>,
    kind: Option<Box<PhaseBinding<crate::InputType>>>,
    placeholder: Option<Box<PhaseBinding<String>>>,
    multiline: Option<Box<PhaseBinding<bool>>>,
    line_colors: Option<Box<PhaseBinding<Option<crate::LineColors>>>>,
}

#[derive(Default)]
pub(super) struct HeldInput {
    readonly: Option<Option<bool>>,
    kind: Option<Option<crate::InputType>>,
    placeholder: Option<Option<String>>,
    multiline: Option<Option<bool>>,
    line_colors: Option<Option<Option<crate::LineColors>>>,
}

impl InputBindings {
    pub(super) fn held(&self) -> Option<HeldInput> {
        fn value<T: Clone>(slot: &Option<Box<PhaseBinding<T>>>) -> Option<Option<T>> {
            slot.as_ref().filter(|b| b.failed || b.frozen).map(|b| b.value.clone())
        }
        let h = HeldInput {
            readonly: value(&self.readonly),
            kind: value(&self.kind),
            placeholder: value(&self.placeholder),
            multiline: value(&self.multiline),
            line_colors: value(&self.line_colors),
        };
        (h.readonly.is_some()
            || h.kind.is_some()
            || h.placeholder.is_some()
            || h.multiline.is_some()
            || h.line_colors.is_some())
        .then_some(h)
    }

    pub(super) fn resolve(
        slot: &mut Option<Box<Self>>,
        spec: &crate::element::InputSpec,
        held: Option<&HeldInput>,
        owner: Option<crate::reactive::OwnerId>,
        probe: crate::reactive::RenderNode,
        marks: &Marks,
        u: u32,
    ) -> (crate::InputMode, String, bool, Option<crate::LineColors>) {
        let r = &spec.bindings;
        if r.readonly.is_none()
            && r.kind.is_none()
            && r.placeholder.is_none()
            && r.multiline.is_none()
            && r.line_colors.is_none()
        {
            *slot = None;
            return (
                spec.mode,
                spec.placeholder.clone(),
                spec.multiline,
                spec.line_colors.clone(),
            );
        }
        let bindings = slot.get_or_insert_with(Default::default);
        let ctx = InputPhase { owner, probe, marks, u };
        let read_only = ctx.get(
            &mut bindings.readonly,
            &r.readonly,
            held.and_then(|h| h.readonly.as_ref()),
            &spec.mode.read_only,
        );
        let input_type = ctx.get(
            &mut bindings.kind,
            &r.kind,
            held.and_then(|h| h.kind.as_ref()),
            &spec.mode.input_type,
        );
        let placeholder = ctx.get(
            &mut bindings.placeholder,
            &r.placeholder,
            held.and_then(|h| h.placeholder.as_ref()),
            &spec.placeholder,
        );
        let multiline = ctx.get(
            &mut bindings.multiline,
            &r.multiline,
            held.and_then(|h| h.multiline.as_ref()),
            &spec.multiline,
        );
        let line_colors = ctx.get(
            &mut bindings.line_colors,
            &r.line_colors,
            held.and_then(|h| h.line_colors.as_ref()),
            &spec.line_colors,
        );
        (
            crate::InputMode { input_type, read_only },
            placeholder,
            multiline,
            line_colors,
        )
    }
}

struct InputPhase<'a> {
    owner: Option<crate::reactive::OwnerId>,
    probe: crate::reactive::RenderNode,
    marks: &'a Marks,
    u: u32,
}

impl InputPhase<'_> {
    fn get<T: Clone + PartialEq>(
        &self,
        slot: &mut Option<Box<PhaseBinding<T>>>,
        read: &Option<crate::element::InputRead<T>>,
        held: Option<&Option<T>>,
        fixed: &T,
    ) -> T {
        let Some(read) = read else {
            *slot = None;
            return fixed.clone();
        };
        if let Some(held) = held {
            return held.as_ref().unwrap_or(fixed).clone();
        }
        let hold = |o| crate::engine::hold(crate::engine::Site::Binding, o);
        match hold(read.owner).or_else(|| hold(self.owner)) {
            Some(crate::engine::Hold::Gone) => {
                *slot = None;
                None
            }
            Some(_) => slot.as_mut().and_then(|b| b.hold()),
            None => crate::reactive::run_owned(read.owner, || {
                // Resolve is already using the tree's probe. Give the nested
                // field phase its own tracker before its first read.
                slot.get_or_insert_with(|| {
                    Box::new(PhaseBinding {
                        tracker: Tracker(Some(tracker(&resolve_mark(self.marks, self.u)))),
                        read: Rc::clone(&read.read),
                        value: None,
                        failed: false,
                        frozen: false,
                    })
                });
                PhaseBinding::evaluate(
                    slot,
                    &read.read,
                    self.probe,
                    self.marks,
                    self.u,
                    need::RESOLVE,
                    PartialEq::eq,
                )
            }),
        }
        .unwrap_or_else(|| fixed.clone())
    }
}

impl TabBinding {
    pub(super) fn held_target(&self) -> Option<Option<crate::NodeRef>> {
        (self.failed || self.frozen).then_some(self.value.flatten())
    }
}

impl<T: Clone> PhaseBinding<T> {
    pub(super) fn hold(&mut self) -> Option<T> {
        self.frozen = true;
        self.value.clone()
    }

    pub(super) fn evaluate(
        slot: &mut Option<Box<Self>>,
        read: &Rc<dyn Fn() -> T>,
        probe: crate::reactive::RenderNode,
        marks: &Marks,
        u: u32,
        phase: u8,
        same: fn(&T, &T) -> bool,
    ) -> Option<T> {
        let b = slot.get_or_insert_with(|| {
            Box::new(Self {
                read: Rc::clone(read),
                tracker: Tracker::default(),
                value: None,
                failed: false,
                frozen: false,
            })
        });
        b.frozen = false;
        if Rc::ptr_eq(read, &b.read)
            && (b.value.is_some() || b.failed)
            && !b.tracker.0.as_ref().is_some_and(|t| t.is_marked())
        {
            return b.value.clone();
        }
        crate::component::count_binding();
        let mut op = crate::profile::wire::binding_run(b.tracker.0.as_deref().copied());
        b.read = Rc::clone(read);
        // Catch inside the tracker so even a first read that panics transfers
        // its dependencies from the probe and can schedule its recovery.
        match b
            .tracker
            .run(probe, marks, u, phase, || crate::engine::attempt(|| read()))
        {
            Ok(p) => {
                op.unchanged(b.value.as_ref().is_some_and(|old| same(old, &p)));
                b.value = Some(p);
                b.failed = false;
            }
            Err(failed) => {
                b.failed = true;
                crate::component::contain_binding(failed);
            }
        }
        b.value.clone()
    }
}

impl Tracker {
    pub(super) fn run<R>(
        &mut self,
        probe: crate::reactive::RenderNode,
        marks: &Marks,
        u: u32,
        need: u8,
        f: impl FnOnce() -> R,
    ) -> R {
        if let Some(t) = self.0.as_deref().copied() {
            return t.track(f);
        }
        let out = probe.track(f);
        if probe.has_deps() {
            let marks = Rc::clone(marks);
            let t = crate::reactive::detached(|| {
                crate::reactive::RenderNode::new(move || {
                    let cause = super::mark_cause();
                    marks.try_with_mut(|m| m.push((u, need, cause)));
                    // What a hidden node holds asks for no frame (ADR-0062).
                    if !marks.is_unseen(u) {
                        crate::component::frame_due();
                    }
                })
            });
            t.take_deps(probe);
            self.0 = Some(Node::new(t));
        }
        out
    }
}

/// A node's bound style (ADR-0022): each bound setter's closure runs under
/// a tracker of its own, so a signal one of them read changing runs that
/// one again and replays the others from what they last gave (a binding
/// that reads `focus_visible` does not run on hover); a source
/// ([`crate::value::source`]) runs when what it reads wakes it, with no
/// tracker. The style is the fixed style with every write replayed over it
/// in the order it was set; it is kept, keyed by the writes and the fixed
/// style they replay over (a node restyled through [`Element::style_mut`](crate::element::Element::style_mut)
/// shares its writes with the node it was cloned from), until one of them
/// or a bound value changes.
pub(super) struct StyleBinding {
    /// The mark its trackers and sources share: node `u` needs its resolve.
    mark: crate::reactive::Mark,
    /// One per write, for those that are bound: what it read, and what it
    /// gave.
    runs: Vec<Option<BoundRun>>,
    /// What the replay itself read: made only while a parent's restyle
    /// replays (the one write that may read signals).
    replay: Option<Node>,
    /// A dependency-free restyle still replays when its input style changes.
    has_restyle: bool,
    /// Every bound write only colours what the node paints, and nothing
    /// restyles ([`Self::paints_only`]).
    paints: bool,
    /// The replay panicked in a turn.
    held_replay: bool,
    frozen_replay: bool,
    /// The writes, the fixed style and the style replayed, as last resolved.
    memo: Option<(Rc<Vec<crate::value::Op>>, Style, Style)>,
}

/// One bound setter mounted on one node: the mount ([`Mounted`]) that
/// holds what it last gave on this node, typed, and the tracker its
/// closure runs under; a source's mount registers with what it reads and
/// holds no tracker. What one node's binding gave is never another's, and
/// a cold build's (its own tree, its own runs) never the live node's.
#[derive(Default)]
pub(super) struct BoundRun {
    /// Made at a closure's first run; none for a source.
    pub(super) node: Option<Node>,
    /// `None` before its first run, once its write is no longer bound, and
    /// after its closure panicked outside a turn (it runs anew at the next
    /// resolve).
    mounted: Option<Box<dyn Mounted>>,
    /// Its closure's last run panicked in a turn: the mount gives what it
    /// gave before, and a cold build reuses the style ([`HeldNode`]).
    held: bool,
    /// The gate held it at its node's last resolve ([`Tracked`]'s
    /// `frozen`): its mount keeps what it gave, and a cold build reuses it.
    frozen: bool,
}

/// One bound write a style binding holds over a run that panicked, by its
/// place among the node's writes: what it last gave (`None`: it never
/// gave, so it writes nothing), for a cold build to write in its place.
pub(super) enum HeldWrite {
    Bound(usize, Option<Box<dyn Mounted>>),
    Replay(Box<Style>),
}

/// What one node's bindings hold over runs that panicked in turns
/// (ADR-0015, rule 12): what a cold build of the frame reuses as the live
/// node holds it, never running those closures again, so a hold never
/// switches the check off and everything else is checked. A panicking bound
/// setter holds its own write. A panicking parent restyle holds the whole
/// resolved style, including the child writes it replayed over (D143). Each field is
/// empty or `None` when that binding holds nothing.
#[derive(Default)]
pub(super) struct HeldNode {
    pub(super) input: Option<HeldInput>,
    pub(super) layer: Option<Option<Rc<crate::Layer>>>,
    pub(super) positioning: Option<Option<crate::Positioning>>,
    pub(super) tab_after: Option<Option<crate::NodeRef>>,
    /// The node's held bound writes.
    pub(super) style: Vec<HeldWrite>,
    /// Each span's held bound writes, by its place.
    pub(super) spans: Vec<(usize, Vec<HeldWrite>)>,
    /// The bound text (`None` inside: it never gave one).
    pub(super) text: Option<Option<BoundText>>,
    /// The drawing (`None` inside: it never drew).
    pub(super) draw: Option<Option<crate::chunk::Drawing>>,
    pub(super) marks: Option<Option<Rc<[TextMark]>>>,
    /// The live text's id, which its area knows its selected part by.
    pub(super) selects: Option<crate::geometry::NodeId>,
    /// What a field was showing when its mark getter wrote its next value.
    pub(super) mark_write: Option<Box<super::MarkWrite>>,
    /// What the text field of a leaving copy keeps showing.
    pub(super) frozen_input: Option<super::FrozenInput>,
    /// Its held bound attributes ([`super::attrs::AttrBinding`]).
    pub(super) attrs: Vec<super::attrs::HeldAttr>,
}

impl HeldNode {
    /// What a node's bindings hold; `None` when none holds anything.
    pub(super) fn of(
        style: Option<&StyleBinding>,
        spans: &[Option<StyleBinding>],
        text: Option<&TextBinding>,
        draw: Option<&DrawBinding>,
        attrs: Option<&super::attrs::AttrBinding>,
        positioning: Option<&PositionBinding>,
        layer: Option<&LayerBinding>,
    ) -> Option<Self> {
        let held = Self {
            input: None,
            selects: None,
            layer: layer.filter(|b| b.failed || b.frozen).map(|b| b.value.clone()),
            positioning: positioning.filter(|b| b.failed).map(|b| b.value),
            tab_after: None,
            style: style.map(StyleBinding::held).unwrap_or_default(),
            spans: spans
                .iter()
                .enumerate()
                .filter_map(|(k, b)| {
                    let h = b.as_ref().map(StyleBinding::held).unwrap_or_default();
                    (!h.is_empty()).then_some((k, h))
                })
                .collect(),
            text: text.and_then(Tracked::held),
            draw: draw.and_then(Tracked::held),
            marks: None,
            mark_write: None,
            frozen_input: None,
            attrs: attrs.map(super::attrs::AttrBinding::held).unwrap_or_default(),
        };
        (!held.style.is_empty()
            || !held.spans.is_empty()
            || held.text.is_some()
            || held.draw.is_some()
            || !held.attrs.is_empty()
            || held.positioning.is_some()
            || held.layer.is_some())
        .then_some(held)
    }
}

impl BoundRun {
    /// Whether it must run: its closure's tracker was marked, or its
    /// source woke it.
    fn due(&self) -> bool {
        self.node.as_deref().is_some_and(|n| n.is_marked()) || self.mounted.as_ref().is_some_and(|m| m.due())
    }

    /// Mount `def` here; whether its closure must run (mounted anew, or
    /// another closure of the same setter in place of the one that ran).
    /// A mount of another type is made anew; one of the same keeps its
    /// cell, so a node built again allocates nothing for it.
    fn bind(&mut self, def: &Rc<dyn Bound>) -> bool {
        if self.mounted.as_ref().is_some_and(|m| m.is(def)) {
            return false;
        }
        self.held = false;
        if !self.mounted.as_mut().is_some_and(|m| m.rebind(def)) {
            self.mounted = Some(Rc::clone(def).mount());
        }
        true
    }

    /// Run it, registered with what it reads to wake `mark`: a closure (or
    /// the one mount of a signal) under its tracker, made now if it has
    /// none, another source untracked; whether it gave
    /// something else. Taken out while it runs: a panic leaves no half-run
    /// mount behind.
    ///
    /// A closure that panics in a turn (user code, ADR-0015, the turn
    /// rule) goes to the arbiter. The mount keeps what the current closure
    /// last gave and writes nothing if it has never given a value. It runs
    /// again when what it read before the panic changes. Outside a turn
    /// the panic goes on, the mount left out.
    fn eval(
        &mut self,
        mark: &crate::reactive::Mark,
        boundary: Option<crate::profile::span::Boundary>,
    ) -> (bool, Option<crate::profile::span::Boundary>) {
        let Some(mut m) = self.mounted.take() else {
            return (false, None);
        };
        let mut op = crate::profile::wire::binding_after(self.node.as_deref().copied(), boundary);
        m.prepare(mark);
        let node = &mut self.node;
        let ran = crate::engine::attempt(|| {
            if m.tracked() {
                let node = **node.get_or_insert_with(|| tracker(mark));
                node.track(|| m.eval())
            } else {
                // A source in place of a closure: what the closure read
                // wakes nothing.
                drop(node.take());
                crate::reactive::untracked(|| m.eval())
            }
        });
        let changed = match ran {
            Ok(changed) => {
                self.held = false;
                op.unchanged(!changed);
                changed
            }
            Err(failed) => {
                crate::component::contain_binding(failed);
                self.held = true;
                false
            }
        };
        self.mounted = Some(m);
        (changed, op.finish())
    }

    /// No longer bound: it reads nothing, waits on nothing and keeps no
    /// definition alive (nor what a closure that panicked read before it
    /// did).
    fn unbind(&mut self) {
        self.mounted = None;
        self.held = false;
        self.frozen = false;
        if let Some(node) = self.node.as_deref().copied()
            && node.has_deps()
        {
            node.track(|| ());
        }
    }
}

/// A binding's tracker, owned by the binding that holds it (disposed when
/// it drops, in its own world: [`Node`]), not by a scope of its own: a
/// scope per bound node would cost an arena node and its list for nothing.
fn tracker(mark: &crate::reactive::Mark) -> Node {
    crate::engine::stored_kind(crate::engine::Site::Binding);
    Node::new(crate::reactive::detached(|| crate::reactive::RenderNode::marking(mark)))
}

crate::engine::engine_local! {
    /// The owner the node resolving now shows rows of while they leave
    /// ([`Holding`]).
    [Fresh] static HELD_BY: std::cell::Cell<Option<crate::reactive::OwnerId>> = const { std::cell::Cell::new(None) };
}

/// While a node resolves: the owner its bindings are held with
/// (`Common::held_by`, a leaving copy's; ADR-0036), put back as it ends.
pub(super) struct Holding(Option<crate::reactive::OwnerId>);

impl Holding {
    pub(super) fn enter(owner: Option<crate::reactive::OwnerId>) -> Self {
        Self(HELD_BY.with(|h| h.replace(owner)))
    }

    /// Whether the gate holds the bindings of the node resolving now.
    fn held() -> bool {
        HELD_BY
            .try_with(std::cell::Cell::get)
            .ok()
            .flatten()
            .is_some_and(|o| crate::engine::hold(crate::engine::Site::Binding, Some(o)).is_some())
    }
}

impl Drop for Holding {
    fn drop(&mut self) {
        let was = self.0;
        HELD_BY.try_with(|h| h.set(was)).ok();
    }
}

/// What a tracker of node `u`'s resolve runs when something it read
/// changed: it asks for that resolve. Whether it changed is the tracker's
/// own flag ([`crate::reactive::RenderNode::is_marked`]), so one mark serves
/// every tracker of the node. A node a hidden node holds asks for no frame
/// (ADR-0062): its mark waits for the pass that shows it.
pub(super) fn resolve_mark(marks: &Marks, u: u32) -> crate::reactive::Mark {
    let marks = Rc::clone(marks);
    Rc::new(move || {
        let cause = super::mark_cause();
        marks.try_with_mut(|m| m.push((u, need::RESOLVE, cause)));
        if !marks.is_unseen(u) {
            crate::component::frame_due();
        }
    })
}

/// [`resolve_mark`] for a node's bound style: it asks for no frame either
/// while the node is dormant and every bound write of its styles only
/// colours what it paints ([`StyleBinding::paints_only`], ADR-0062): no
/// one sees what the write changes until a pass makes the node shown, and
/// that pass takes the mark first.
fn style_mark(marks: &Marks, u: u32) -> crate::reactive::Mark {
    let marks = Rc::clone(marks);
    Rc::new(move || {
        let cause = super::mark_cause();
        marks.try_with_mut(|m| m.push((u, need::RESOLVE, cause)));
        if !(marks.is_unseen(u) || marks.is_unshown(u)) {
            crate::component::frame_due();
        }
    })
}

impl StyleBinding {
    pub(super) fn new(marks: &Marks, u: u32) -> Self {
        Self {
            mark: style_mark(marks, u),
            replay: None,
            has_restyle: false,
            paints: false,
            held_replay: false,
            frozen_replay: false,
            runs: Vec::new(),
            memo: None,
        }
    }

    /// Whether every bound write it last resolved only colours what its
    /// node paints, and no restyle replays; false before its first resolve.
    pub(super) fn paints_only(&self) -> bool {
        self.paints
    }

    /// The last user result, before the engine's leaving layer.
    pub(super) fn resolved(&self) -> Option<&Style> {
        self.memo.as_ref().map(|(_, _, style)| style)
    }

    /// A panicking or frozen replay holds the whole resolved style, including
    /// the child's bound writes. Otherwise only the bound
    /// writes that hold a value contribute to the cold snapshot.
    fn held(&self) -> Vec<HeldWrite> {
        if (self.held_replay || self.frozen_replay)
            && let Some((_, _, out)) = &self.memo
        {
            return vec![HeldWrite::Replay(Box::new(out.clone()))];
        }
        self.runs
            .iter()
            .enumerate()
            .filter_map(|(k, r)| {
                let r = r.as_ref().filter(|r| r.held || r.frozen)?;
                Some(HeldWrite::Bound(k, r.mounted.as_ref().map(|m| m.snapshot())))
            })
            .collect()
    }

    /// `base` with `ops` replayed over it: the closures whose reads changed,
    /// or that are new on this node, run again, alone. A closure that
    /// gave what it gave before changes nothing: with the writes and
    /// `base` the same, the style kept stands.
    ///
    /// `held`: in a cold build, the writes the live node holds
    /// ([`HeldNode`]), each written as it last gave in its place, its
    /// closure never run; every other write runs fresh. Live, none.
    pub(super) fn get(&mut self, ops: &Rc<Vec<crate::value::Op>>, base: &Style, held: &[HeldWrite]) -> Style {
        if let [HeldWrite::Replay(out)] = held {
            return (**out).clone();
        }
        // Out while it runs: a closure that panics (a binding's, a
        // restyle's) leaves none, and the next resolve binds and replays
        // every write anew rather than trust what it half did.
        let mut memo = self.memo.take();
        let same_ops = memo.as_ref().is_some_and(|(o, ..)| Rc::ptr_eq(o, ops));
        if self.runs.len() < ops.len() {
            self.runs.resize_with(ops.len(), || None);
        }
        let mut changed = !same_ops;
        let held_at = |k: usize| {
            held.iter().find_map(|w| match w {
                HeldWrite::Bound(at, m) if *at == k => Some(m.as_deref()),
                _ => None,
            })
        };
        // Its node shows a leaving row (ADR-0036, [`Holding`]): no closure
        // runs; each mount keeps what it gave. Asked once per resolve, at
        // its first bound write.
        let mut frozen: Option<bool> = None;
        let mut boundary = None;
        for (k, run) in self.runs.iter_mut().enumerate() {
            // The next mounted write's own dispatch, evaluation and comparison
            // begin where the last one ended. A skipped write, a rebind or
            // the end of this node's loop breaks the chain.
            let previous = boundary.take();
            match ops.get(k).and_then(crate::value::Op::bound) {
                // Held: written from what it last gave, below.
                Some(_) if held_at(k).is_some() => changed = true,
                Some(_) if *frozen.get_or_insert_with(Holding::held) => {
                    if let Some(run) = run {
                        run.frozen = true;
                    }
                }
                Some(def) => {
                    let run = run.get_or_insert_with(BoundRun::default);
                    run.frozen = false;
                    // The same writes as last resolved, fully: each run
                    // holds a mount of its write's definition already.
                    let fresh = !(same_ops && run.mounted.is_some()) && run.bind(def);
                    if fresh || run.due() {
                        let preset = ops.get(k).is_some_and(crate::value::Op::is_preset);
                        if !preset {
                            crate::component::count_binding();
                        }
                        let start = if same_ops && !fresh && !preset && held.is_empty() {
                            previous
                        } else {
                            None
                        };
                        let (updated, end) = run.eval(&self.mark, start);
                        changed |= updated;
                        boundary = end;
                    }
                }
                // Past the writes, or of a write no longer bound.
                None => {
                    if let Some(run) = run {
                        run.unbind();
                    }
                }
            }
        }
        if !same_ops {
            self.has_restyle = ops.iter().any(crate::value::Op::restyles);
            self.paints = !self.has_restyle && ops.iter().all(|op| op.bound().is_none() || op.paints_only());
        }
        let was_frozen = self.frozen_replay;
        self.frozen_replay = self.has_restyle && *frozen.get_or_insert_with(Holding::held);
        if self.frozen_replay
            && let Some((_, _, out)) = &memo
        {
            let out = out.clone();
            self.memo = memo;
            return out;
        }
        if !changed
            && !was_frozen
            && !self.replay.as_deref().is_some_and(|n| n.is_marked())
            && let Some((_, b, out)) = &memo
            && b == base
        {
            let out = out.clone();
            self.memo = memo;
            return out;
        }
        let runs = &self.runs;
        // A bound write writes only what its mount gave this pass: its
        // closure ran once above, and is never run again here. One that has
        // given nothing (its first run panicked in a turn, held) is absent:
        // the property keeps what the writes before it left (ADR-0015, a
        // contained getter runs once per pass).
        let replay = |apply_restyles: bool| {
            let mut s = base.clone();
            for (k, op) in ops.iter().enumerate() {
                if op.bound().is_some() {
                    let mount = match held_at(k) {
                        Some(held) => held,
                        None => runs.get(k).and_then(Option::as_ref).and_then(|r| r.mounted.as_deref()),
                    };
                    if let Some(m) = mount {
                        m.write(&mut s);
                    }
                } else if apply_restyles || !op.restyles() {
                    op.apply(&mut s);
                }
            }
            s
        };
        // Only a parent's restyle reads as it replays: a fixed write writes
        // a value, a bound one what its mount gave above.
        self.held_replay = false;
        let out = if self.has_restyle && !self.frozen_replay {
            if same_ops && self.replay.as_deref().is_some_and(|n| n.is_marked()) {
                crate::component::count_binding();
            }
            let node = **self.replay.get_or_insert_with(|| tracker(&self.mark));
            let mut op = crate::profile::wire::binding_run(Some(node));
            let result =
                crate::engine::attempt(|| node.track(|| crate::reactive::rendering("restyle", || replay(true))));
            if !node.has_deps() {
                drop(self.replay.take());
            }
            match result {
                Ok(out) => {
                    op.unchanged(memo.as_ref().is_some_and(|(_, _, old)| old == &out));
                    out
                }
                Err(failed) => {
                    crate::component::contain_binding(failed);
                    self.held_replay = true;
                    memo.as_ref().map_or_else(|| replay(false), |(_, _, out)| out.clone())
                }
            }
        } else {
            drop(self.replay.take());
            crate::reactive::untracked(|| replay(false))
        };
        match &mut memo {
            Some((o, b, v)) => {
                if !Rc::ptr_eq(o, ops) {
                    *o = Rc::clone(ops);
                }
                b.clone_from(base);
                v.clone_from(&out);
            }
            None => memo = Some((Rc::clone(ops), base.clone(), out.clone())),
        }
        self.memo = memo;
        out
    }
}

/// Its memo holds the text as shown: a resolve that finds it unchanged
/// shares it, copying nothing.
pub(super) type TextBinding = Tracked<dyn Fn() -> Vec<crate::element::Span>, BoundText>;

pub(super) fn same_bound_text(a: &BoundText, b: &BoundText) -> bool {
    a.content == b.content
        && match (&a.spans, &b.spans) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.len() == b.len()
                    && a.iter().zip(b.iter()).all(|(a, b)| {
                        a.range == b.range
                            && a.style == b.style
                            && match (a.bindings.ops(), b.bindings.ops()) {
                                (None, None) => true,
                                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                                _ => false,
                            }
                            && match (&a.node, &b.node) {
                                (None, None) => true,
                                (Some(a), Some(b)) => a.ptr_eq(b),
                                _ => false,
                            }
                    })
            }
            _ => false,
        }
}

pub(super) type DrawBinding = Tracked<dyn Fn() -> crate::chunk::Drawing, crate::chunk::Drawing>;
