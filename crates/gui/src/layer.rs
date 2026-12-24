//! Floating layers the engine knows (ADR-0024): every dialog, popover,
//! menu, select, tooltip or hover card is a [`Layer`] given to the node
//! that is its dismissable region ([`crate::Div::layer`]), inside a
//! [`crate::deferred`] subtree. The engine keeps them as a stack in the
//! order they opened, which is also the order they paint in (layout lays
//! deferred subtrees out in opening order, as portals appended to `<body>`
//! stack), and decides, for each input, which of them a press outside, a
//! focus outside, a scroll or Escape asks to close; the layer's owner
//! answers each request and may veto it ([`Dismiss`]).
//!
//! **Inside** is decided once, by ownership: a node is inside a layer when
//! it is in the layer's region, or in a layer owned by a node inside it
//! (the layer a node in the region opened, however deep), or, for a layer
//! that is not modal, in the subtree of the layer's own owner (its
//! trigger: a press on it toggles the layer rather than dismissing it and
//! opening it again), or of the node it names as what opened it
//! ([`Layer::opener`]). The owner of a deferred subtree is the node it was
//! declared in. Reka decides by DOM order, so a later unrelated layer is
//! "inside" every earlier one; here it is not.
//!
//! **Modal** is a fact of the engine: below the top modal layer's deferred
//! subtree nothing is hit, hovered, scrolled or pressed, the compositor
//! scrolls nothing (a barrier in its hit table), and assistive technology
//! is told the layer is modal and the rest is hidden.

use std::cell::RefCell;
use std::rc::Rc;

use crate::events::Modifiers;
use crate::focus::FocusScope;
use crate::layout::Frame;

/// What a pointer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerKind {
    /// Pointer controlled by a mouse.
    Mouse,
    /// Pointer controlled by a pen tip.
    Pen,
    /// Direct touch contact.
    Touch,
}

/// Which button a press is of; a touch or a pen's tip is `Primary`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerButton {
    /// Button used for ordinary activation.
    Primary,
    /// Button used for a context menu.
    Secondary,
    /// Auxiliary middle button.
    Middle,
    /// Platform-specific additional button number.
    Other(u16),
}

/// A press outside a layer: where (window pixels), by what, which button,
/// which modifiers. A mouse or pen press counts as it goes down, on any
/// button; a touch counts once it is a tap ([`crate::gesture`]).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct PointerOutside {
    /// Horizontal press position in window coordinates.
    pub x: f32,
    /// Vertical press position in window coordinates.
    pub y: f32,
    /// Device that produced the outside press.
    pub kind: PointerKind,
    /// Button that was pressed outside the layer.
    pub button: PointerButton,
    /// Modifiers held at the time of the press.
    pub modifiers: Modifiers,
}

#[cfg(any(test, feature = "testing"))]
impl PointerOutside {
    /// Construct an outside press for testing a layer's dismiss handler.
    #[must_use]
    pub const fn for_test(x: f32, y: f32, kind: PointerKind, button: PointerButton, modifiers: Modifiers) -> Self {
        Self {
            x,
            y,
            kind,
            button,
            modifiers,
        }
    }
}

/// Why the engine asks a layer to close.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DismissReason {
    /// Escape, to the top layer that takes it, while no input method composes.
    Escape,
    /// A press outside it (see the module's "inside").
    PointerOutside(PointerOutside),
    /// Focus came to a node outside it.
    FocusOutside,
    /// A scroll container holding its owner scrolled.
    Scroll,
    /// Code asked, through its [`LayerHandle`].
    Programmatic,
}

/// A layer owner's answer to a dismiss request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dismiss {
    /// It closes (the owner wrote its open state). The answer with no
    /// veto asked (a layer with none closes).
    #[default]
    Close,
    /// It stays: the request is refused. The input that caused it goes on
    /// as it would have (a vetoed press outside still presses what it is on).
    Veto,
}

/// Which requests a layer takes; the others are never made to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DismissPolicy {
    /// Whether Escape requests dismissal.
    pub escape: bool,
    /// Whether pressing outside the layer requests dismissal.
    pub pointer_outside: bool,
    /// Whether moving keyboard focus outside requests dismissal.
    pub focus_outside: bool,
    /// Whether scrolling an ancestor of the anchor requests dismissal.
    pub scroll: bool,
}

