//! Pass-local test instrumentation. Each worker observes its own subtree.
use super::{Measure, Node, NodeStyle, Passes, RunStats, Schedule, Stats, View};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use taffy::{LayoutInput, LayoutOutput};

#[derive(Clone, Debug)]
pub(super) struct Pass {
    epoch: Arc<AtomicU64>,
    id: u64,
    detailed: bool,
}

crate::engine::engine_local! {
    [Shared("test observer scope is installed and restored around each root and worker job")] static CURRENT: std::cell::RefCell<Option<Pass>> = const { std::cell::RefCell::new(None) };
}

pub(super) struct Scope(Option<Pass>);
impl Drop for Scope {
    fn drop(&mut self) {
        CURRENT.with(|c| c.replace(self.0.take()));
    }
}

pub(super) fn enter(pass: Option<Pass>) -> Scope {
    Scope(CURRENT.with(|c| c.replace(pass)))
}

pub(super) fn current() -> Option<Pass> {
    CURRENT.with(|c| c.borrow().clone())
}

static TRACE_IDS: crate::engine::IdKind = crate::engine::IdKind::new("layout trace");

/// Bits delivered by an algorithm, for attributing otherwise identical probes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObservedAnswer {
    /// Width and height delivered to this caller, as bits.
    pub size: [u32; 2],
    /// First and last offsets, in bits, from the border-box top.
    pub baselines: [Option<u32>; 2],
    /// Positive and negative components remain distinct in each set.
    pub margins: [taffy::CollapsibleMarginSet; 2],
    /// Collapses through to the next sibling.
    pub through: bool,
}

/// One request to a node.
#[derive(Debug, Clone)]
pub struct Question {
    /// Root pass identity.
    pub pass: u64,
    /// Observer identity, stable across moves.
    pub node: u64,
    /// Proposal as sent.
    pub raw: LayoutInput,
    /// Proposal after the algorithm's input projection.
    pub projected: LayoutInput,
    /// Store entry that answered, or the projected key on a miss.
    pub source: LayoutInput,
    /// Engine key of that source, for diagnostics.
    pub key: super::TraceKey,
    /// Descendant placement bits at the instant this layout returned.
    pub boxes: Vec<u32>,
    /// A caller up the active path is resolving an intrinsic inline limit.
    pub intrinsic_origin: bool,
    /// Inline and block size, first and last baseline, collapsed margins
    /// and collapse-through, in their exact bit representations.
    pub answer: ObservedAnswer,
    /// Whether the node ran for this request.
    pub ran: bool,
}

/// Today's request interpreted in ADR-0055's three-question vocabulary.
#[derive(Debug, PartialEq, Eq)]
pub enum QuestionKind {
    /// A width contribution.
    Intrinsic,
    /// A size under a proposal.
    Measure,
    /// Placement, including hidden placement.
    Layout,
}

impl Question {
    /// Equality of the observed measure identities. Cold output replay
    /// remains independent of projection and compares the original inputs.
    pub fn same_measure(&self, other: &Self) -> bool {
        self.kind() == QuestionKind::Measure && other.kind() == QuestionKind::Measure && self.key.matches(other.key)
    }

    /// First differing retained field explaining two runs with equal answers.
    pub fn split_read(&self, other: &Self) -> &'static str {
        if self.kind() == QuestionKind::Intrinsic {
            "intrinsic_pair"
        } else {
            self.key.difference(other.key)
        }
    }

    /// The operation requested by the caller, before projection.
    pub fn kind(&self) -> QuestionKind {
        if self.raw.run_mode != taffy::RunMode::ComputeSize {
            QuestionKind::Layout
        } else if self.raw.axis == taffy::RequestedAxis::Horizontal {
            QuestionKind::Intrinsic
        } else {
            QuestionKind::Measure
        }
    }
}

pub(super) fn intrinsic(p: LayoutInput) -> bool {
    // A measure at a keyword now resolves that keyword first. The
    // measure itself is not work inside the pair traversal.
    super::intrinsic::horizontal(p)
}

/// Diagnostic engine mutations, local to the node being probed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TraceVariant {
    /// Production projection and storage.
    #[default]
    Normal,
    /// Evict the preceding measure before each new store.
    Evict,
    /// Project every measure to a single known width.
    DropWidth,
    /// Drop both measured lines when keeping the answer.
    DropBaseline,
    /// Refuse reuse across available heights.
    KeyHeight,
    /// Include available height in a width-only key.
    IntrinsicHeight,
    /// Use full placement to answer a width question.
    IntrinsicLayout,
    /// Simulate contribution code ignoring the shared keyword rule.
    StaleKeyword,
    /// Drop the maximum in the shared hypothetical main size.
    UnclampedFlexItem,
    /// Simulate a row that still freezes an inflexible item at its raw basis.
    StaleRowBasis,
    /// Use the old row contribution without the flex fraction.
    StaleRowFraction,
    /// Project away a wrapping column's available block size.
    DropAvailableHeight,
    /// Project away the block size that positions a baseline.
    DropLineHeight,
    /// Bypass the answer store during independent cold execution.
    Uncached,
    /// Omit the definiteness getter's read.
    ForgetDefiniteness,
    /// Omit the block limit getter's read.
    ForgetLimit,
    /// Disregard masked fields at lookup.
    IgnoreMask,
    /// Preserve the resolved margin but change its components.
    CorruptMargin,
    /// Change only collapse-through.
    CorruptThrough,
}

