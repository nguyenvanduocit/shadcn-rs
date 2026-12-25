//! WINDOW-DRAG (D464, D465): what a primary press does to the window, by
//! the part of the frame shown under it ([`window_part_at`]).
//!
//! - The seeded generator builds trees of boxes with random `window_drag`
//!   marks, every kind of press handler (and disabled ones), hover-only
//!   boxes, and a layer anchored in the tree that turns modal or light
//!   dismissable, and flips them between frames (class 9). Its referee
//!   judges each point from the test's own description of the tree (its
//!   rectangles, its paint order, its marks), never from what the engine
//!   resolved, and must agree with `window_part_at` on the frame shown,
//!   plain and with `GUI_COLD_CHECK=1`. Each broken variant of the rule is
//!   shown to disagree with the referee on some generated point.
//! - Class 39: a press is judged in the frame it was stamped with, not in
//!   the latest.
//! - Class 37: a press the window server took leaves no press state; a
//!   release that comes without its press ends nothing.
//! - Class 1: no frame, a frame gone, a miss and full screen give `App`.

use std::cell::RefCell;
use std::rc::Rc;

use gui::app::Scenario;
use gui::compositor::{Shown, WindowPart, window_part_at};
use gui::prelude::*;
use gui::window::Input;
use gui::{DismissPolicy, Layer, Positioning, Signal, deferred, div};

const WIDTH: u16 = 400;
const HEIGHT: u16 = 300;

/// splitmix64: the test's own seeded source.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ z.wrapping_shr(30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ z.wrapping_shr(27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ z.wrapping_shr(31)
    }

    /// A number in `0..n` (0 when `n` is 0).
    fn below(&mut self, n: u16) -> u16 {
        let r = self.next().checked_rem(u64::from(n)).unwrap_or(0);
        u16::try_from(r).unwrap_or(0)
    }

    fn chance(&mut self, in_hundred: u16) -> bool {
        self.below(100) < in_hundred
    }
}

/// What a box does with a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    /// A hover handler only: presses are not its.
    Hover,
    Click,
    MouseDown,
    Focusable,
    /// A click handler on a disabled box: still the app's.
    Disabled,
}

const KINDS: [Kind; 6] = [
    Kind::Plain,
    Kind::Hover,
    Kind::Click,
    Kind::MouseDown,
    Kind::Focusable,
    Kind::Disabled,
];

/// The layer's switches.
#[derive(Clone, Copy)]
struct Lr {
    modal: Signal<bool>,
    /// A press outside dismisses it ([`DismissPolicy::DEFAULT`]).
    outside: Signal<bool>,
}

#[derive(Clone)]
struct Bx {
    parent: Option<usize>,
    /// `[x, y, width, height]` in window points.
    rect: [u16; 4],
    kind: Kind,
    drag: Signal<bool>,
    /// The root of the layer, deferred to its rectangle in the window.
    layer: Option<Lr>,
}

#[derive(Clone)]
struct Model {
    boxes: Vec<Bx>,
    /// Paint order, bottom first: the main tree in tree order, then the
    /// layer's subtree (deferred content paints above everything).
    order: Vec<usize>,
}

/// A rectangle inside `p` at least 4 points each way, if `p` has room.
fn inside(rng: &mut Rng, p: [u16; 4]) -> Option<[u16; 4]> {
    let [px, py, pw, ph] = p;
    if pw < 4 || ph < 4 {
        return None;
    }
    let w = 4_u16.saturating_add(rng.below(pw.saturating_sub(3)));
    let h = 4_u16.saturating_add(rng.below(ph.saturating_sub(3)));
    let x = px.saturating_add(rng.below(pw.saturating_sub(w).saturating_add(1)));
    let y = py.saturating_add(rng.below(ph.saturating_sub(h).saturating_add(1)));
    Some([x, y, w, h])
}

