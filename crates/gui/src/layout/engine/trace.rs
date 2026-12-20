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
    caller: Option<LayoutInput>,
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
    /// Content overflow delivered to the parent.
    pub overflow: taffy::Rect<f32>,
    /// Min and max together, including the endpoint not selected by this request.
    pub pair: Option<[f32; 2]>,
    /// Proposal as sent.
    pub raw: LayoutInput,
    /// Whether the caller asked for alignment lines.
    pub wants_baselines: bool,
    /// Projected run active when the request was issued, including on
    /// workers. Local verification and viewport requests have no caller.
    pub caller: Option<LayoutInput>,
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
    /// D444 single-child algorithm with this many redundant cache hits.
    Repeat(u8),
    /// D442 broken built-in dispatching both adjacent heights.
    BranchHeight,
    /// D442 broken built-in dispatching both children of the width.
    BranchWidth,
    /// Evict the preceding measure before each new store.
    Evict,
    /// Project every measure to a single known width.
    DropWidth,
    /// Drop both measured lines when keeping the answer.
    DropBaseline,
    /// D445 broken baseline alignment that requests only the child's size.
    SkipBaselineDemand,
    /// D446 broken projection counts forwarding as a read.
    ForwardIsRead,
    /// Ignore the selected child's inherited limit read.
    SkipPropagation,
    /// Use a forwarded number without observing the limit.
    SkipForwardValue,
    /// On a hit inherit the last run's mask instead of the selected entry's.
    LastRunOnHit,
    /// Discard the basis and minimum forwards when a cross keyword is present.
    DropKeywordForward,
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
    pub(super) probes: Vec<(super::Request, LayoutOutput, super::Reads)>,
    pub(super) widths: Vec<(LayoutInput, super::intrinsic::Widths)>,
}