#[derive(Debug, Default)]
pub(super) struct Replay {
    pub(super) probes: Vec<(LayoutInput, LayoutOutput)>,
    pub(super) widths: Vec<(LayoutInput, super::intrinsic::Widths)>,
}

#[derive(Debug, Default)]
pub(super) struct Trace {
    pub(super) intrinsic_parent: bool,
    pub(super) intrinsic_run: bool,
    pub(super) variant: TraceVariant,
    pub(super) served: Option<LayoutInput>,
    pub(super) raw: Option<LayoutInput>,
    pass: u64,
    node: u64,
    epoch: Option<Arc<AtomicU64>>,
    root_epoch: Option<Arc<AtomicU64>>,
    #[cfg(debug_assertions)]
    runs: smallvec::SmallVec<[LayoutInput; 2]>,
    pub(super) summary: Passes,
    pub(super) events: Option<Vec<Question>>,
    // Deep-chain replay alone. Each root question still builds a fresh
    // tree. Within it the same raw child measure can recur exponentially.
    pub(super) replay: Option<Box<Replay>>,
}

impl Trace {
    pub(super) fn begin(&mut self) -> Scope {
        // Release has no pass counters. Install a pass only for a trace.
        if !cfg!(debug_assertions) && self.events.is_none() {
            return enter(None);
        }
        let epoch = self.root_epoch.get_or_insert_with(Default::default);
        let id = super::next_run();
        epoch.store(id, Ordering::Relaxed);
        let pass = Pass {
            epoch: epoch.clone(),
            id,
            detailed: self.events.is_some(),
        };
        self.intrinsic_parent = false;
        self.epoch = Some(epoch.clone());
        enter(Some(pass))
    }

    pub(super) fn valid(&self) -> bool {
        self.epoch
            .as_ref()
            .is_none_or(|e| e.load(Ordering::Relaxed) == self.pass)
    }

    pub(super) fn sync(&mut self) {
        CURRENT.with(|c| {
            let cell = c.borrow();
            let Some(p) = cell.as_ref() else { return };
            if self.pass == p.id {
                return;
            }
            self.epoch = Some(p.epoch.clone());
            self.pass = p.id;
            if self.node == 0 {
                self.node = crate::engine::unique_id(&TRACE_IDS);
            }
            self.summary = Passes::default();
            #[cfg(debug_assertions)]
            self.runs.clear();
            if p.detailed {
                self.events.get_or_insert_with(Vec::new).clear();
            } else {
                self.events = None;
            }
        });
    }

    pub(super) fn observe<S: NodeStyle, L>(
        &mut self,
        children: &[Node<S, L>],
        raw: LayoutInput,
        projected: LayoutInput,
        reads: super::Reads,
        ran: bool,
        out: &LayoutOutput,
    ) {
        self.sync();
        if !cfg!(debug_assertions) && self.events.is_none() {
            return;
        }
        let key = super::TraceKey::observed(&projected, reads);
        if ran {
            #[cfg(debug_assertions)]
            if raw.run_mode == taffy::RunMode::ComputeSize {
                let repeated = self.runs.iter().any(|p| same_request(p, &raw));
                self.summary.observe_measure(&raw, repeated);
                if !repeated {
                    self.runs.push(raw);
                }
            }
            self.summary.record_projection(&projected, key);
            self.summary.answer_projection(&projected, key, out.size.height);
        }
        let representative = if ran {
            projected
        } else {
            self.served.take().unwrap_or(projected)
        };
        let intrinsic_origin = self.intrinsic_parent || intrinsic(raw);
        if let Some(events) = &mut self.events {
            let answer = ObservedAnswer {
                size: [out.size.width.to_bits(), out.size.height.to_bits()],
                baselines: [
                    out.baselines.first.map(f32::to_bits),
                    out.baselines.last.map(f32::to_bits),
                ],
                margins: [out.top_margin, out.bottom_margin],
                through: out.margins_can_collapse_through,
            };
            let mut boxes = Vec::new();
            if raw.run_mode != taffy::RunMode::ComputeSize {
                placements(children, &mut boxes);
            }
            events.push(Question {
                pass: self.pass,
                node: self.node,
                raw,
                projected,
                source: representative,
                key,
                boxes,
                ran,
                intrinsic_origin,
                answer,
            });
        }
    }
}