impl DismissPolicy {
    /// Escape, a press outside and focus outside: reka's `DismissableLayer`.
    pub const DEFAULT: Self = Self {
        escape: true,
        pointer_outside: true,
        focus_outside: true,
        scroll: false,
    };
    /// Nothing closes it but its owner.
    pub const NONE: Self = Self {
        escape: false,
        pointer_outside: false,
        focus_outside: false,
        scroll: false,
    };

    /// Whether Escape requests dismissal.
    #[must_use]
    pub const fn escape(self, on: bool) -> Self {
        Self { escape: on, ..self }
    }

    /// Whether pressing outside the layer requests dismissal.
    #[must_use]
    pub const fn pointer_outside(self, on: bool) -> Self {
        Self {
            pointer_outside: on,
            ..self
        }
    }

    /// Whether moving keyboard focus outside requests dismissal.
    #[must_use]
    pub const fn focus_outside(self, on: bool) -> Self {
        Self {
            focus_outside: on,
            ..self
        }
    }

    /// Whether scrolling requests dismissal.
    #[must_use]
    pub const fn scroll(self, on: bool) -> Self {
        Self { scroll: on, ..self }
    }

    /// Whether a request for `reason` is made to a layer with this policy.
    #[must_use]
    pub const fn takes(self, reason: &DismissReason) -> bool {
        match reason {
            DismissReason::Escape => self.escape,
            DismissReason::PointerOutside(_) => self.pointer_outside,
            DismissReason::FocusOutside => self.focus_outside,
            DismissReason::Scroll => self.scroll,
            DismissReason::Programmatic => true,
        }
    }
}

impl Default for DismissPolicy {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// What the owner of a layer is asked.
pub type DismissHandler = Rc<dyn Fn(&DismissReason) -> Dismiss>;

/// The policy declaration keeps the owner its callbacks belong to even
/// when layout evaluates it in a later frame.
pub(crate) struct BoundLayer {
    pub(crate) owner: Option<crate::reactive::OwnerId>,
    pub(crate) read: Rc<dyn Fn() -> Rc<Layer>>,
}

/// A [`DismissHandler`] with its owner as it was given (ADR-0036): the
/// gate asks that owner as it would run.
type Answer = (crate::engine::Kept, DismissHandler);

/// What a layer asks for each key ([`Layer::on_key`]), with its owner as in
/// [`Answer`].
type KeyAnswer = (crate::engine::Kept, Rc<dyn Fn(&crate::KeyEvent) -> bool>);

/// A floating layer as the engine keeps it: modal or not, the requests it
/// takes, who answers them, and the focus scope over its region.
#[derive(Clone, Default)]
pub struct Layer {
    pub(crate) modal: bool,
    pub(crate) policy: DismissPolicy,
    pub(crate) on_dismiss: Option<Answer>,
    pub(crate) scope: Option<FocusScope>,
    pub(crate) handle: Option<LayerHandle>,
    /// Nothing in its region is a Tab stop ([`Self::tab_stops`]).
    pub(crate) untabbable: bool,
    /// A branch ([`Self::branch`]).
    pub(crate) branch: bool,
    /// What opened it by code ([`Self::opener`]).
    pub(crate) opener: Option<crate::focus::FocusId>,
    /// Asked for each key before what holds focus ([`Self::on_key`]).
    pub(crate) keys: Option<KeyAnswer>,
}

impl Layer {
    /// A layer that is not modal, takes [`DismissPolicy::DEFAULT`], has no
    /// focus scope and no one answering (its requests go unanswered).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Modal: nothing below its deferred subtree takes the pointer, the
    /// wheel or assistive technology's attention.
    #[must_use]
    pub fn modal(self, modal: bool) -> Self {
        Self { modal, ..self }
    }

    /// Set which events can request dismissal of this layer.
    #[must_use]
    pub fn dismiss(self, policy: DismissPolicy) -> Self {
        Self { policy, ..self }
    }

    /// Answer each dismiss request: close (and say so) or veto.
    #[must_use]
    pub fn on_dismiss(self, f: impl Fn(&DismissReason) -> Dismiss + 'static) -> Self {
        Self {
            on_dismiss: Some((crate::engine::Kept::new(crate::engine::Site::Dismiss), Rc::new(f))),
            ..self
        }
    }

    /// Keep focus as `scope` says while the layer is open.
    #[must_use]
    pub fn focus_scope(self, scope: FocusScope) -> Self {
        Self {
            scope: Some(scope),
            ..self
        }
    }

