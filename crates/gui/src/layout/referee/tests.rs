//! The identity referee (D039): seeded structural edits through a window,
//! judged frame by frame, and the holes the architect's ruling names
//! (H1–H4) probed one by one.

use crate::hash::Map;
use std::panic::AssertUnwindSafe;
use std::time::Duration;

use super::Referee;
use crate::component::each;
use crate::element::{IntoElement, Positioning, deferred, div, text};
use crate::geometry::NodeId;
use crate::layout::{Frame, LayoutTree, UiState};
use crate::motion::Motion;
use crate::reactive::{Scope, Signal};
use crate::style::Display;
use crate::styled::Styled;
use crate::testing::Rng;
use crate::text::TextSystem;
use crate::{Animation, Element};

#[path = "frame_slot.rs"]
mod frame_slot;

#[test]
fn mounting_120_nested_boxes_fits_the_main_thread_stack() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let chain = (0..120).fold(div().width(8.0).height(8.0).into_element(), |child, _| {
                div().padding(1.0).border(1.0).child(child).into_element()
            });
            let mut tree = LayoutTree::new();
            let frame = tree.layout(
                &chain,
                800.0,
                600.0,
                &UiState::default(),
                &mut Motion::default(),
                &mut TextSystem::new(),
            );
            assert_eq!(frame.len(), 121);
        })
        .expect("spawn layout on the main-thread stack budget")
        .join()
        .expect("mount the full chain");
}

/// One declared node of the generator's tree.
#[derive(Clone, Debug)]
struct M {
    /// Its number, for a binding that panics on it.
    n: u32,
    key: Option<u64>,
    text: bool,
    spans: Vec<u64>,
    hidden: bool,
    /// Declared in a layer of its own (`deferred`).
    layer: bool,
    docked: bool,
    /// A placement-only generator edit can flip this without rebuilding the description.
    bound_dock: Option<usize>,
    /// Alignment reference on this node and the one its deferred layer targets.
    reference: Option<crate::NodeRef>,
    over: Option<crate::NodeRef>,
    /// Made by instance `scopes[i]`.
    inst: Option<usize>,
    /// Leaves with an exit animation.
    exit: bool,
    /// An `each` declared as its first child, over these row keys, before
    /// `kids` (K4GREEN, issues 18 and 24: unkeyed siblings after an `each`,
    /// a control node added beside them).
    rows: Option<Vec<u64>>,
    kids: Vec<M>,
}

impl M {
    fn leaf(n: u32, key: Option<u64>, text: bool) -> Self {
        Self {
            n,
            key,
            text,
            spans: Vec::new(),
            hidden: false,
            layer: false,
            docked: false,
            bound_dock: None,
            reference: None,
            over: None,
            inst: None,
            exit: false,
            rows: None,
            kids: Vec::new(),
        }
    }

    /// Every node's place, root first: the indices down to it.
    fn places(&self, at: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        out.push(at.clone());
        for (i, k) in self.kids.iter().enumerate() {
            at.push(i);
            k.places(at, out);
            at.pop();
        }
    }

    fn at(&mut self, place: &[usize]) -> Option<&mut Self> {
        match place.split_first() {
            None => Some(self),
            Some((i, rest)) => self.kids.get_mut(*i)?.at(rest),
        }
    }

    /// The node numbered `n`, if it is declared.
    fn numbered(&mut self, n: u32) -> Option<&mut Self> {
        if self.n == n {
            return Some(self);
        }
        self.kids.iter_mut().find_map(|k| k.numbered(n))
    }
}

/// What the generator carries between steps.
#[derive(Default)]
struct Pool {
    /// Nodes removed, each with the number of the parent it was removed
    /// from: declared again with their own keys and numbers (D046 §2), so
    /// the referee's C (removed is new) is exercised.
    removed: Vec<(u32, M)>,
    /// The rest of a composite edit, a step each, in order (D046 §2).
    script: std::collections::VecDeque<Scripted>,
}

/// One step of a composite edit, its nodes named by number (one another
/// edit removed is skipped).
#[derive(Debug)]
enum Scripted {
    Hide(u32),
    Show(u32),
    /// Remove child `1` of node `0`, kept to be declared again.
    Remove(u32, u32),
    /// Declare again, under node `0`, the node numbered `1` removed.
    Redeclare(u32, u32),
}

impl Pool {
    fn new() -> Self {
        Self::default()
    }

    /// Run the script's next step on `root`: what it did.
    fn step(&mut self, root: &mut M) -> Option<String> {
        let s = self.script.pop_front()?;
        let said = format!("script {s:?}");
        match s {
            Scripted::Hide(n) | Scripted::Show(n) => {
                if let Some(m) = root.numbered(n) {
                    m.hidden = matches!(s, Scripted::Hide(_));
                }
            }
            Scripted::Remove(p, k) => {
                if let Some(m) = root.numbered(p)
                    && let Some(at) = m.kids.iter().position(|c| c.n == k)
                {
                    let gone = m.kids.remove(at);
                    self.removed.push((p, gone));
                }
            }
            Scripted::Redeclare(p, k) => {
                if let Some(at) = self.removed.iter().position(|(_, m)| m.n == k)
                    && let Some(parent) = root.numbered(p)
                {
                    let (_, mut m) = self.removed.remove(at);
                    // Exercise both attachment policies. An owner can keep
                    // its name across remounts or mint a name for each mount.
                    if m.reference.is_some() && k.is_multiple_of(2) {
                        m.reference = Some(crate::NodeRef::new());
                    }
                    parent.kids.push(m);
                }
            }
        }
        Some(said)
    }
}

fn shown(hidden: bool) -> Display {
    if hidden { Display::None } else { Display::Block }
}

/// A mounted component range for a generated node. Layout receives successive
/// declarations directly, including changes to the window root's key.
struct ModelRange {
    root: crate::component::Root,
    keys: Signal<Vec<u64>>,
    seen: bool,
}

impl ModelRange {
    fn new() -> Self {
        let keys = Signal::new(Vec::<u64>::new());
        let root = crate::component::Root::of_pipeline(move || {
            div().child(crate::component(move || {
                each(move || keys.get(), |key| *key, |row| text(row.key().to_string()))
                    .into_element()
                    .restyle(|s| s.height(12.0))
            }))
        });
        Self { root, keys, seen: true }
    }

    fn children(&mut self, keys: &[u64]) -> Vec<Element> {
        self.seen = true;
        if !self.keys.with_untracked(|old| old == keys) {
            self.keys.set(keys.to_vec());
        }
        self.root.resolve().kids().unwrap_or_default().to_vec()
    }
}

impl Drop for ModelRange {
    fn drop(&mut self) {
        self.root.close();
        self.keys.dispose();
    }
}