/// Compare proposal values bitwise, retaining keywords and optionality.
pub fn same_request(a: &LayoutInput, b: &LayoutInput) -> bool {
    let space = |s| match s {
        taffy::AvailableSpace::Definite(x) => (0, f32::to_bits(x)),
        taffy::AvailableSpace::MinContent => (1, 0),
        taffy::AvailableSpace::MaxContent => (2, 0),
    };
    let bits = |p: &LayoutInput| {
        [
            p.known_dimensions.width,
            p.known_dimensions.height,
            p.parent_size.width,
            p.parent_size.height,
        ]
        .map(|x| x.map(f32::to_bits))
    };
    a.axis == b.axis
        && a.run_mode == b.run_mode
        && a.sizing_mode == b.sizing_mode
        && a.known_dimensions_are_definite == b.known_dimensions_are_definite
        && a.vertical_margins_are_collapsible == b.vertical_margins_are_collapsible
        && bits(a) == bits(b)
        && space(a.available_space.width) == space(b.available_space.width)
        && space(a.available_space.height) == space(b.available_space.height)
}

fn placements<S: NodeStyle, L>(children: &[Node<S, L>], out: &mut Vec<u32>) {
    for child in children {
        let l = &child.layout;
        out.push(l.order);
        out.extend(
            [
                l.location.x,
                l.location.y,
                l.size.width,
                l.size.height,
                l.scrollbar_size.width,
                l.scrollbar_size.height,
            ]
            .map(f32::to_bits),
        );
        for r in [l.margin, l.border, l.padding, l.scrollable_overflow_rect] {
            out.extend([r.left, r.right, r.top, r.bottom].map(f32::to_bits));
        }
        let (x, y) = child.scroll_reversed;
        out.extend([u32::from(x), u32::from(y)]);
        placements(&child.children, out);
    }
}

impl<S: NodeStyle, L> Node<S, L> {
    /// Run a diagnostic parent in one pass. Its child requests use the
    /// ordinary engine entry and cache, including worker dispatch.
    pub fn question_pass(&mut self, parent: &mut dyn FnMut(&mut Self)) {
        let _scope = self.trace.begin();
        parent(self);
    }

    /// Select a mutation for this node only.
    pub fn trace_variant(&mut self, variant: TraceVariant) {
        self.trace.variant = variant;
    }

    /// Execute a root request inside a diagnostic parent's active pass.
    pub fn trace_root(&mut self, space: taffy::Size<taffy::AvailableSpace>, cx: &mut L::Cx, schedule: Schedule) -> Stats
    where
        L: Measure,
    {
        self.compute_pass(space, cx, schedule)
    }

    /// Share bit-identical child subproblems within one fresh replay of a
    /// chain. No projection, placement or live cache participates.
    pub fn replay_chain(&mut self) {
        for c in &mut self.children {
            c.trace.replay = Some(Box::default());
            c.replay_chain();
        }
    }

    /// Capture raw proposals on subsequent passes of this tree.
    pub fn trace_questions(&mut self) {
        self.trace.events.get_or_insert_with(Vec::new);
    }

    /// This node's questions in the latest captured pass.
    pub fn questions(&self) -> &[Question] {
        if self.trace.valid() {
            self.trace.events.as_deref().unwrap_or_default()
        } else {
            &[]
        }
    }
}

/// Send an actual question to this node with the normal projection and cache.
pub fn trace_ask<S: NodeStyle, L: Measure>(node: &mut Node<S, L>, input: LayoutInput, cx: &mut L::Cx) -> LayoutOutput {
    node.trace_ask_on(input, cx, Schedule::default())
}

impl<S: NodeStyle, L: Measure> Node<S, L> {
    /// Send a parent proposal through the normal cache on a chosen schedule.
    pub fn trace_ask_on(&mut self, input: LayoutInput, cx: &mut L::Cx, schedule: Schedule) -> LayoutOutput {
        let mut stats = RunStats {
            pass: current().map_or_else(super::next_run, |p| p.id),
            ..RunStats::default()
        };
        super::compute(self, input, None, cx, schedule, &mut stats)
    }
}

fn uncached<S: NodeStyle, L>(node: &mut Node<S, L>) {
    node.trace.variant = TraceVariant::Uncached;
    for c in &mut node.children {
        uncached(c);
    }
}

/// Run a freshly constructed subtree at an unprojected proposal.
pub fn cold_answer<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    input: LayoutInput,
    cx: &mut L::Cx,
) -> LayoutOutput {
    node.recount();
    uncached(node);
    if super::intrinsic::horizontal(input) {
        return super::intrinsic::width(node, input, cx, Schedule::default(), &mut RunStats::default());
    }
    let input = super::intrinsic::resolve(node, input, cx, Schedule::default(), &mut RunStats::default());
    node.trace_algorithm(input, cx)
}

impl<S: NodeStyle, L: Measure> Node<S, L> {
    /// Ask the underlying algorithm with the supplied limits. Exercises
    /// open axes which the normal adapter may have already resolved.
    pub fn trace_algorithm(&mut self, input: LayoutInput, cx: &mut L::Cx) -> LayoutOutput {
        let mut view = View {
            node: self,
            cx,
            schedule: Schedule::default(),
            stats: &mut RunStats::default(),
            placing_root: false,
            grid_measure: None,
            oof_area: taffy::Size::NONE,
        };
        if input.run_mode == taffy::RunMode::PerformHiddenLayout {
            return taffy::compute_hidden_layout(&mut view, taffy::NodeId::new(super::SELF));
        }
        super::run_own(&mut view, input, None)
    }
}