    /// Whether the nodes in its region are Tab stops (default true). Not,
    /// each still takes focus from code and the pointer, and Tab goes on
    /// from one holding focus (reka's hover card sets `tabindex="-1"` on
    /// every one inside it).
    #[must_use]
    pub fn tab_stops(self, stops: bool) -> Self {
        Self {
            untabbable: !stops,
            ..self
        }
    }

    /// A branch of every other layer (reka's `DismissableLayerBranch`): a
    /// press or focus in its region is outside none of them (pressing a
    /// toast leaves an open popover open). It takes no request itself
    /// unless its policy says so.
    #[must_use]
    pub fn branch(self) -> Self {
        Self { branch: true, ..self }
    }

    /// For a layer that is not modal: the node holding focus `id` (what
    /// held focus as code opened it, a toggle outside its owner) is inside
    /// it, as its owner is, so a press or focus there asks nothing and its
    /// click toggles the layer once (reka's non-modal dialog,
    /// `getFocusedBeforeOpen`).
    #[must_use]
    pub fn opener(self, id: Option<crate::focus::FocusId>) -> Self {
        Self { opener: id, ..self }
    }

    /// While it is open, ask `f` for each key before the node holding focus,
    /// and let no input method type: a menu over a text input that keeps its
    /// focus. `true` takes the key; else it goes on as it would have.
    #[must_use]
    pub fn on_key(self, f: impl Fn(&crate::KeyEvent) -> bool + 'static) -> Self {
        Self {
            keys: Some((crate::engine::Kept::new(crate::engine::Site::Dismiss), Rc::new(f))),
            ..self
        }
    }

    /// Let code ask it to close through `handle` ([`LayerHandle::dismiss`]).
    #[must_use]
    pub fn handle(self, handle: LayerHandle) -> Self {
        Self {
            handle: Some(handle),
            ..self
        }
    }

    /// Whether the layer blocks interaction below it.
    #[must_use]
    pub fn is_modal(&self) -> bool {
        self.modal
    }

    /// Return the configured dismissal rules.
    #[must_use]
    pub fn policy(&self) -> DismissPolicy {
        self.policy
    }

    /// Return the focus management rules, when this layer has a scope.
    #[must_use]
    pub fn scope(&self) -> Option<FocusScope> {
        self.scope
    }

    /// Ask its owner, if it takes `reason`; `None` when it does not, or no
    /// one answers.
    pub(crate) fn ask(&self, reason: &DismissReason) -> Option<Dismiss> {
        if !self.policy.takes(reason) {
            return None;
        }
        // The owner's closure, through the one gate: a fork asks no one
        // (ADR-0028, rule 5), and a request no one answers is not taken.
        self.on_dismiss.as_ref().and_then(|(kept, f)| kept.call(|| f(reason)))
    }
}

/// The layer handles made, numbered.
static NEXT_HANDLE: crate::engine::IdKind = crate::engine::IdKind::new("layer handle");

crate::engine::engine_local! {
    /// Who answers each handle's requests, as the last settled frame has it.
    [Fresh] static ANSWERS: RefCell<Vec<(LayerHandle, Answer)>> = const { RefCell::new(Vec::new()) };
}

/// A layer's name for code: made once (a component's setup), given to its
/// [`Layer`], used to ask it to close.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LayerHandle(u64);

impl Default for LayerHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl LayerHandle {
    /// Allocate a distinct identity for tracking one layer across frames.
    #[must_use]
    pub fn new() -> Self {
        Self(crate::engine::unique_id(&NEXT_HANDLE))
    }

    /// Whether a layer with this handle is open in the last frame.
    #[must_use]
    pub fn is_open(self) -> bool {
        ANSWERS.with(|a| a.borrow().iter().any(|(h, _)| *h == self))
    }