/// The element `m` declares. `boom`: the number of a node whose width
/// binding panics.
fn build(
    m: &M,
    scopes: &[Scope],
    boom: Signal<u32>,
    modes: &[(Signal<bool>, bool)],
    ranges: &mut Map<u32, ModelRange>,
) -> Element {
    let mut el = if m.text {
        let mut t = text("t").display(shown(m.hidden));
        if !m.spans.is_empty() {
            t = t.width(85.);
            for &key in &m.spans {
                let words = format!(" {key} wraps onto a line");
                t = match key % 3 {
                    0 => t.span(crate::span(words).key(key).on_click(|_| {})),
                    1 => t.span(crate::span(words).key(key).acts(|a| a.on_hover(|_| {}))),
                    _ => t.child(div().key(key).child(text(words))),
                };
            }
        }
        if let Some(r) = m.reference {
            t = t.node_ref(r);
        }
        if let Some(k) = m.key {
            t = t.key(k);
        }
        t.into_element()
    } else {
        let n = m.n;
        let mut d = div().height(6.0).display(shown(m.hidden)).width(move || {
            if boom.get() == n {
                std::panic::panic_any("boom");
            }
            30.0
        });
        if let Some(keys) = &m.rows {
            d = d.children(ranges.entry(n).or_insert_with(ModelRange::new).children(keys));
        }
        for (index, kid) in m.kids.iter().enumerate() {
            let mut child = build(kid, scopes, boom, modes, ranges);
            if m.rows.is_some() {
                let mut content = &mut child;
                while let Element::Deferred(layer) = content {
                    content = &mut std::rc::Rc::make_mut(layer).child;
                }
                if let Some(common) = content.common_mut()
                    && common.key.is_none()
                    && common.component_key.is_none()
                {
                    common.place = u32::try_from(index.saturating_add(1)).ok();
                }
            }
            d = d.child(child);
        }
        if let Some(r) = m.reference {
            d = d.node_ref(r);
        }
        if m.exit {
            d = d.duration_ms(200.0).exit_animation(Animation::exit().fade(0.0));
        }
        if let Some(k) = m.key {
            d = d.key(k);
        }
        d.into_element()
    };
    if let Some(s) = m.inst.and_then(|i| scopes.get(i))
        && let Some(c) = el.common_mut()
    {
        c.handlers.instance = Some(s.id().owner_id());
    }
    if m.layer {
        let positioning = match (m.reference, m.over) {
            (Some(part), Some(anchor_part)) => Positioning::Over {
                part,
                anchor_part,
                direction: crate::Direction::Ltr,
                min_height: 0.0,
            },
            _ => Positioning::At { x: 4.0, y: 4.0 },
        };
        el = match m.bound_dock.and_then(|i| modes.get(i)).copied() {
            Some((docked, broken)) => crate::deferred_at(
                move || {
                    let inline = if broken { docked.get_untracked() } else { docked.get() };
                    if inline { Positioning::InFlow } else { positioning }
                },
                el,
            )
            .into_element(),
            None => deferred(if m.docked { Positioning::InFlow } else { positioning }, el).into_element(),
        };
    }
    el
}

/// What one step of the generator does to the declared tree, said; and
/// the node whose binding panics in it (0: none).
fn edit(root: &mut M, rng: &mut Rng, next: &mut u32, scopes: usize, pool: &mut Pool) -> (String, u32) {
    edit_some(root, rng, next, scopes, pool).unwrap_or_else(|| ("none".into(), 0))
}

/// [`edit`]; `None` when the tree has no node the edit picks.
fn edit_some(root: &mut M, rng: &mut Rng, next: &mut u32, scopes: usize, pool: &mut Pool) -> Option<(String, u32)> {
    let mut places = Vec::new();
    root.places(&mut Vec::new(), &mut places);
    let below: Vec<Vec<usize>> = places.iter().filter(|p| !p.is_empty()).cloned().collect();
    let pick = |rng: &mut Rng, from: &[Vec<usize>]| from.get(rng.index(from.len())).cloned();
    let divs: Vec<Vec<usize>> = places
        .iter()
        .filter(|p| root.clone().at(p).is_some_and(|m| !m.text))
        .cloned()
        .collect();
    // A composite edit under way takes most steps, other edits between.
    if !pool.script.is_empty() && rng.chance(0.7) {
        return pool.step(root).map(|s| (s, 0));
    }
    let kind = rng.below(15);
    let mut fresh = || {
        *next += 1;
        *next
    };
    Some(match kind {
        14 => {
            let p = pick(rng, &below)?;
            let m = root.at(&p)?;
            m.layer = true;
            m.docked = !m.docked;
            (format!("toggle docking {p:?}"), 0)
        }
        0 | 1 => {
            let p = pick(rng, &divs)?;
            let n = fresh();
            let key = rng.chance(0.6).then_some(u64::from(n));
            let text = rng.chance(0.3);
            let mut m = M::leaf(n, key, text);
            m.exit = !text && rng.chance(0.3);
            m.layer = rng.chance(0.15);
            let parent = root.at(&p)?;
            let at = rng.index(parent.kids.len() + 1);
            parent.kids.insert(at, m);
            (format!("insert {n} key {key:?} text {text} at {p:?}/{at}"), 0)
        }
        2 => {
            let p = pick(rng, &below)?;
            let (last, up) = p.split_last().map(|(l, u)| (*l, u.to_vec())).unwrap_or_default();
            if let Some(parent) = root.at(&up)
                && last < parent.kids.len()
            {
                let from = parent.n;
                pool.removed.push((from, parent.kids.remove(last)));
            }
            (format!("remove {p:?}"), 0)
        }
        3 => {
            let p = pick(rng, &divs)?;
            if let Some(m) = root.at(&p) {
                m.kids.reverse();
            }
            (format!("reverse {p:?}"), 0)
        }
        4 | 5 => {
            let p = pick(rng, &below)?;
            if let Some(m) = root.at(&p) {
                m.hidden = !m.hidden;
            }
            (format!("toggle hidden {p:?}"), 0)
        }
        6 => {
            let p = pick(rng, &places)?;
            let i = rng.index(scopes);
            if let Some(m) = root.at(&p) {
                m.inst = Some(i);
            }
            (format!("instance {i} at {p:?}"), 0)
        }
        7 => {
            let p = pick(rng, &below)?;
            if let Some(m) = root.at(&p) {
                m.layer = !m.layer;
            }
            (format!("toggle layer {p:?}"), 0)
        }
        8 => {
            // A binding that panics for one pass, with a node shown or
            // hidden in the same pass (H1).
            let p = pick(rng, &divs)?;
            let n = root.clone().at(&p).map_or(0, |m| m.n);
            if let Some(q) = pick(rng, &below)
                && let Some(m) = root.at(&q)
            {
                m.hidden = !m.hidden;
            }
            (format!("panic at {p:?}"), n)
        }
        9 => {
            let p = pick(rng, &below)?;
            if let Some(m) = root.at(&p) {
                m.exit = !m.text && !m.exit;
            }
            (format!("toggle exit {p:?}"), 0)
        }
        10 => {
            // The window root's key: a new one, or one it had (D046 §2).
            let key = match rng.below(3) {
                0 => None,
                1 => Some(900_001),
                _ => Some(900_002),
            };
            root.key = key;
            (format!("root key {key:?}"), 0)
        }
        11 => {
            root.hidden = !root.hidden;
            (format!("root hidden {}", root.hidden), 0)
        }
        12 => {
            // A removed node declared again with its own keys and numbers:
            // under the parent it left when that is still declared, else
            // anywhere.
            if pool.removed.is_empty() {
                return None;
            }
            let (from, m) = pool.removed.remove(rng.index(pool.removed.len()));
            let n = m.n;
            let home = root.clone().numbered(from).is_some_and(|p| !p.text);
            let parent = if home {
                root.numbered(from)?
            } else {
                let p = pick(rng, &divs)?;
                root.at(&p)?
            };
            let under = parent.n;
            let at = rng.index(parent.kids.len() + 1);
            parent.kids.insert(at, m);
            (format!("redeclare {n} under {under}"), 0)
        }
        _ => {
            // Layer content edited under a declarer that is not placed
            // (D046 §2), over the next few steps: a node declared in a
            // layer, given a keyed child now; then its declarer hidden, the
            // child removed and declared again with its own key while the
            // declarer is hidden, and the declarer shown.
            let layered: Vec<Vec<usize>> = divs.iter().filter(|p| !p.is_empty()).cloned().collect();
            let p = pick(rng, &layered)?;
            let (_, up) = p.split_last().map(|(l, u)| (*l, u.to_vec())).unwrap_or_default();
            let declarer = root.clone().at(&up)?.n;
            let n = fresh();
            let mut kid = M::leaf(n, Some(u64::from(n)), false);
            let anchor = crate::NodeRef::new();
            kid.reference = Some(anchor);
            let sibling = fresh();
            let mut popup = M::leaf(sibling, Some(u64::from(sibling)), false);
            popup.layer = true;
            popup.reference = Some(crate::NodeRef::new());
            popup.over = Some(anchor);
            kid.kids.push(M::leaf(fresh(), Some(u64::from(n) + 1_000_000), true));
            let l = root.at(&p)?;
            l.layer = true;
            l.kids.push(kid);
            l.kids.push(popup);
            let at = l.n;
            pool.script.extend([
                Scripted::Hide(declarer),
                Scripted::Remove(at, n),
                Scripted::Redeclare(at, n),
                Scripted::Show(declarer),
            ]);
            (
                format!("layer {at} declared by {declarer} takes keyed {n}, scripted"),
                0,
            )
        }
    })
}