#[derive(Debug, Default)]
pub(super) struct Trace {
    pub(super) previous_run: super::Reads,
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
    runs: smallvec::SmallVec<[super::Request; 2]>,
    questions_started: usize,
    inline: smallvec::SmallVec<[(super::cache::Kind, u32); 2]>,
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
        self.open()
    }

    /// A pass in every build: what a diagnostic parent asks in it is one
    /// pass ([`Node::question_pass`]), as the engine's own pass is, so an
    /// answer it keeps for the pass is kept in release too.
    pub(super) fn open(&mut self) -> Scope {
        let epoch = self.root_epoch.get_or_insert_with(Default::default);
        let id = super::next_run();
        epoch.store(id, Ordering::Relaxed);
        let pass = Pass {
            epoch: epoch.clone(),
            id,
            detailed: self.events.is_some(),
            caller: None,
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

    fn sync(&mut self) {
        CURRENT.with(|c| {
            if let Some(p) = c.borrow().as_ref() {
                self.sync_pass(p);
            }
        });
    }

    fn sync_pass(&mut self, p: &Pass) {
        if self.pass == p.id {
            return;
        }
        self.epoch = Some(p.epoch.clone());
        self.pass = p.id;
        if self.node == 0 {
            self.node = crate::engine::unique_id(&TRACE_IDS);
        }
        self.summary = Passes::default();
        self.questions_started = 0;
        self.inline.clear();
        #[cfg(debug_assertions)]
        self.runs.clear();
        if p.detailed {
            self.events.get_or_insert_with(Vec::new).clear();
        } else {
            self.events = None;
        }
    }

    pub(super) fn last(&mut self) -> Option<&mut Question> {
        if !self.valid() {
            return None;
        }
        self.events.as_mut()?.last_mut()
    }

    /// Keep attribution through a width-only caller even though it does
    /// not itself enter the size budget.
    pub(super) fn pair(input: LayoutInput) -> Option<Scope> {
        let mut pass = current()?;
        pass.caller = Some(input);
        Some(enter(Some(pass)))
    }

    /// Count cache misses at algorithm entry. Ordinary pair traversals
    /// don't ask for sizes. Only column-wrap enters from the pair path.
    pub(super) fn start(&mut self, input: LayoutInput) -> Option<Scope> {
        // The testing feature is also enabled by dev dependencies of
        // release examples. Only an active observer has a caller to save.
        let mut pass = current()?;
        self.sync_pass(&pass);
        self.questions_started = self.questions_started.saturating_add(1);
        let inline = super::cache::axis_key(input.known_dimensions.width, input.available_space.width);
        if !self.inline.contains(&inline) {
            self.inline.push(inline);
        }
        pass.caller = Some(input);
        Some(enter(Some(pass)))
    }

    pub(super) fn observe<S: NodeStyle, L>(
        &mut self,
        children: &[Node<S, L>],
        raw: LayoutInput,
        super::Request {
            input: projected,
            wants_baselines,
        }: super::Request,
        reads: super::Reads,
        ran: bool,
        out: &LayoutOutput,
    ) {
        self.sync();
        if !cfg!(debug_assertions) && self.events.is_none() {
            return;
        }
        let key = super::TraceKey::observed(&projected, reads).demand(wants_baselines);
        if ran {
            #[cfg(debug_assertions)]
            if raw.run_mode == taffy::RunMode::ComputeSize {
                let repeated = self
                    .runs
                    .iter()
                    .any(|p| p.wants_baselines == wants_baselines && same_request(&p.input, &raw));
                self.summary.observe_measure(&raw, repeated);
                if !repeated {
                    self.runs.push(super::Request::new(raw, wants_baselines));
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
                overflow: out.scrollable_overflow_rect,
                pair: None,
                raw,
                wants_baselines,
                caller: current().and_then(|p| p.caller),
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
    /// D440 distinct projected inline limits and started runs in this pass.
    pub fn edge_work(&self) -> (usize, usize) {
        if self.trace.valid() {
            (self.trace.inline.len(), self.trace.questions_started)
        } else {
            (0, 0)
        }
    }

    /// Run a diagnostic parent in one pass. Its child requests use the
    /// ordinary engine entry and cache, including worker dispatch.
    pub fn question_pass(&mut self, parent: &mut dyn FnMut(&mut Self)) {
        let _scope = self.trace.open();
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

/// Broken single-child algorithms for R5. Both branches go through
/// normal projection and caching, including overlapping height requests.
pub(super) fn branch<S: NodeStyle, L: Measure>(view: &mut View<'_, S, L>, input: super::In<'_>) -> LayoutOutput {
    let known = input.known();
    let mut result = LayoutOutput::HIDDEN;
    let variant = view.node.trace.variant;
    let count = match variant {
        TraceVariant::Repeat(extra) => extra.saturating_add(1),
        _ => 2,
    };
    for index in 0..count {
        let offset = f32::from(index);
        let mut size = known;
        if variant == TraceVariant::BranchWidth {
            size.width = Some(2. * known.width.unwrap_or(0.) + offset);
        } else if variant == TraceVariant::BranchHeight {
            size.height = Some(known.height.unwrap_or(0.) + offset);
        }
        let ask = LayoutInput {
            axis: taffy::RequestedAxis::Both,
            run_mode: taffy::RunMode::ComputeSize,
            known_dimensions: size,
            available_space: if matches!(variant, TraceVariant::Repeat(_)) {
                input.available()
            } else {
                size.map(|v| v.map_or(taffy::AvailableSpace::MaxContent, taffy::AvailableSpace::Definite))
            },
            ..LayoutInput::HIDDEN
        };
        result = view.child_output(taffy::NodeId::new(0), ask, None);
    }
    result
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
        super::compute_against(
            self,
            super::Request::new(input, true),
            None,
            cx,
            schedule,
            &mut stats,
            None,
        )
    }
}

fn uncached<S: NodeStyle, L>(node: &mut Node<S, L>) {
    node.trace.variant = TraceVariant::Uncached;
    for c in &mut node.children {
        uncached(c);
    }
}

/// Replay the unprojected proposal, including its original baseline demand.
pub fn cold_answer<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    input: LayoutInput,
    wants_baselines: bool,
    cx: &mut L::Cx,
) -> LayoutOutput {
    node.recount();
    uncached(node);
    if super::intrinsic::horizontal(input) {
        return super::intrinsic::width(node, input, cx, Schedule::default(), &mut RunStats::default());
    }
    let input = super::intrinsic::resolve(node, input, cx, Schedule::default(), &mut RunStats::default());
    node.run_algorithm(super::Request::new(input, wants_baselines), cx)
}

impl<S: NodeStyle, L: Measure> Node<S, L> {
    /// Ask the underlying algorithm with the supplied limits. Exercises
    /// open axes which the normal adapter may have already resolved.
    pub fn trace_algorithm(&mut self, input: LayoutInput, cx: &mut L::Cx) -> LayoutOutput {
        self.run_algorithm(super::Request::new(input, true), cx)
    }

    fn run_algorithm(
        &mut self,
        super::Request { input, wants_baselines }: super::Request,
        cx: &mut L::Cx,
    ) -> LayoutOutput {
        let mut view = View {
            node: self,
            cx,
            schedule: Schedule::default(),
            stats: &mut RunStats::default(),
            placing_root: false,
            wants_baselines,
            reads: super::Reads::default(),
            grid_measure: None,
            oof_area: taffy::Size::NONE,
        };
        if input.run_mode == taffy::RunMode::PerformHiddenLayout {
            return taffy::compute_hidden_layout(&mut view, taffy::NodeId::new(super::SELF));
        }
        super::run_own(&mut view, super::domain::Asked::admit(input), None).into_output()
    }
}