    /// Ask the layer to close ([`DismissReason::Programmatic`]); its
    /// owner's answer, `None` when no such layer is open.
    pub fn dismiss(self) -> Option<Dismiss> {
        let (kept, f) = ANSWERS.with(|a| {
            a.borrow()
                .iter()
                .find(|(h, _)| *h == self)
                .map(|(_, (k, f))| (*k, Rc::clone(f)))
        })?;
        // The owner's closure, through the one gate (ADR-0028, rule 5;
        // its owner asked, ADR-0036).
        kept.call(|| f(&DismissReason::Programmatic))
    }
}

/// One layer of a frame: its region's node, the deferred subtree (frame
/// layer number) it is in, that subtree's owner, and what it is.
#[derive(Clone)]
pub(crate) struct Entry {
    pub(crate) node: usize,
    pub(crate) layer: usize,
    pub(crate) owner: Option<usize>,
    pub(crate) spec: Rc<Layer>,
}

/// The layers of one frame, bottom first (opening order, which is paint
/// order), and what the top modal one blocks.
#[derive(Clone, Default)]
pub(crate) struct Stack {
    pub(crate) entries: Vec<Entry>,
    /// Per frame layer number, the node that owns it (`None` for the main
    /// tree, and for a subtree whose owner is not in the frame).
    pub(crate) owners: Vec<Option<usize>>,
    /// The first layer that takes input. Zero when none is blocked.
    pub(crate) floor_layer: usize,
    /// The entry of the top modal layer.
    pub(crate) modal: Option<usize>,
    /// Which frame this was read from and the last slot edit it saw.
    read: crate::layout::ReadAt,
}

impl Stack {
    /// The layers of `frame`, kept from the last call while it is the same
    /// frame. Every table it keeps is brought up to date by the one read
    /// of the frame's change log: written in place since, it costs what
    /// was written. Owners stay because a write in place preserves paths.
    /// Rebuilt, the whole frame is read, into the same buffers, so a frame
    /// without layers costs no allocation.
    pub(crate) fn refresh(&mut self, frame: &Frame) {
        use crate::layout::SlotChange;
        match frame.slot_changes.since(&mut self.read) {
            crate::layout::Since::Logged(log) => {
                if log.is_empty() {
                    return;
                }
                if log.iter().any(|edit| !matches!(edit, SlotChange::Changed { .. })) {
                    self.read_all(frame);
                    return;
                }
                for c in log {
                    let Some(i) = frame.at_address(c.slot()) else { continue };
                    crate::interact::visited();
                    let now = self.entry_of(frame, i);
                    match (self.entries.iter().position(|e| e.node == i), now) {
                        (Some(at), Some(e)) => {
                            if let Some(slot) = self.entries.get_mut(at) {
                                *slot = e;
                            }
                        }
                        (Some(at), None) => {
                            self.entries.remove(at);
                        }
                        (None, Some(_)) => {
                            self.read_all(frame);
                            return;
                        }
                        (None, None) => {}
                    }
                }
                self.top();
            }
            crate::layout::Since::Rebuilt | crate::layout::Since::FellBehind => self.read_all(frame),
        }
    }

    /// Node `i`'s entry, if it is a layer shown.
    fn entry_of(&self, frame: &Frame, i: usize) -> Option<Entry> {
        let spec = shown_policy(frame, i)?;
        let n = frame.node(i)?;
        let layer = frame.layer_number(n);
        Some(Entry {
            node: i,
            layer,
            owner: self.owners.get(layer).copied().flatten(),
            spec: Rc::clone(spec),
        })
    }

    /// The top modal layer of the entries, and the floor below it.
    fn top(&mut self) {
        self.modal = self.entries.iter().rposition(|e| e.spec.modal);
        self.floor_layer = self.modal.and_then(|m| self.entries.get(m)).map_or(0, |e| e.layer);
    }

    /// Read every layer of `frame`.
    fn read_all(&mut self, frame: &Frame) {
        self.read_layers(frame);
        self.entries.clear();
        if frame.has_layer_policies() {
            for (i, _) in frame.published_policies() {
                crate::interact::visited();
                if let Some(e) = self.entry_of(frame, i) {
                    self.entries.push(e);
                }
            }
        }
        self.top();
    }

    /// Read each layer's declarer.
    fn read_layers(&mut self, frame: &Frame) {
        self.owners.clear();
        self.owners.push(None);
        self.owners.extend(frame.layers.iter().map(|l| l.owner));
    }
    /// The layers of `frame`.
    pub(crate) fn of(frame: &Frame) -> Self {
        let mut s = Self::default();
        s.refresh(frame);
        s
    }

    /// Whether node `i` is below the top modal layer.
    pub(crate) fn blocked(&self, frame: &Frame, i: usize) -> bool {
        frame
            .node(i)
            .is_some_and(|node| frame.layer_number(node) < self.floor_layer)
    }