/// A control node's edit (K4GREEN, issues 18 and 24), drawn from its own
/// generator so the seeds' other edits stay as they were: an `each` added
/// before a div's children, a row inserted at a random place (before the
/// rows too), one removed, the rows reversed, the `each` removed.
fn edit_rows(root: &mut M, rng: &mut Rng) -> Option<String> {
    let mut places = Vec::new();
    root.places(&mut Vec::new(), &mut places);
    let divs: Vec<Vec<usize>> = places
        .iter()
        .filter(|p| root.clone().at(p).is_some_and(|m| !m.text))
        .cloned()
        .collect();
    let p = divs.get(rng.index(divs.len()))?.clone();
    let m = root.at(&p)?;
    let Some(rows) = m.rows.as_mut() else {
        m.rows = Some((0..rng.below(3)).collect());
        return Some(format!("each added at {p:?}"));
    };
    Some(match rng.below(5) {
        0 | 1 => {
            let key = (0..).map(|_| rng.below(1_000)).find(|k| !rows.contains(k))?;
            let at = rng.index(rows.len() + 1);
            rows.insert(at, key);
            format!("row {key} at {p:?}/{at}")
        }
        2 => {
            if !rows.is_empty() {
                rows.remove(rng.index(rows.len()));
            }
            format!("row removed at {p:?}")
        }
        3 => {
            rows.reverse();
            format!("rows reversed at {p:?}")
        }
        _ => {
            m.rows = None;
            format!("each removed at {p:?}")
        }
    })
}

/// The declared tree, short: `n` key, flags (h hidden, l layer, x exit,
/// t text, iN instance), children in brackets.
fn shape(m: &M) -> String {
    let flags: String = [(m.hidden, "h"), (m.layer, "l"), (m.exit, "x"), (m.text, "t")]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, f)| *f)
        .collect();
    let key = m.key.map_or(String::new(), |k| format!("#{k}"));
    let inst = m.inst.map_or(String::new(), |i| format!("i{i}"));
    let rows = m.rows.as_ref().map_or(String::new(), |r| format!("each{r:?}"));
    let kids: Vec<String> = m.kids.iter().map(shape).collect();
    format!("{}{key}{flags}{inst}[{rows}{}]", m.n, kids.join(" "))
}

fn said(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_default()
}

/// Run `steps` seeded edits of a window's declared tree, the referee
/// judging every layout; a refuted identity fails with the seed and the
/// edits that led to it.
fn generate(seed: u64, steps: usize) {
    repair_reuses_lost_slots_in_reverse_id_order(seed);
    deferred_root_edits(seed, steps);
    generate_with(seed, steps, crate::layout::Faults::default());
    frame_slot::slot_edits(seed, steps);
    tracked_edits(seed, steps, false);
    policy_edits(seed, steps, false);
    crate::value::rebind_panic_tests::rebind_edits(seed, steps);
}

fn repair_reuses_lost_slots_in_reverse_id_order(seed: u64) {
    use crate::geometry::{NodePath, PathSeg};
    use crate::layout::identity::{Evidence, Ident};
    use crate::layout::{Extra, Inherit, NO_SLOT};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct DropProbe(NodeId, Rc<RefCell<Vec<NodeId>>>);

    impl Drop for DropProbe {
        fn drop(&mut self) {
            self.1.borrow_mut().push(self.0);
        }
    }

    crate::testing::with_hash_seed(seed, || {
        let mut rng = Rng::new(seed);
        let mut tree = LayoutTree::new();
        let el = div().into_element();
        let dropped = Rc::new(RefCell::new(Vec::new()));
        // A failed pass left extras and identity records for unreachable nodes.
        let mut pending = Vec::new();
        let mut issued = Vec::new();
        for index in 0..(8 + rng.index(24)) {
            let id = tree.ids.mint();
            let path = NodePath::new([PathSeg::Index(index)].into());
            let ev = Evidence::of(&el);
            let mut extra = Box::new(Extra::new(id, path.clone(), ev, Inherit::root(), 0, NO_SLOT));
            let probe = DropProbe(id, Rc::clone(&dropped));
            extra.element = div()
                .on_click(move |_| {
                    std::hint::black_box(&probe);
                })
                .into_element();
            let slot = tree.alloc(extra);
            pending.push((id, slot, Ident { path, ev }));
            issued.push((id, slot));
        }
        while !pending.is_empty() {
            let (id, slot, ident) = pending.swap_remove(rng.index(pending.len()));
            tree.by_id.insert(id, (slot, ident));
        }
        tree.repair();
        assert!(tree.by_id.is_empty());
        assert!(tree.extras.iter().all(Option::is_none));
        assert!(dropped.borrow().iter().copied().eq(issued.iter().map(|&(id, _)| id)));
        for (id, slot) in issued.into_iter().rev() {
            let reused = tree.ids.mint();
            assert_eq!(reused.slot(), id.slot(), "repair ID reuse order, seed {seed}");
            let extra = Box::new(Extra::new(
                reused,
                NodePath::new([PathSeg::Index(0)].into()),
                Evidence::of(&el),
                Inherit::root(),
                0,
                NO_SLOT,
            ));
            assert_eq!(tree.alloc(extra), slot, "repair extra reuse order, seed {seed}");
        }
    });
}

fn deferred_mount_scenario(open: Signal<bool>, implicit_anchor: bool) -> crate::Scenario {
    let mut scenario = crate::Scenario::measuring(
        move || {
            let layer = deferred(
                Positioning::Fill,
                div().child(div().size(80.0).child(crate::component::show(
                    move || open.get(),
                    || {
                        div()
                            .size(40.0)
                            .animation(Animation::enter().zoom(0.5).after_mount(true))
                    },
                ))),
            );
            if implicit_anchor {
                layer.into_element()
            } else {
                div().child(layer).into_element()
            }
        },
        300,
        200,
        1.0,
    )
    .expect("scenario");
    scenario.play_motion();
    scenario.frame("mount the layer").expect("frame");
    scenario
}

fn root_content(nested: bool) -> crate::Div {
    let content = div().named("root content").size(30.0);
    if nested {
        content.child(deferred(
            Positioning::At { x: 60.0, y: 45.0 },
            div().named("nested root content").size(12.0),
        ))
    } else {
        content
    }
}

#[test]
fn deferred_root_plays_after_mount_animation_under_an_existing_parent() {
    for implicit_anchor in [false, true] {
        let open = Signal::new(false);
        let mut scenario = deferred_mount_scenario(open, implicit_anchor);
        scenario.act("insert animated child", || open.set(true));
        scenario.frame("enter").expect("frame");
        assert!(
            scenario.motion_deadline().is_some(),
            "after_mount deadline, implicit anchor {implicit_anchor}"
        );
    }
}

