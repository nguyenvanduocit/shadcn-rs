//! Seeded generator for bound setters (GUI-MONO 1b, handoff "Generators to
//! extend"): nodes built again and again with random setters, each given a
//! value, a closure of one of two types, or a source, in random order, and
//! the signals they read toggled between builds. Every step is judged
//! against a cold layout of the same root (a tree of its own) and against a
//! model of what each setter must have written: the last setter of a field
//! wins, a closure or source follows its signal. A node keeps its cells
//! across builds, so every rebind path (same closure, another closure type,
//! the same closure type on another setter of the same value type, a value
//! between) is reached. Invariant 3's allocation side (a cell reused only
//! for the same closure and setter) is `mono_erasure`'s
//! `class_6_a_cell_is_reused_only_for_the_same_closure_and_setter`.
//!
//! `SEED=<n> ITERATIONS=1` runs one seed alone.

#![expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    reason = "a generator's indices are drawn below their lengths; a missing node fails the test"
)]

use gui::layout::{Frame, LayoutTree, UiState};
use gui::prelude::*;
use gui::reactive::Signal;
use gui::testing::Rng;
use gui::{Color, Element, div};

const NODES: usize = 3;
const STEPS: usize = 40;
const COLOURS: [Color; 2] = [Color::BLACK, Color::WHITE];
const ALPHAS: [f32; 2] = [0.25, 0.75];

/// What a colour setter is given.
#[derive(Clone, Copy, Debug)]
enum Given {
    /// A value.
    Fixed(usize),
    /// A closure of type `A` over the node's flag.
    ClosureA,
    /// A closure of type `B` over the node's flag.
    ClosureB,
    /// The flag's map, a source.
    Map,
}

/// What `opacity` is given.
#[derive(Clone, Copy, Debug)]
enum Alpha {
    Fixed(usize),
    Closure,
    Signal,
}

/// One setter of a node, in the order it is called.
#[derive(Clone, Copy, Debug)]
enum Setter {
    Background(Given),
    Border(Given),
    Opacity(Alpha),
}

/// One node's build, and the signals it reads.
#[derive(Clone, Debug)]
struct Build {
    setters: Vec<Setter>,
}

fn shade_a(on: Signal<bool>) -> impl Fn() -> Option<Color> + 'static {
    move || Some(COLOURS[usize::from(on.get())])
}

fn shade_b(on: Signal<bool>) -> impl Fn() -> Option<Color> + 'static {
    move || Some(COLOURS[1 - usize::from(on.get())])
}

fn colour(given: Given, on: bool) -> Option<Color> {
    Some(match given {
        Given::Fixed(k) => COLOURS[k],
        Given::ClosureA | Given::Map => COLOURS[usize::from(on)],
        Given::ClosureB => COLOURS[1 - usize::from(on)],
    })
}

fn random_given(rng: &mut Rng) -> Given {
    match rng.below(4) {
        0 => Given::Fixed(rng.index(2)),
        1 => Given::ClosureA,
        2 => Given::ClosureB,
        _ => Given::Map,
    }
}

fn random_build(rng: &mut Rng) -> Build {
    let mut setters = Vec::new();
    for _ in 0..rng.below(4) {
        setters.push(match rng.below(3) {
            0 => Setter::Background(random_given(rng)),
            1 => Setter::Border(random_given(rng)),
            _ => Setter::Opacity(match rng.below(3) {
                0 => Alpha::Fixed(rng.index(2)),
                1 => Alpha::Closure,
                _ => Alpha::Signal,
            }),
        });
    }
    Build { setters }
}

/// The signals of one node.
#[derive(Clone, Copy)]
struct Inputs {
    on: Signal<bool>,
    alpha: Signal<f32>,
}

fn colour_setter(d: gui::Div, given: Given, on: Signal<bool>, border: bool) -> gui::Div {
    match (given, border) {
        (Given::Fixed(k), false) => d.background(COLOURS[k]),
        (Given::Fixed(k), true) => d.border_color(COLOURS[k]),
        (Given::ClosureA, false) => d.background(shade_a(on)),
        (Given::ClosureA, true) => d.border_color(shade_a(on)),
        (Given::ClosureB, false) => d.background(shade_b(on)),
        (Given::ClosureB, true) => d.border_color(shade_b(on)),
        (Given::Map, false) => d.background(on.map(|o| Some(COLOURS[usize::from(*o)]))),
        (Given::Map, true) => d.border_color(on.map(|o| Some(COLOURS[usize::from(*o)]))),
    }
}