    /// The entries that take input (at or above the top modal), top first.
    pub(crate) fn live(&self) -> impl Iterator<Item = &Entry> {
        let from = self.modal.unwrap_or(0);
        self.entries.iter().skip(from).rev()
    }

    /// The top layer that takes keys ([`Layer::on_key`]).
    pub(crate) fn takes_keys(&self) -> Option<&Entry> {
        self.live().find(|e| e.spec.keys.is_some())
    }

    /// Whether node `h` is inside `e` (the module's rule), or in a branch.
    pub(crate) fn inside(&self, frame: &Frame, e: &Entry, h: usize) -> bool {
        self.reaches(frame, e, h, e.owner.filter(|_| !e.spec.modal))
            || (!e.spec.modal
                && e.spec
                    .opener
                    .and_then(|id| crate::focus::node_of(frame, id))
                    .is_some_and(|o| self.reaches(frame, e, h, Some(o))))
            || self
                .entries
                .iter()
                .any(|b| b.spec.branch && b.node != e.node && within(frame, h, b.node))
    }

    /// Whether node `i` is in the region of a layer whose nodes are no Tab
    /// stops ([`Layer::tab_stops`]).
    pub(crate) fn untabbable(&self, frame: &Frame, i: usize) -> bool {
        let layer = frame.node(i).map_or(0, |n| frame.layer_number(n));
        self.entries
            .iter()
            .any(|e| e.spec.untabbable && e.layer == layer && within(frame, i, e.node))
    }

    /// Whether node `h` is in `e`'s focus scope: inside it, not counting its
    /// owner's subtree (a popover's trigger is inside it for dismissing,
    /// and no stop of its Tab ring).
    pub(crate) fn in_scope(&self, frame: &Frame, e: &Entry, h: usize) -> bool {
        self.reaches(frame, e, h, None)
    }

    fn reaches(&self, frame: &Frame, e: &Entry, h: usize, owner: Option<usize>) -> bool {
        let mut i = h;
        for _ in 0..=self.owners.len() {
            if within(frame, i, e.node) || owner.is_some_and(|o| within(frame, i, o)) {
                return true;
            }
            let l = frame.node(i).map_or(0, |n| frame.layer_number(n));
            // Outside its region in its own subtree (a dialog's overlay),
            // or in the main tree outside both: outside.
            if l == 0 || l == e.layer {
                return false;
            }
            match self.owners.get(l).copied().flatten() {
                Some(o) => i = o,
                None => return false,
            }
        }
        false
    }

    /// The top entry with a focus scope that takes input: the active scope.
    pub(crate) fn top_scope(&self) -> Option<&Entry> {
        self.live().find(|e| e.spec.scope.is_some())
    }

    /// Who answers each handle, for [`LayerHandle::dismiss`].
    pub(crate) fn publish(&self) {
        let retired = ANSWERS.with(|a| {
            let mut a = a.borrow_mut();
            let mut retired = Vec::new();
            let mut count = 0_usize;
            for e in &self.entries {
                if let (Some(h), Some((k, f))) = (e.spec.handle, &e.spec.on_dismiss) {
                    match a.get_mut(count) {
                        Some((handle, (owner, callback))) => {
                            *handle = h;
                            *owner = *k;
                            if !Rc::ptr_eq(callback, f) {
                                retired.push(std::mem::replace(callback, Rc::clone(f)));
                            }
                        }
                        None => a.push((h, (*k, Rc::clone(f)))),
                    }
                    count = count.saturating_add(1);
                }
            }
            retired.extend(a.drain(count..).map(|(_, (_, f))| f));
            retired
        });
        drop(retired);
    }
}

/// The policy that participates in the stack at this frame index.
pub(crate) fn shown_policy(frame: &Frame, i: usize) -> Option<&Rc<Layer>> {
    frame.behaviour(i)?.handlers.layer.as_ref().filter(|_| frame.shown(i))
}

/// Whether node `i` is `ancestor` or below it, within one layer.
pub(crate) fn within(frame: &Frame, i: usize, ancestor: usize) -> bool {
    frame.ancestors(i).any(|a| a == ancestor)
}

/// The first node of frame layer `layer`.
pub(crate) fn layer_start(frame: &Frame, layer: usize) -> usize {
    match layer.checked_sub(1) {
        None => frame.first_root().unwrap_or(usize::MAX),
        Some(l) => frame.layers.get(l).map_or(usize::MAX, |l| l.root),
    }
}