fn deferred_root_edits(seed: u64, steps: usize) {
    let mut rng = Rng::new(seed);
    let fill = Some(Positioning::Fill);
    let placements = [
        None,
        fill,
        Some(Positioning::InFlow),
        Some(Positioning::At { x: 25.0, y: 40.0 }),
    ];
    let mode = Signal::new(Positioning::Fill);
    let interrupted = Signal::new(false);
    let declarations = [false, true].map(|nested| {
        crate::deferred_at(
            move || mode.get(),
            root_content(nested).width(move || {
                if interrupted.get() {
                    std::panic::panic_any("deferred root binding");
                }
                30.0
            }),
        )
        .into_element()
    });
    let (mut live, mut motion, mut text, mut referee) = tree3();
    let state = UiState::default();
    let mut previous_id = None;
    let mut was_present = false;
    let page = div().into_element();
    let edits = [
        (fill, false, false),
        (None, true, false),
        (fill, false, true),
        (fill, false, false),
        (None, false, false),
        (fill, false, false),
    ]
    .into_iter()
    .chain((0..steps).map(|_| {
        let placement = placements.get(rng.index(placements.len())).copied().flatten();
        (placement, placement.is_none() && rng.chance(0.5), rng.chance(0.5))
    }));
    for (step, (placement, page_present, nested)) in edits.enumerate() {
        let (declared, reference) = if let Some(positioning) = placement {
            mode.set(positioning);
            (
                if nested { &declarations[1] } else { &declarations[0] },
                div().child(deferred(positioning, root_content(nested))).into_element(),
            )
        } else if page_present {
            (&page, page.clone())
        } else {
            (&Element::Empty, Element::Empty)
        };
        referee.observe(&reference, placement.is_some());
        if step == 3 {
            interrupted.set(true);
            let failed = std::panic::catch_unwind(AssertUnwindSafe(|| {
                live.layout(declared, 300.0, 200.0, &state, &mut motion, &mut text);
            }))
            .expect_err("the deferred binding panicked");
            assert_eq!(said(&*failed), "deferred root binding");
            interrupted.set(false);
        }
        let actual = live.layout(declared, 300.0, 200.0, &state, &mut motion, &mut text);
        referee
            .check_layout(&reference, placement.is_some(), actual)
            .unwrap_or_else(|why| panic!("deferred root, seed {seed}, step {step}: {why}"));
        let mut fresh = LayoutTree::new();
        let cold = fresh.layout(&reference, 300.0, 200.0, &state, &mut Motion::default(), &mut text);
        let read = |frame: &Frame, name| {
            let node = frame.walk().find(|n| n.name == Some(name))?;
            let index = frame.index_of(node.id)?;
            Some((frame.layer_of(index), crate::testing::window_bounds(frame, node)))
        };
        for name in ["root content", "nested root content"] {
            assert_eq!(
                read(actual, name),
                read(cold, name),
                "{name} differs from an explicit viewport parent, seed {seed}, step {step}"
            );
        }
        let id = named(actual, "root content");
        assert_eq!(id.is_some(), placement.is_some(), "seed {seed}, step {step}");
        if let Some(id) = id {
            if was_present {
                assert_eq!(Some(id), previous_id, "placement edit remounted root content");
            } else {
                assert_ne!(Some(id), previous_id, "re-added root reused its retired id");
            }
            previous_id = Some(id);
        }
        was_present = id.is_some();
    }

    deferred_root_mount_edits(seed, &mut rng);
}

fn deferred_root_mount_edits(seed: u64, rng: &mut Rng) {
    let open = Signal::new(false);
    let mut scenario = deferred_mount_scenario(open, true);
    scenario.check_cold(true);
    for _ in 0..=rng.below(3) {
        scenario.act("add animated child", || open.set(true));
        scenario.frame("enter").expect("frame");
        assert!(
            scenario.motion_deadline().is_some(),
            "after_mount deadline, seed {seed}"
        );
        scenario.act("remove animated child", || open.set(false));
        scenario.frame("remove").expect("frame");
    }
}

fn policy_edits(seed: u64, steps: usize, broken: bool) {
    let mut rng = Rng::new(seed);
    let modes = std::array::from_fn::<_, 3, _>(|_| Signal::new(false));
    let mut s = crate::Scenario::measuring(
        move || {
            // A scroller below the generated modal floor exercises both
            // actual compositor tables in the cold scene comparison.
            let mut root = div().child(
                div()
                    .height(20.0)
                    .overflow_y(crate::Overflow::Scroll)
                    .child(div().height(200.0)),
            );
            for mode in modes {
                root = root.child(deferred(
                    Positioning::Fill,
                    div().role(crate::Role::Dialog).layer(move || {
                        crate::Layer::new().modal(if broken { mode.get_untracked() } else { mode.get() })
                    }),
                ));
            }
            root.into_element()
        },
        300,
        300,
        1.0,
    )
    .expect("scenario");
    s.check_cold(true);
    s.frame("open").expect("frame");
    for _ in 0..steps {
        let mode = modes[rng.index(modes.len())];
        s.act("toggle policy", || mode.update(|v| *v = !*v));
        s.frame("policy").expect("frame");
        let tree = crate::access::tree(s.last(), None, 1.0, "test", &mut crate::text::TextSystem::new());
        let actual = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == crate::Role::Dialog)
            .map(|(_, n)| n.is_modal())
            .collect::<Vec<_>>();
        assert_eq!(
            actual,
            s.read(|| modes.map(|m| m.get_untracked())),
            "bound layer policy, seed {seed}"
        );
    }
}

#[test]
fn generator_rejects_an_untracked_policy_read() {
    let failure = std::panic::catch_unwind(|| policy_edits(18, 2, true)).expect_err("broken tracker passed");
    let why = said(&*failure);
    assert!(why.contains("layer policy differs"), "{why}");
}

/// Keep the description fixed for this edit stream. The cold renderer
/// reads the current signals, while the live tree must receive each mark.
fn tracked_edits(seed: u64, steps: usize, broken: bool) {
    let mut rng = Rng::new(seed);
    let mut model = M::leaf(1, None, false);
    let mut modes = Vec::new();
    for n in 2..=5 {
        let mode = Signal::new(true);
        let mut child = M::leaf(n, Some(u64::from(n)), false);
        child.layer = true;
        child.bound_dock = Some(modes.len());
        model.kids.push(child);
        modes.push((mode, broken));
    }
    let boom = Signal::new(0);
    let reads = modes.clone();
    let mut s = crate::Scenario::measuring(
        move || build(&model, &[], boom, &reads, &mut Map::default()),
        300,
        300,
        1.0,
    )
    .expect("scenario");
    s.check_cold(true);
    s.frame("inline").expect("frame");
    for _ in 0..steps {
        let (mode, _) = modes[rng.index(modes.len())];
        s.act("flip one bound layer", || mode.update(|v| *v = !*v));
        s.frame("placement edit").expect("frame");
        let expected = s.read(|| modes.iter().filter(|(v, _)| !v.get_untracked()).count());
        assert_eq!(s.last().layers.len(), expected, "bound layer membership, seed {seed}");
    }
}

#[test]
fn generator_rejects_an_untracked_mode_read() {
    let failure = std::panic::catch_unwind(|| tracked_edits(18, 2, true)).expect_err("broken tracker passed");
    let why = said(&*failure);
    assert!(
        why.contains("differs from a cold one") || why.contains("bound layer membership"),
        "{why}"
    );
}

/// [`generate`] with `faults` on in every tree the window makes.
fn generate_with(seed: u64, steps: usize, faults: crate::layout::Faults) {
    let run = std::thread::spawn(move || {
        crate::layout::FAULTS.with(|f| f.set(faults));
        super::force(true);
        let mut rng = Rng::new(seed);
        let mut controls = Rng::new(seed ^ 0x4b34_6752_4545_4e00);
        let mut spans = Rng::new(seed ^ 0x5350_414e);
        let scopes: Vec<Scope> = (0..4).map(|_| Scope::new()).collect();
        let mut root = M::leaf(1, None, false);
        let mut next = 1_u32;
        let mut pool = Pool::new();
        let mut log = Vec::new();
        for _ in 0..6 {
            log.push(edit(&mut root, &mut rng, &mut next, scopes.len(), &mut pool).0);
        }
        let mut layout = GeneratedLayout::new();
        let boom = Signal::new(0);
        layout.frame(&root, &scopes, boom, seed, &log, false);
        for _ in 0..steps {
            let (mut what, n) = edit(&mut root, &mut rng, &mut next, scopes.len(), &mut pool);
            if controls.chance(0.4)
                && let Some(more) = edit_rows(&mut root, &mut controls)
            {
                what = format!("{what}; {more}");
            }
            if let Some(more) = edit_spans(&mut root, &mut spans) {
                what = format!("{what}; {more}");
            }
            log.push(format!("{what} => {}", shape(&root)));
            boom.set(n);
            layout.frame(&root, &scopes, boom, seed, &log, n != 0);
            if n != 0 {
                boom.set(0);
                layout.frame(&root, &scopes, boom, seed, &log, false);
            }
            crate::clock::advance_to(crate::clock::current_time() + Duration::from_millis(rng.below(150)));
            layout.frame(&root, &scopes, boom, seed, &log, false);
        }
    });
    if let Err(p) = run.join() {
        std::panic::resume_unwind(p);
    }
}