impl Model {
    fn generate(rng: &mut Rng) -> Self {
        let kind = |rng: &mut Rng| KINDS.get(usize::from(rng.below(6))).copied().unwrap_or(Kind::Plain);
        let mut boxes = vec![Bx {
            parent: None,
            rect: [0, 0, WIDTH, HEIGHT],
            kind: if rng.chance(50) { Kind::Plain } else { Kind::Hover },
            drag: Signal::new(rng.chance(30)),
            layer: None,
        }];
        let count = 6_u16.saturating_add(rng.below(10));
        let layer_at = rng.chance(70).then(|| 1_u16.saturating_add(rng.below(count)));
        for n in 1..=count {
            if Some(n) == layer_at {
                // Anchored in a box of the main tree, placed in the window.
                let anchor = usize::from(rng.below(u16::try_from(boxes.len()).unwrap_or(1)));
                let anchor = boxes
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| b.layer.is_none() && b.kind != Kind::Disabled)
                    .map(|(i, _)| i)
                    .find(|&i| i >= anchor)
                    .unwrap_or(0);
                let w = 40_u16.saturating_add(rng.below(120));
                let h = 40_u16.saturating_add(rng.below(120));
                let x = rng.below(WIDTH.saturating_sub(w));
                let y = rng.below(HEIGHT.saturating_sub(h));
                boxes.push(Bx {
                    parent: Some(anchor),
                    rect: [x, y, w, h],
                    kind: kind(rng),
                    drag: Signal::new(rng.chance(40)),
                    layer: Some(Lr {
                        modal: Signal::new(rng.chance(30)),
                        outside: Signal::new(rng.chance(30)),
                    }),
                });
                continue;
            }
            let parent = usize::from(rng.below(u16::try_from(boxes.len()).unwrap_or(1)));
            // A disabled box holds no children: what it disables under it
            // (a focusable child stops taking focus) is not this rule's.
            let Some(rect) = boxes
                .get(parent)
                .filter(|p| p.kind != Kind::Disabled)
                .and_then(|p| inside(rng, p.rect))
            else {
                continue;
            };
            boxes.push(Bx {
                parent: Some(parent),
                rect,
                kind: kind(rng),
                drag: Signal::new(rng.chance(35)),
                layer: None,
            });
        }
        let mut model = Self {
            boxes,
            order: Vec::new(),
        };
        model.order = model.paint_order();
        model
    }

    fn children(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        self.boxes
            .iter()
            .enumerate()
            .filter(move |(_, b)| b.parent == Some(i))
            .map(|(c, _)| c)
    }

    fn layer_root(&self) -> Option<(usize, Lr)> {
        self.boxes.iter().enumerate().find_map(|(i, b)| b.layer.map(|l| (i, l)))
    }

    fn in_layer(&self, mut i: usize) -> bool {
        loop {
            let Some(b) = self.boxes.get(i) else { return false };
            if b.layer.is_some() {
                return true;
            }
            match b.parent {
                Some(p) => i = p,
                None => return false,
            }
        }
    }

    fn paint_order(&self) -> Vec<usize> {
        fn walk(m: &Model, i: usize, out: &mut Vec<usize>) {
            out.push(i);
            for c in m.children(i) {
                if m.boxes.get(c).is_some_and(|b| b.layer.is_none()) {
                    walk(m, c, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(self, 0, &mut out);
        if let Some((root, _)) = self.layer_root() {
            walk(self, root, &mut out);
        }
        out
    }

    fn contains(&self, i: usize, (x, y): (f32, f32)) -> bool {
        self.boxes.get(i).is_some_and(|b| {
            let [bx, by, w, h] = b.rect.map(f32::from);
            x > bx && x < bx + w && y > by && y < by + h
        })
    }

    /// Build box `i` and what is under it.
    fn build(&self, i: usize, clicked: &Rc<RefCell<Vec<usize>>>) -> gui::Element {
        let Some(b) = self.boxes.get(i) else {
            return div().into_element();
        };
        let [x, y, w, h] = b.rect;
        let origin = b
            .parent
            .and_then(|p| self.boxes.get(p))
            .filter(|_| b.layer.is_none())
            .map_or([0, 0], |p| {
                let [px, py, ..] = p.rect;
                [px, py]
            });
        let mut n = div().width(f32::from(w)).height(f32::from(h));
        n = if b.parent.is_none() || b.layer.is_some() {
            n.position(Position::Relative)
        } else {
            n.position(Position::Absolute)
                .left(f32::from(x.saturating_sub(origin[0])))
                .top(f32::from(y.saturating_sub(origin[1])))
        };
        let drag = b.drag;
        n = n.window_drag(move || drag.get());
        let record = Rc::clone(clicked);
        n = match b.kind {
            Kind::Plain => n,
            Kind::Hover => n.on_hover(|_| {}),
            Kind::Click => n.on_click(move |_| record.borrow_mut().push(i)),
            Kind::MouseDown => n.on_mouse_down(|_| {}),
            Kind::Focusable => n.focusable(),
            Kind::Disabled => n.on_click(move |_| record.borrow_mut().push(i)).disabled(true),
        };
        if let Some(l) = b.layer {
            n = n.layer(move || {
                Layer::new().modal(l.modal.get()).dismiss(if l.outside.get() {
                    DismissPolicy::DEFAULT
                } else {
                    DismissPolicy::NONE
                })
            });
        }
        for c in self.children(i) {
            let Some(child) = self.boxes.get(c) else { continue };
            if child.layer.is_some() {
                let [cx, cy, ..] = child.rect;
                let at = Positioning::At {
                    x: f32::from(cx),
                    y: f32::from(cy),
                };
                n = n.child(deferred(at, self.build(c, clicked)));
            } else {
                n = n.child(self.build(c, clicked));
            }
        }
        n.into_element()
    }
}

/// A rule the engine could get wrong, each turned into a variant of the
/// referee that must disagree with it somewhere the generator reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Break {
    None,
    /// A layer inherits the mark of the node it is anchored in.
    InheritThroughLayerRoot,
    /// A press handler under a mark does not keep its press.
    DragHandlerNotInteractive,
    /// A disabled button lets the mark through.
    DisabledDoesNotCount,
    /// A hover handler keeps the press.
    HoverHandles,
    /// A box below a modal layer still moves the window.
    IgnoreModal,
    /// A press meant to close a light-dismiss layer moves the window.
    IgnoreLightDismiss,
}

const BREAKS: [Break; 6] = [
    Break::InheritThroughLayerRoot,
    Break::DragHandlerNotInteractive,
    Break::DisabledDoesNotCount,
    Break::HoverHandles,
    Break::IgnoreModal,
    Break::IgnoreLightDismiss,
];

/// The referee: the part at `p` from the model alone, and the box that
/// decided it (the topmost box under `p`'s nearest marked or press-handling
/// ancestor, up to its layer's root).
fn decide(m: &Model, p: (f32, f32), brk: Break) -> (WindowPart, Option<usize>) {
    let layer = m.layer_root();
    if brk != Break::IgnoreLightDismiss && layer.is_some_and(|(_, l)| l.outside.get_untracked()) {
        return (WindowPart::App, None);
    }
    let Some(top) = m.order.iter().rev().copied().find(|&i| m.contains(i, p)) else {
        return (WindowPart::App, None);
    };
    if brk != Break::IgnoreModal && layer.is_some_and(|(_, l)| l.modal.get_untracked()) && !m.in_layer(top) {
        return (WindowPart::App, None);
    }
    let mut at = Some(top);
    while let Some(i) = at {
        let Some(b) = m.boxes.get(i) else { break };
        let handles = match b.kind {
            Kind::Click | Kind::MouseDown | Kind::Focusable => true,
            Kind::Disabled => brk != Break::DisabledDoesNotCount,
            Kind::Hover => brk == Break::HoverHandles,
            Kind::Plain => false,
        };
        if handles && brk != Break::DragHandlerNotInteractive {
            return (WindowPart::App, Some(i));
        }
        if b.drag.get_untracked() {
            return (WindowPart::Drag, Some(i));
        }
        if b.layer.is_some() && brk != Break::InheritThroughLayerRoot {
            break;
        }
        at = b.parent;
    }
    (WindowPart::App, None)
}

/// Points inside the window at half points (never on a box's edge).
fn point(rng: &mut Rng) -> (f32, f32) {
    (f32::from(rng.below(WIDTH)) + 0.5, f32::from(rng.below(HEIGHT)) + 0.5)
}

/// A point inside each box, then random ones.
fn points(m: &Model, rng: &mut Rng) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = m
        .boxes
        .iter()
        .map(|b| {
            let [x, y, w, h] = b.rect;
            (
                f32::from(x) + 0.5 + f32::from(rng.below(w.saturating_sub(1))),
                f32::from(y) + 0.5 + f32::from(rng.below(h.saturating_sub(1))),
            )
        })
        .collect();
    out.extend((0..24).map(|_| point(rng)));
    out
}

/// Every step of every seed: `window_part_at` on the frame shown agrees
/// with the referee at every point, as marks, modality and light dismiss
/// change between frames (class 9, class 26). A click where the referee
/// gives the press to a click handler reaches that handler first.
#[test]
fn seeded_window_parts_agree_with_the_model_at_every_step() {
    let mut caught = [false; BREAKS.len()];
    for seed in 0..48_u64 {
        let mut rng = Rng(seed.wrapping_mul(7919).wrapping_add(17));
        let model = Model::generate(&mut rng);
        let clicked = Rc::new(RefCell::new(Vec::new()));
        let (m, c) = (model.clone(), Rc::clone(&clicked));
        let mut scene =
            Scenario::measuring(move || m.build(0, &c), u32::from(WIDTH), u32::from(HEIGHT), 1.0).expect("scenario");
        scene.settle().expect("first frame");
        for step in 0..5 {
            let shown = scene.shown();
            for p in points(&model, &mut rng) {
                let (want, by) = decide(&model, p, Break::None);
                assert_eq!(
                    window_part_at(&shown, p, false),
                    want,
                    "seed {seed} step {step} at {p:?} (decided by box {by:?})"
                );
                for (k, brk) in BREAKS.iter().enumerate() {
                    if decide(&model, p, *brk).0 != want
                        && let Some(c) = caught.get_mut(k)
                    {
                        *c = true;
                    }
                }
                let quiet = model
                    .layer_root()
                    .is_none_or(|(_, l)| !l.modal.get_untracked() && !l.outside.get_untracked());
                if want == WindowPart::App
                    && quiet
                    && let Some(i) = by
                    && model.boxes.get(i).is_some_and(|b| b.kind == Kind::Click)
                {
                    clicked.borrow_mut().clear();
                    scene.click(p.0, p.1);
                    assert_eq!(
                        clicked.borrow().first(),
                        Some(&i),
                        "seed {seed} step {step}: the press at {p:?} reaches box {i}"
                    );
                    scene.settle().expect("frame after a click");
                }
            }
            // A random edit: a mark, the layer's modality or its light dismiss.
            match rng.below(4) {
                0 | 1 => {
                    let n = u16::try_from(model.boxes.len()).unwrap_or(1);
                    if let Some(b) = model.boxes.get(usize::from(rng.below(n))) {
                        b.drag.set(!b.drag.get_untracked());
                    }
                }
                2 => {
                    if let Some((_, l)) = model.layer_root() {
                        l.modal.set(!l.modal.get_untracked());
                    }
                }
                _ => {
                    if let Some((_, l)) = model.layer_root() {
                        l.outside.set(!l.outside.get_untracked());
                    }
                }
            }
            scene.settle().expect("frame after an edit");
        }
    }
    for (brk, caught) in BREAKS.iter().zip(caught) {
        assert!(caught, "{brk:?}: no generated point tells it from the rule");
    }
}

/// One case per rule of the research note's 4.2.1, in one tree: a marked
/// bar holding a button, a hover-only label, a disabled button, a user
/// scrolled list, a marked box inside a clickable card, and a layer
/// anchored in the bar.
#[test]
fn each_resolution_rule_has_its_case() {
    let modal = Signal::new(false);
    let outside = Signal::new(false);
    let mut scene = Scenario::measuring(
        move || {
            let bar = div()
                .position(Position::Relative)
                .width(400.)
                .height(40.)
                .window_drag(true)
                .child(abs(0., 0., 40., 40.).on_click(|_| {}))
                .child(abs(50., 0., 40., 40.).on_hover(|_| {}))
                .child(abs(100., 0., 40., 40.).on_click(|_| {}).disabled(true))
                .child(
                    abs(150., 0., 40., 40.)
                        .overflow_y(Overflow::Scroll)
                        .child(div().width(40.).height(200.)),
                )
                .child(deferred(
                    Positioning::At { x: 300., y: 100. },
                    div().width(80.).height(80.).layer(move || {
                        Layer::new().modal(modal.get()).dismiss(if outside.get() {
                            DismissPolicy::DEFAULT
                        } else {
                            DismissPolicy::NONE
                        })
                    }),
                ));
            let card = abs(0., 200., 100., 80.)
                .on_click(|_| {})
                .child(abs(10., 10., 30., 30.).window_drag(true));
            div()
                .position(Position::Relative)
                .width(400.)
                .height(300.)
                .child(bar)
                .child(card)
                .into_element()
        },
        400,
        300,
        1.0,
    )
    .expect("scenario");
    scene.settle().expect("frame");
    let part = |scene: &Scenario, p: (f32, f32)| window_part_at(&scene.shown(), p, false);
    assert_eq!(part(&scene, (250., 20.)), WindowPart::Drag, "the bar itself");
    assert_eq!(
        part(&scene, (20., 20.)),
        WindowPart::App,
        "a button in the bar keeps its press"
    );
    assert_eq!(
        part(&scene, (70., 20.)),
        WindowPart::Drag,
        "hover is not a press handler"
    );
    assert_eq!(
        part(&scene, (120., 20.)),
        WindowPart::App,
        "a disabled button still counts"
    );
    assert_eq!(
        part(&scene, (170., 20.)),
        WindowPart::App,
        "a list the user scrolls keeps its press"
    );
    assert_eq!(
        part(&scene, (20., 220.)),
        WindowPart::Drag,
        "a mark inside a clickable card moves"
    );
    assert_eq!(
        part(&scene, (80., 260.)),
        WindowPart::App,
        "the card around it is clicked"
    );
    assert_eq!(
        part(&scene, (340., 140.)),
        WindowPart::App,
        "a layer does not inherit its anchor's mark"
    );
    assert_eq!(part(&scene, (250., 20.)), WindowPart::Drag);
    modal.set(true);
    scene.settle().expect("modal frame");
    assert_eq!(part(&scene, (250., 20.)), WindowPart::App, "below a modal layer");
    modal.set(false);
    outside.set(true);
    scene.settle().expect("light dismiss frame");
    assert_eq!(
        part(&scene, (250., 20.)),
        WindowPart::App,
        "the press closes the layer first"
    );
    outside.set(false);
    scene.settle().expect("closed frame");
    assert_eq!(
        part(&scene, (250., 20.)),
        WindowPart::Drag,
        "and moves again once it does not"
    );
    assert_eq!(
        window_part_at(&scene.shown(), (250., 20.), true),
        WindowPart::App,
        "nothing moves a window in full screen"
    );
}

fn abs(x: f32, y: f32, w: f32, h: f32) -> gui::Div {
    div().position(Position::Absolute).left(x).top(y).width(w).height(h)
}

/// Class 39: the frame a press was stamped with judges it. The bar moves
/// down in the next frame; the press stamped before still lands on it.
/// Class 9: a mark turned on after mount counts from the frame it shows in.
#[test]
fn a_press_is_judged_in_the_frame_it_was_stamped_with() {
    let top = Signal::new(0.0_f32);
    let marked = Signal::new(true);
    let mut scene = Scenario::measuring(
        move || {
            div()
                .position(Position::Relative)
                .width(400.)
                .height(300.)
                .child(
                    div()
                        .position(Position::Absolute)
                        .left(0.)
                        .top(move || top.get())
                        .width(400.)
                        .height(40.)
                        .window_drag(move || marked.get()),
                )
                .into_element()
        },
        400,
        300,
        1.0,
    )
    .expect("scenario");
    scene.settle().expect("frame 1");
    let stamped = scene.shown();
    top.set(100.);
    scene.settle().expect("frame 2");
    assert_eq!(
        window_part_at(&stamped, (20., 20.), false),
        WindowPart::Drag,
        "in frame 1"
    );
    assert_eq!(
        window_part_at(&scene.shown(), (20., 20.), false),
        WindowPart::App,
        "in frame 2"
    );
    assert_eq!(window_part_at(&scene.shown(), (20., 120.), false), WindowPart::Drag);
    marked.set(false);
    assert_eq!(
        window_part_at(&scene.shown(), (20., 120.), false),
        WindowPart::Drag,
        "a mark turned off counts from its frame, not before"
    );
    scene.settle().expect("frame 3");
    assert_eq!(window_part_at(&scene.shown(), (20., 120.), false), WindowPart::App);
    marked.set(true);
    scene.settle().expect("frame 4");
    assert_eq!(window_part_at(&scene.shown(), (20., 120.), false), WindowPart::Drag);
}

/// Class 1: no judgement without a frame, nor at a miss.
#[test]
fn no_frame_or_a_miss_gives_the_press_to_the_app() {
    assert_eq!(window_part_at(&Shown::BeforeFirst, (1., 1.), false), WindowPart::App);
    assert_eq!(window_part_at(&Shown::Gone(3), (1., 1.), false), WindowPart::App);
    let mut scene = Scenario::measuring(
        || div().width(100.).height(40.).window_drag(true).into_element(),
        400,
        300,
        1.0,
    )
    .expect("scenario");
    scene.settle().expect("frame");
    assert_eq!(window_part_at(&scene.shown(), (20., 20.), false), WindowPart::Drag);
    assert_eq!(window_part_at(&scene.shown(), (200., 200.), false), WindowPart::App);
    assert_eq!(window_part_at(&scene.shown(), (-5., -5.), false), WindowPart::App);
    assert_eq!(window_part_at(&scene.shown(), (f32::NAN, 20.), false), WindowPart::App);
}

/// Class 37: the window server took the press, so the UI never saw it;
/// the release that may come after the move ends no gesture and clicks
/// nothing, and the next click is an ordinary one.
#[test]
fn a_release_without_its_press_ends_nothing() {
    let clicks = Rc::new(RefCell::new(0_u32));
    let counted = Rc::clone(&clicks);
    let mut scene = Scenario::measuring(
        move || {
            let counted = Rc::clone(&counted);
            div()
                .position(Position::Relative)
                .width(400.)
                .height(40.)
                .window_drag(true)
                .child(abs(0., 0., 40., 40.).on_click(move |_| {
                    let mut n = counted.borrow_mut();
                    *n = n.saturating_add(1);
                }))
                .into_element()
        },
        400,
        300,
        1.0,
    )
    .expect("scenario");
    scene.settle().expect("frame");
    scene.hover(200., 20.);
    scene.send(Input::MouseUp { x: 20., y: 20. });
    assert_eq!(*clicks.borrow(), 0, "a stray release clicks nothing");
    scene.click(20., 20.);
    assert_eq!(*clicks.borrow(), 1, "the next click is an ordinary one");
}