const NAMES: [&str; NODES] = ["n0", "n1", "n2"];

fn root(builds: &[Build], inputs: &[Inputs]) -> Element {
    div()
        .children(builds.iter().zip(inputs).zip(NAMES).map(|((b, i), name)| {
            let mut d = div().named(name).width(10.0).height(10.0);
            for s in &b.setters {
                d = match *s {
                    Setter::Background(g) => colour_setter(d, g, i.on, false),
                    Setter::Border(g) => colour_setter(d, g, i.on, true),
                    Setter::Opacity(Alpha::Fixed(k)) => d.opacity(ALPHAS[k]),
                    Setter::Opacity(Alpha::Closure) => {
                        let alpha = i.alpha;
                        d.opacity(move || alpha.get())
                    }
                    Setter::Opacity(Alpha::Signal) => d.opacity(i.alpha),
                };
            }
            d
        }))
        .into_element()
}

/// What the model says node `b` shows: the last setter of each field.
fn expected(b: &Build, on: bool, alpha: f32) -> (Option<Color>, Option<Color>, f32) {
    let (mut bg, mut border, mut opacity) = (None, None, 1.0);
    for s in &b.setters {
        match *s {
            Setter::Background(g) => bg = colour(g, on),
            Setter::Border(g) => border = colour(g, on),
            Setter::Opacity(Alpha::Fixed(k)) => opacity = ALPHAS[k],
            Setter::Opacity(Alpha::Closure | Alpha::Signal) => opacity = alpha,
        }
    }
    (bg, border, opacity)
}

fn shown(frame: &Frame) -> Vec<(Option<Color>, Option<Color>, f32)> {
    NAMES
        .iter()
        .map(|name| {
            let n = frame
                .walk()
                .find(|n| n.name == Some(*name))
                .expect("every node is laid out");
            (n.look.background, n.look.border_color, n.look.opacity)
        })
        .collect()
}

fn run(seed: u64) {
    let mut rng = Rng::new(seed);
    let inputs: Vec<Inputs> = (0..NODES)
        .map(|_| Inputs {
            on: Signal::new(rng.chance(0.5)),
            alpha: Signal::new(ALPHAS[rng.index(2)]),
        })
        .collect();
    let mut builds: Vec<Build> = (0..NODES).map(|_| random_build(&mut rng)).collect();
    let (mut tree, mut text) = (LayoutTree::new(), gui::text::TextSystem::new());
    let mut el = root(&builds, &inputs);
    for step in 0..STEPS {
        let what = match rng.below(3) {
            0 => {
                let k = rng.index(NODES);
                builds[k] = random_build(&mut rng);
                el = root(&builds, &inputs);
                format!("node {k} built again as {:?}", builds[k])
            }
            1 => {
                let k = rng.index(NODES);
                inputs[k].on.update(|o| *o = !*o);
                format!("node {k}'s flag toggled")
            }
            _ => {
                let k = rng.index(NODES);
                inputs[k]
                    .alpha
                    .update(|a| *a = if *a == ALPHAS[0] { ALPHAS[1] } else { ALPHAS[0] });
                format!("node {k}'s alpha toggled")
            }
        };
        tree.layout(
            &el,
            200.0,
            100.0,
            &UiState::default(),
            &mut gui::Motion::default(),
            &mut text,
        );
        let live = shown(tree.frame());
        let cold = shown(&gui::layout::layout(
            &el,
            200.0,
            100.0,
            &UiState::default(),
            &mut gui::Motion::default(),
            &mut gui::text::TextSystem::new(),
        ));
        assert_eq!(
            live, cold,
            "seed {seed} step {step} ({what}): the retained layout equals a cold one"
        );
        let model: Vec<_> = builds
            .iter()
            .zip(&inputs)
            .map(|(b, i)| expected(b, i.on.get_untracked(), i.alpha.get_untracked()))
            .collect();
        assert_eq!(
            live, model,
            "seed {seed} step {step} ({what}): each node shows its last setters"
        );
    }
    drop(el);
    for i in inputs {
        i.on.dispose();
        i.alpha.dispose();
    }
}

#[test]
fn bound_setters_seeded() {
    gui::testing::run_seeded(64, &[], run);
}