fn edit_spans(root: &mut M, rng: &mut Rng) -> Option<String> {
    let mut places = Vec::new();
    root.places(&mut Vec::new(), &mut places);
    let len = u64::try_from(places.len()).ok()?;
    let paragraph = root.at(places.get(usize::try_from(rng.below(len)).ok()?)?)?;
    if !paragraph.text {
        return None;
    }
    let spans = &mut paragraph.spans;
    let len = u64::try_from(spans.len()).ok()?;
    let mut new_key = rng.below(10_000);
    while spans.contains(&new_key) {
        new_key = new_key.saturating_add(1);
    }
    let at = usize::try_from(rng.below(len.saturating_add(1))).ok()?;
    match rng.below(4) {
        0 if at < spans.len() => {
            spans.remove(at);
        }
        1 if at < spans.len() => spans.rotate_left(at),
        2 if let Some(key) = spans.get_mut(at) => *key = new_key,
        _ => spans.insert(at, new_key),
    }
    Some(format!("paragraph {} spans {spans:?}", paragraph.n))
}

struct GeneratedLayout {
    tree: LayoutTree,
    motion: Motion,
    text: TextSystem,
    referee: Referee,
    ranges: Map<u32, ModelRange>,
}

impl GeneratedLayout {
    fn new() -> Self {
        let (tree, motion, text, referee) = tree3();
        Self {
            tree,
            motion,
            text,
            referee,
            ranges: Map::default(),
        }
    }

    fn frame(&mut self, model: &M, scopes: &[Scope], boom: Signal<u32>, seed: u64, log: &[String], may_panic: bool) {
        let el = build(model, scopes, boom, &[], &mut self.ranges);
        self.ranges.retain(|_, range| std::mem::take(&mut range.seen));
        self.referee.observe(&el, false);
        let laid = std::panic::catch_unwind(AssertUnwindSafe(|| {
            judge(&mut self.tree, &mut self.motion, &mut self.text, &mut self.referee, &el)
        }));
        match laid {
            Ok(Ok(())) => {}
            Ok(Err(why)) => panic!("seed {seed}: {why}\nafter {log:#?}"),
            Err(p) => {
                let why = said(&*p);
                assert!(may_panic && why == "boom", "seed {seed}: {why}\nafter {log:#?}");
            }
        }
    }
}

fn run_states(states: Vec<M>) {
    let run = std::thread::spawn(move || {
        let scopes: Vec<Scope> = (0..4).map(|_| Scope::new()).collect();
        let boom = Signal::new(0);
        let mut layout = GeneratedLayout::new();
        for (i, model) in states.iter().enumerate() {
            let log = [format!("state {i}: {}", shape(model))];
            layout.frame(model, &scopes, boom, 0, &log, false);
            crate::clock::advance_to(crate::clock::current_time() + Duration::from_millis(50));
            layout.frame(model, &scopes, boom, 0, &log, false);
        }
    });
    if let Err(p) = run.join() {
        std::panic::resume_unwind(p);
    }
}

/// K4GREEN r2, seed 41 of the generator at 200 seeds, minimised: an
/// unkeyed node beside a range (a static place), in a layer of its own,
/// with an exit and an `each` inside, moved one place on by a keyed node
/// inserted before it. The referee finds a frame node, the moved node's
/// row at the new place, that pairs with no declaration. Each of the four
/// is needed: no layer, no exit, or no range beside it, and it passes.
/// With the referee off, the frame after the insert shows the leaving node
/// (still at `Index(1)`) and its row under new ids (n6.1, n7.1 for n3.1,
/// n4.1), and the new node at `Index(2)` under n3.2: the leaving layer row
/// lost its identity.
/// Filed in K4GREEN (issue 86); green on the ENGINE-BUGS tree (2026-12-07),
/// as is the generator at seed 41, so it runs with the rest.
#[test]
fn an_each_in_a_layer_moved_on_by_an_insert_before_it_keeps_its_rows() {
    let mut two = M::leaf(2, None, false);
    (two.layer, two.exit, two.rows) = (true, true, Some(vec![0]));
    let mut root = M::leaf(1, Some(900_001), false);
    root.rows = Some(vec![0, 1]);
    root.kids = vec![two];
    let mut after = root.clone();
    after.kids.insert(0, M::leaf(4, Some(4), false));
    run_states(vec![root, after]);
}

/// A three-row range shifts the physical indexes of the two unkeyed declarations.
#[test]
fn deferred_siblings_after_each_keep_their_static_places() {
    let refs = [crate::NodeRef::new(), crate::NodeRef::new()];
    let mut root = M::leaf(1, Some(900_002), false);
    root.rows = Some(vec![0, 1, 2]);
    let mut docked = M::leaf(3, None, false);
    docked.reference = Some(refs[0]);
    docked.layer = true;
    docked.docked = true;
    let mut layer = M::leaf(5, None, false);
    layer.reference = Some(refs[1]);
    layer.layer = true;
    root.kids = vec![M::leaf(2, Some(2), false), docked, M::leaf(4, Some(4), false), layer];
    let mut after = root.clone();
    after.kids[1].docked = false;
    let (mut tree, mut motion, mut text, mut referee) = tree3();
    let mut ranges = Map::default();
    let boom = Signal::new(0);
    let mut before_ids = None;
    for model in [root, after] {
        let el = build(&model, &[], boom, &[], &mut ranges);
        referee.observe(&el, false);
        let frame = tree.layout(&el, 300.0, 200.0, &UiState::default(), &mut motion, &mut text);
        let ids = refs.map(|reference| {
            let index = frame.ref_index(reference).expect("declaring node is visible");
            let node = frame.node(index).expect("laid-out node");
            (node.seg, node.id)
        });
        assert_eq!(ids[0].0, crate::geometry::PathSeg::Index(2));
        assert_eq!(ids[1].0, crate::geometry::PathSeg::Index(4));
        assert_ne!(ids[0].1, ids[1].1);
        assert_eq!(*before_ids.get_or_insert(ids), ids);
        referee
            .check(&el, frame)
            .expect("identities retain their declared places");
    }
}

/// D039: structural edits (insert, remove, move, hide and show, a
/// component replaced, keyed layers, wrapped in a layer, a binding that
/// panics for a pass and the retry, exits) through a window, the referee
/// judging every layout.
#[test]
fn seeded_structural_edits_keep_every_declared_nodes_id() {
    crate::testing::run_seeded(24, &[], |seed| {
        generate(seed, 40);
        generate_span_layers(seed).expect("span layers settle");
    });
}

struct SpanLayerModel {
    spans: Vec<u64>,
    layers: Vec<(usize, u64)>,
    width: u16,
    clamp: u16,
    hidden: bool,
    part_x: Option<u16>,
}

impl SpanLayerModel {
    fn edit(&mut self, rng: &mut Rng) {
        let key = rng.below(8);
        let layer = usize::try_from(rng.below(3)).expect("layer index");
        match rng.below(9) {
            0 => self.spans.insert(0, key),
            1 => self.spans.retain(|&span| span != key),
            2 if !self.spans.is_empty() => self.spans.rotate_left(1),
            3 if let Some(span) = self.spans.first_mut() => *span = key,
            4 => {
                if let Some(at) = self.layers.iter().position(|&(id, _)| id == layer) {
                    self.layers.remove(at);
                } else {
                    self.layers.push((layer, key));
                }
            }
            5 if let Some((_, target)) = self.layers.iter_mut().find(|(id, _)| *id == layer) => *target = key,
            6 => self.clamp = if self.clamp == 1 { 30 } else { 1 },
            7 => self.part_x = self.part_x.is_none().then_some(200),
            8 if self.part_x.is_some() => {
                self.part_x = Some(190 + u16::try_from(rng.below(30)).expect("small offset"));
            }
            _ => self.width = if self.width == 115 { 175 } else { 115 },
        }
    }
}

fn citation(key: u64) -> String {
    format!("Citation {key}: several linked words")
}

fn generated_part_layers(
    x: Signal<Option<u16>>,
    owner: crate::NodeRef,
    placed: Signal<Option<crate::placement::Placement>>,
) -> impl IntoElement {
    crate::component::dynamic_view(
        move || x.get().is_some(),
        move |&present| {
            let mut declarer = div().size(16.0).node_ref(owner);
            if present {
                declarer = declarer.child(crate::deferred_at(
                    move || Positioning::At {
                        x: f32::from(x.get().unwrap_or(200)),
                        y: 12.0,
                    },
                    div().size(8.0).key(501),
                ));
            }
            declarer.child(
                deferred(
                    Positioning::Anchored {
                        side: crate::Side::Bottom,
                        align: crate::SideAlign::Start,
                        offset: 0.0,
                        match_width: false,
                        fit_height: false,
                    },
                    div().size(8.0),
                )
                .anchor_part(501)
                .placement(placed),
            )
        },
    )
}

/// Use AccessKit's character positions in the paragraph's text runs. The
/// model supplies the byte range and this reads no span node or placement.
fn run_union(runs: &[crate::text::TextRun], bytes: std::ops::Range<usize>) -> Option<crate::Bounds> {
    runs.iter()
        .filter(|run| !run.hidden && run.range.start < bytes.end && bytes.start < run.range.end)
        .flat_map(|run| {
            let start = run.character_at(bytes.start);
            let end = run.character_at(bytes.end.saturating_sub(1)).saturating_add(1);
            run.positions
                .iter()
                .zip(&run.widths)
                .take(end)
                .skip(start)
                .filter_map(move |(&x, &width)| {
                    let x = if run.rtl {
                        run.bounds.right() - x - width
                    } else {
                        run.bounds.x + x
                    };
                    (width > 0.0).then_some(crate::Bounds { x, width, ..run.bounds })
                })
        })
        .reduce(|a, b| a.union(&b))
}

fn generate_span_layers(seed: u64) -> Result<(), crate::ScenarioError> {
    use crate::layout::Content;
    use crate::{NodeRef, Role, Scenario, Side, SideAlign, component, span, text_spans};
    use std::cell::Cell;
    use std::rc::Rc;

    let mut rng = Rng::new(seed ^ 0x4c41_5945_5253);
    let mut model = SpanLayerModel {
        spans: vec![1, 2, 3],
        layers: vec![(0, 2)],
        width: 175,
        clamp: 30,
        hidden: false,
        part_x: Some(200),
    };
    let spans = Signal::new(model.spans.clone());
    let declarations = Signal::new(model.layers.clone());
    let width = Signal::new(model.width);
    let clamp = Signal::new(model.clamp);
    let hidden = Signal::new(model.hidden);
    let part_x = Signal::new(model.part_x);
    let part_owner = NodeRef::new();
    let part_report = Signal::new(None);
    let paragraph = NodeRef::new();
    let refs = [NodeRef::new(), NodeRef::new(), NodeRef::new()];
    let placements = std::array::from_fn::<_, 3, _>(|_| Signal::new(None));
    let setups = Rc::new(Cell::new([0_usize; 3]));
    let count = setups.clone();
    let panic_once = Rc::new(Cell::new(false));
    let armed = panic_once.clone();
    let mut sc = Scenario::measuring(
        move || {
            let count = count.clone();
            let armed = armed.clone();
            let span_owner = div()
                .display(move || shown(hidden.get()))
                .child(
                    text_spans(move || {
                        spans.with(|keys| {
                            keys.iter()
                                .flat_map(|&key| {
                                    [
                                        span(citation(key)).acts(|a| a.key(key).focusable().on_click(|_| {})),
                                        span(" "),
                                    ]
                                })
                                .collect()
                        })
                    })
                    .node_ref(paragraph)
                    .width(move || f32::from(width.get()))
                    .line_clamp(move || clamp.get()),
                )
                .child(each(
                    move || declarations.get(),
                    |row| *row,
                    move |row| {
                        let (layer, key) = row.key();
                        let count = count.clone();
                        let armed = armed.clone();
                        let target = refs[layer];
                        deferred(
                            Positioning::Anchored {
                                side: Side::Bottom,
                                align: SideAlign::Start,
                                offset: 0.0,
                                match_width: false,
                                fit_height: false,
                            },
                            component(move || {
                                assert!(layer != 1 || !armed.replace(false), "generated layer setup");
                                let mut counts = count.get();
                                counts[layer] += 1;
                                count.set(counts);
                                div()
                                    .node_ref(target)
                                    .size(12.0)
                                    .focusable()
                                    .role(Role::Button)
                                    .aria_label(format!("Evidence {layer}"))
                            }),
                        )
                        .anchor_span(paragraph, key)
                        .placement(placements[layer])
                    },
                ));
            div()
                .child(deferred(Positioning::At { x: 230.0, y: 6.0 }, div().size(8.0).key(501)))
                .child(span_owner)
                .child(generated_part_layers(part_x, part_owner, part_report))
        },
        250,
        360,
        1.0,
    )?;
    let mut text = TextSystem::new();
    let mut ids = Map::default();
    let mut previous_hit = [None; 3];
    let mut previous = Vec::new();
    let mut expected_setups = [0_usize; 3];
    for step in 0..27 {
        match step {
            0 => {}
            1 => model.spans.insert(0, 4),
            2 => model.width = 115,
            3 => model.spans.retain(|&key| key != 2),
            4 => model.spans.push(2),
            5 => model.clamp = 1,
            6 => model.clamp = 30,
            7 => {
                panic_once.set(true);
                sc.act("introduce a failing layer", || declarations.set(vec![(0, 2), (1, 2)]));
                let failed = std::panic::catch_unwind(AssertUnwindSafe(|| sc.frame("layer setup panics")));
                assert!(failed.is_err());
                assert!(!panic_once.get());
                assert_eq!(setups.get(), expected_setups);
                model.layers.push((1, 3));
            }
            8 => {
                model.hidden = true;
                model.layers.clear();
                model.part_x = None;
            }
            9 => {
                model.hidden = false;
                model.layers.push((0, 2));
                model.part_x = Some(205);
            }
            _ => model.edit(&mut rng),
        }
        for &(layer, _) in model.layers.iter().filter(|&row| !previous.contains(row)) {
            expected_setups[layer] += 1;
        }
        previous.clone_from(&model.layers);
        ids.retain(|row, _| model.layers.contains(row));
        sc.act("span and layer declarations", || {
            spans.set(model.spans.clone());
            declarations.set(model.layers.clone());
            width.set(model.width);
            clamp.set(model.clamp);
            hidden.set(model.hidden);
            part_x.set(model.part_x);
        });
        sc.settle()?;
        let idle = sc.frame("unchanged generated layers")?;
        assert_eq!(
            idle.visits.span_anchor_visits, 0,
            "seed {seed}, step {step}: steady anchor visits"
        );
        assert_eq!(setups.get(), expected_setups, "seed {seed}, step {step}: setups");
        let reported = sc.read(|| placements.map(|placement| placement.get()));
        let part_anchor = sc.read(|| part_report.get()).expect("generated part layer").anchor;
        let frame = sc.last();
        let owner = frame.ref_index(part_owner).expect("part declarer");
        let own_box = frame.window_rect(owner, frame.node(owner).expect("part owner node").bounds);
        let expected_part = model.part_x.map_or(own_box, |x| crate::Bounds {
            x: f32::from(x),
            y: 12.0,
            width: 8.0,
            height: 8.0,
        });
        assert_eq!(part_anchor, expected_part, "seed {seed}, step {step}: owned part");
        let tab = crate::focus::tab_order(frame, &crate::layer::Stack::of(frame));
        let presented = sc.presented();
        for (layer, previous) in previous_hit.iter_mut().enumerate() {
            if !model.layers.iter().any(|&(i, _)| i == layer) {
                assert!(
                    reported[layer].is_none(),
                    "seed {seed}, step {step}: stale report after close"
                );
            }
            if frame.ref_index(refs[layer]).is_none()
                && let Some((id, (x, y))) = previous.take()
            {
                assert_ne!(
                    crate::clip::hit_in(&presented, (x, y), |_| true).map(|hit| hit.key),
                    Some(id)
                );
            }
        }
        if model.hidden {
            assert!(frame.ref_index(paragraph).is_none() && tab.is_empty());
            assert!(reported.iter().all(Option::is_none));
            continue;
        }
        let at = frame.ref_index(paragraph).expect("laid out paragraph");
        let node = frame.node(at).expect("paragraph");
        let Content::Text {
            content,
            text: style,
            runs,
            boxes,
        } = &node.content
        else {
            panic!("expected paragraph content");
        };
        let area = frame.window_rect(at, node.content_box);
        let para = crate::text::Paragraph { content, runs, boxes };
        let runs = text.paragraph_runs(para, style, crate::layout::text_width(style, &node.content_box));
        let access = crate::access::tree(frame, None, 1.0, "generated layers", &mut text);
        for &(layer, key) in &model.layers {
            let label = format!("Evidence {layer}");
            let accessible = access.nodes.iter().any(|(_, n)| n.label() == Some(label.as_str()));
            let target = frame.ref_index(refs[layer]);
            let needle = citation(key);
            let expected = content
                .find(&needle)
                .and_then(|start| run_union(&runs, start..start + needle.len()))
                .map(|bounds| bounds.translated(area.x, area.y));
            match expected {
                Some(expected) => {
                    let target = target.unwrap_or_else(|| panic!("seed {seed}, step {step}: missing layer {layer}"));
                    let id = frame.node(target).expect("layer root").id;
                    assert_eq!(*ids.entry((layer, key)).or_insert(id), id);
                    assert!(accessible);
                    let published = frame.layers.iter().find(|l| l.root == target).expect("published layer");
                    let box_at = |at| frame.node(at).map(|n| frame.window_rect(at, n.bounds));
                    let area = box_at(target).expect("card box");
                    let point = (area.x + area.width / 2.0, area.y + area.height / 2.0);
                    let key_at = |at| frame.node(at).map(|n| crate::compositor::NodeKey::of(n.id));
                    let front = frame
                        .layers
                        .iter()
                        .rev()
                        .find(|l| box_at(l.root).is_some_and(|b| b.contains(point.0, point.1)))
                        .and_then(|l| key_at(l.root));
                    assert_eq!(
                        crate::clip::hit_in(&presented, point, |_| true).map(|hit| hit.key),
                        front
                    );
                    previous_hit[layer] = key_at(target).map(|id| (id, point));
                    let observed = [
                        published.anchor.expect("anchor"),
                        reported[layer].expect("placement").anchor,
                    ];
                    for actual in observed {
                        assert!(
                            (expected.x - actual.x).abs() <= 1.0
                                && (expected.right() - actual.right()).abs() <= 1.0
                                && (expected.y - actual.y).abs() <= 1.0
                                && (expected.bottom() - actual.bottom()).abs() <= 1.0,
                            "seed {seed}, step {step}, span {key}: expected {expected:?}, got {actual:?}",
                        );
                    }
                }
                None => {
                    assert!(
                        target.is_none() && !accessible && reported[layer].is_none(),
                        "seed {seed}, step {step}, span {key}: missing anchor still exposes a layer"
                    );
                }
            }
        }
        let mut expected_tab = Vec::new();
        let mut keys = Vec::new();
        for (at, span) in frame
            .children(at)
            .filter(|(at, n)| n.span.is_some() && frame.shown(*at))
        {
            expected_tab.push(at);
            let crate::geometry::PathSeg::SpanKey(key) = span.seg else {
                continue;
            };
            if keys.contains(&key) {
                continue;
            }
            keys.push(key);
            for layer in &frame.layers {
                if model
                    .layers
                    .iter()
                    .any(|&(i, target)| target == key && frame.ref_index(refs[i]) == Some(layer.root))
                {
                    expected_tab.push(layer.root);
                }
            }
        }
        assert_eq!(tab, expected_tab, "seed {seed}, step {step}: span Tab order");
    }
    Ok(())
}

/// The 24 seeds of [`seeded_structural_edits_keep_every_declared_nodes_id`]
/// run with `faults` on: those that fail, each with the first line of why.
fn failing_seeds(faults: crate::layout::Faults) -> Vec<(u64, String)> {
    let mut failed = Vec::new();
    for seed in 1..=24 {
        let r = std::panic::catch_unwind(AssertUnwindSafe(|| generate_with(seed, 40, faults)));
        if let Err(p) = r {
            failed.push((seed, said(&*p).lines().next().unwrap_or_default().to_owned()));
        }
    }
    for (seed, why) in &failed {
        eprintln!("failing seed {seed}: {why}");
    }
    failed
}

/// K4e r4 (D046 item 5): the generator's root key change and root hide
/// find broken variant (f), the window root matched with its segment
/// ignored, among the 24 seeds.
#[test]
fn seeded_edits_find_a_root_that_ignores_its_segment() {
    let failed = failing_seeds(crate::layout::Faults {
        root_ignores_segment: true,
        ..Default::default()
    });
    assert!(!failed.is_empty(), "no seed of 24 failed with fault (f) on");
}

/// K4e r4 (D046 item 5): the generator's layer content edited under a
/// hidden declarer, and a removed node declared again, find broken variant
/// (g), the layers of an unplaced declarer left waiting, among the 24.
#[test]
fn seeded_edits_find_unplaced_layers_that_wait() {
    let failed = failing_seeds(crate::layout::Faults {
        unplaced_layers_wait: true,
        ..Default::default()
    });
    assert!(!failed.is_empty(), "no seed of 24 failed with fault (g) on");
}

// ── The holes of the ruling, one by one ─────────────────────────────────

fn tree3() -> (LayoutTree, Motion, TextSystem, Referee) {
    (
        LayoutTree::new(),
        Motion::default(),
        TextSystem::new(),
        Referee::default(),
    )
}

fn judge(t: &mut LayoutTree, m: &mut Motion, ts: &mut TextSystem, r: &mut Referee, el: &Element) -> Result<(), String> {
    let f = t.layout(el, 300.0, 200.0, &UiState::default(), m, ts);
    r.check(el, f)
}

fn named(f: &Frame, name: &str) -> Option<NodeId> {
    f.walk().find(|n| n.name == Some(name)).map(|n| n.id)
}

/// H1: a node under a hidden ancestor whose binding panics as it is
/// shown again; the retry shows it with the id it had.
#[test]
fn h1_a_node_shown_again_in_a_pass_that_panics_keeps_its_id_on_the_retry() {
    let run = std::thread::spawn(|| {
        let (mut t, mut m, mut ts, mut r) = tree3();
        let el = |on: bool, boom: bool| {
            div()
                .child(
                    div().display(shown(!on)).child(
                        div()
                            .named("x")
                            .height(5.0)
                            .width(move || {
                                if boom {
                                    std::panic::panic_any("boom");
                                }
                                5.0
                            })
                            .child(text("y").named("y")),
                    ),
                )
                .into_element()
        };
        judge(&mut t, &mut m, &mut ts, &mut r, &el(true, false)).expect("shown");
        let first = named(t.frame(), "x");
        judge(&mut t, &mut m, &mut ts, &mut r, &el(false, false)).expect("hidden");
        let unwound = std::panic::catch_unwind(AssertUnwindSafe(|| {
            t.layout(&el(true, true), 300.0, 200.0, &UiState::default(), &mut m, &mut ts);
        }));
        assert!(unwound.is_err());
        let verdict = judge(&mut t, &mut m, &mut ts, &mut r, &el(true, false));
        (first, named(t.frame(), "x"), verdict)
    });
    let (first, after, verdict) = run.join().expect("joined");
    assert_eq!(after, first, "the retry keeps the id: {verdict:?}");
    verdict.expect("the referee agrees");
}

/// H2: a keyed layer whose content's key is an ordinary sibling's: two
/// nodes, two ids, kept through reorder and hide and show.
#[test]
fn h2_a_layer_keyed_as_its_sibling_keeps_its_own_id() {
    let (mut t, mut m, mut ts, mut r) = tree3();
    let at = Positioning::At { x: 0.0, y: 0.0 };
    let el = |flip: bool, hide: bool| {
        let s = div().key(5).named("s").size(4.0).display(shown(hide)).into_element();
        let l = deferred(at, div().key(5).named("l").size(4.0)).into_element();
        let kids = if flip { [l, s] } else { [s, l] };
        div().children(kids).into_element()
    };
    let mut seen = Vec::new();
    for (flip, hide) in [
        (false, false),
        (true, false),
        (true, true),
        (false, true),
        (false, false),
    ] {
        judge(&mut t, &mut m, &mut ts, &mut r, &el(flip, hide)).expect("judged");
        seen.push((named(t.frame(), "s"), named(t.frame(), "l")));
    }
    let (s0, l0) = seen.first().copied().expect("first");
    assert_ne!(s0, l0);
    for (s, l) in seen {
        assert!(s.is_none() || s == s0, "the sibling keeps its id");
        assert_eq!(l, l0, "the layer keeps its id");
    }
}

/// H3: a layer declared inside a layer whose root hides: shown again,
/// both keep their ids, in either order.
#[test]
fn h3_a_layer_inside_a_hidden_layer_root_keeps_its_id() {
    let at = Positioning::At { x: 0.0, y: 0.0 };
    let el = |outer: bool, inner: bool| {
        div()
            .child(deferred(
                at,
                div()
                    .named("outer")
                    .size(10.0)
                    .display(shown(!outer))
                    .child(deferred(at, div().named("inner").size(4.0).display(shown(!inner)))),
            ))
            .into_element()
    };
    for order in [[(false, true), (true, true)], [(true, false), (true, true)]] {
        let (mut t, mut m, mut ts, mut r) = tree3();
        judge(&mut t, &mut m, &mut ts, &mut r, &el(true, true)).expect("shown");
        let first = (named(t.frame(), "outer"), named(t.frame(), "inner"));
        judge(&mut t, &mut m, &mut ts, &mut r, &el(false, false)).expect("hidden");
        for (o, i) in order {
            judge(&mut t, &mut m, &mut ts, &mut r, &el(o, i)).expect("judged");
        }
        assert_eq!(
            (named(t.frame(), "outer"), named(t.frame(), "inner")),
            first,
            "{order:?}"
        );
    }
}

/// Keyed layers reordered, judged: each keeps its own id (a layer placed by
/// its position would swap them, B).
#[test]
fn the_referee_passes_keyed_layers_reordered() {
    let (mut t, mut m, mut ts, mut r) = tree3();
    let at = Positioning::At { x: 0.0, y: 0.0 };
    let el = |flip: bool| {
        let a = deferred(at, text("a").key(1)).into_element();
        let b = deferred(at, text("b").key(2)).into_element();
        div().children(if flip { [b, a] } else { [a, b] }).into_element()
    };
    for flip in [false, true, false] {
        judge(&mut t, &mut m, &mut ts, &mut r, &el(flip)).expect("judged");
    }
}

/// A node hidden and shown again, judged: it keeps its id (one freed while
/// hidden would come back new, A).
#[test]
fn the_referee_passes_a_node_hidden_and_shown() {
    let (mut t, mut m, mut ts, mut r) = tree3();
    let el = |hide: bool| {
        div()
            .child(div().key(1).size(4.0).display(shown(hide)).child(text("x")))
            .into_element()
    };
    for hide in [false, true, false] {
        judge(&mut t, &mut m, &mut ts, &mut r, &el(hide)).expect("judged");
    }
}

/// The hole the generator found (seed 2): a child hidden in flow, then
/// wrapped in a layer while hidden, then shown, takes the in-flow node's
/// id; the same wrap while shown gives a new one. Whether a node survives
/// a change of what it is depends on whether it was hidden: the waiting
/// record and the layer root share a path and a parent. D039's revisit
/// condition, met by K4e r3's peer shape (D043): the hidden in-flow node is
/// retained offstage and the layer root is held by its declarer, so the
/// two never meet.
#[test]
fn a_child_wrapped_in_a_layer_is_a_new_node_hidden_or_shown() {
    let at = Positioning::At { x: 0.0, y: 0.0 };
    let el = |layer: bool, hide: bool| {
        let x = text("x").named("x").display(shown(hide));
        let kid = if layer {
            deferred(at, x).into_element()
        } else {
            x.into_element()
        };
        div().child(div().child(kid)).into_element()
    };
    let mut ids = Vec::new();
    for hidden_between in [false, true] {
        let (mut t, mut m, mut ts, mut r) = tree3();
        judge(&mut t, &mut m, &mut ts, &mut r, &el(false, false)).expect("in flow");
        let first = named(t.frame(), "x");
        if hidden_between {
            judge(&mut t, &mut m, &mut ts, &mut r, &el(false, true)).expect("hidden");
            judge(&mut t, &mut m, &mut ts, &mut r, &el(true, true)).expect("wrapped hidden");
        }
        let verdict = judge(&mut t, &mut m, &mut ts, &mut r, &el(true, false));
        ids.push((hidden_between, named(t.frame(), "x") == first, verdict));
    }
    assert!(
        ids.iter().all(|(_, same, v)| !same && v.is_ok()),
        "(hidden between, kept the in-flow id, verdict): {ids:?}"
    );
}

/// H4: a node leaving with an exit whose parent then hides, and a node
/// that leaves while its parent is hidden; the referee judging each frame.
#[test]
fn h4_an_exit_meets_a_hidden_parent() {
    for reverse in [false, true] {
        let run = std::thread::spawn(move || {
            super::force(true);
            let on = Signal::new(true);
            let hide = Signal::new(false);
            let mut s = crate::Scenario::measuring(
                move || {
                    let leaving = div()
                        .key(3)
                        .height(20.0)
                        .duration_ms(200.0)
                        .exit_animation(Animation::exit().fade(0.0))
                        .child(text("bye"));
                    div()
                        .child(
                            div()
                                .key(2)
                                .display(move || shown(hide.get()))
                                .child(div().key(1).height(10.0))
                                .child(crate::component::show(move || on.get(), move || leaving.clone())),
                        )
                        .into_element()
                },
                300,
                300,
                1.0,
            )
            .expect("a scenario");
            s.check_cold(true);
            s.play_motion();
            s.settle().expect("settled");
            let steps: [(bool, bool); 3] = if reverse {
                [(true, true), (false, true), (false, false)]
            } else {
                [(false, false), (false, true), (false, false)]
            };
            for (o, h) in steps {
                on.set(o);
                hide.set(h);
                s.settle().expect("judged");
                s.wait(Duration::from_millis(50));
                s.settle().expect("judged");
            }
            s.rest(Duration::from_millis(400)).expect("at rest");
        });
        if let Err(p) = run.join() {
            panic!("reverse {reverse}: {}", said(&*p));
        }
    }
}

/// K4GREEN: the referee sees every pass's element tree inside the live
/// layout call, so a pass that declares what the last did allocates
/// nothing in it: under `GUI_COLD_CHECK=1` a layout's own zero-allocation
/// budget (`interaction`'s `runs_written_twice_before_each_paint_allocate_nothing`,
/// 1,200-odd bytes a frame before) stays the layout's.
#[test]
fn observing_the_same_declarations_again_allocates_nothing() {
    let el = div()
        .child(text("a"))
        .child(div().key(7).child(text("b")))
        .child(deferred(Positioning::At { x: 4.0, y: 4.0 }, div().child(text("c"))))
        .into_element();
    let mut r = Referee::default();
    r.observe(&el, false);
    let ((), n) = crate::heap::allocations(|| {
        for _ in 0..4 {
            r.observe(&el, false);
        }
    });
    assert_eq!(n, 0, "{n} allocations observing the same tree again");
}
