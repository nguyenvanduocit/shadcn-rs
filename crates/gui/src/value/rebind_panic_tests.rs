use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use crate::focus::FocusRoot;
use crate::inspect::OUTSIDE;
use crate::layout::{Content, Frame, FrameNode, LayoutTree};
use crate::prelude::*;
use crate::testing::{Rng, run_seeded};
use crate::text::TextSystem;
use crate::{Color, Element, Signal, div};

const PANIC: &str = "bound getter panicked";

struct Inputs {
    base: Option<u16>,
    mapped: bool,
    value: Signal<Option<u16>>,
    other: Signal<bool>,
    calls: Rc<Cell<usize>>,
    cold_calls: Rc<Cell<usize>>,
}

impl Inputs {
    fn new(base: Option<u16>, value: Option<u16>, mapped: bool) -> Self {
        Self {
            base,
            mapped,
            value: Signal::new(value),
            other: Signal::new(false),
            calls: Rc::default(),
            cold_calls: Rc::default(),
        }
    }

    fn root(&self, offset: u16) -> Element {
        let (value, other) = (self.value, self.other);
        let (calls, cold_calls) = (Rc::clone(&self.calls), Rc::clone(&self.cold_calls));
        let read = move |value: Option<u16>| {
            if !crate::engine::forking() {
                calls.set(calls.get().saturating_add(1));
            }
            f32::from(value.expect(PANIC).saturating_add(offset))
        };
        let node = div().named("width").height(10.0).background(move || {
            if crate::engine::forking() {
                cold_calls.set(cold_calls.get().saturating_add(1));
            }
            if other.get() { Color::BLACK } else { Color::WHITE }
        });
        let node = match self.base {
            Some(base) => node.width(f32::from(base)),
            None => node,
        };
        let node = if self.mapped {
            node.width(value.map(move |value| read(*value)))
        } else {
            node.width(move || read(value.get()))
        };
        div().child(node).into_element()
    }

    fn change_other(&self) {
        self.other.update(|v| *v = !*v);
    }
}

struct Width {
    inputs: Inputs,
    root: Element,
    layout: Retained,
}

struct Retained {
    tree: LayoutTree,
    text: TextSystem,
    window: Rc<FocusRoot>,
}

impl Retained {
    fn new() -> Self {
        Self {
            tree: LayoutTree::new(),
            text: TextSystem::new(),
            window: FocusRoot::new(),
        }
    }

    fn settle(&mut self, root: &Element, panics: bool) -> &Frame {
        let result = catch_unwind(AssertUnwindSafe(|| {
            crate::engine::turn(&self.window, |_| {
                self.tree.layout(
                    root,
                    200.0,
                    100.0,
                    &Default::default(),
                    &mut Default::default(),
                    &mut self.text,
                );
            })
            .expect("layout turn");
        }));
        check_panic(result, panics);
        self.tree.frame()
    }
}

impl Width {
    fn new(base: Option<u16>, value: Option<u16>, mapped: bool) -> Self {
        let inputs = Inputs::new(base, value, mapped);
        Self {
            root: inputs.root(0),
            inputs,
            layout: Retained::new(),
        }
    }

    fn settle(&mut self, panics: bool) -> f32 {
        width_node(self.layout.settle(&self.root, panics)).bounds(OUTSIDE).width
    }

    fn rebind(&mut self, offset: u16, value: Option<u16>) {
        self.inputs.value.set(value);
        self.root = self.inputs.root(offset);
    }
}

fn width_node(frame: &Frame) -> &FrameNode {
    frame
        .nodes
        .iter()
        .find(|n| n.name == Some("width"))
        .expect("laid out node")
}

fn check_panic(result: std::thread::Result<()>, panics: bool) {
    if panics {
        let panic = result.expect_err("the bound getter must panic");
        let message = panic
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| panic.downcast_ref::<String>().map(String::as_str));
        assert!(
            message.is_some_and(|message| message == PANIC || message.ends_with(": bound getter panicked")),
            "the binding panic must reach the caller: {message:?}"
        );
    } else {
        result.expect("no panic");
    }
}

fn cold_layout<T>(node: Element, panics: bool, read: impl FnOnce(&Frame) -> T) -> T {
    let root = div().child(node).into_element();
    let mut output = None;
    let result = catch_unwind(AssertUnwindSafe(|| {
        let window = FocusRoot::new();
        crate::engine::turn(&window, |_| {
            let frame = crate::layout::layout(
                &root,
                200.0,
                100.0,
                &Default::default(),
                &mut Default::default(),
                &mut Default::default(),
            );
            output = Some(read(&frame));
        })
        .expect("cold layout turn");
    }));
    check_panic(result, panics);
    output.expect("cold layout completed")
}

fn fixed_width(value: Option<u16>) -> f32 {
    let node = div().named("width").height(10.0);
    let node = match value {
        Some(value) => node.width(f32::from(value)),
        None => node,
    };
    cold_layout(node.into_element(), false, |frame| {
        width_node(frame).bounds(OUTSIDE).width
    })
}

// An independent mount must execute a never-successful getter itself. The
// frame checker normally substitutes the live mount's held write or absence.
fn first_panic_width(base: Option<u16>, mapped: bool) -> f32 {
    let node = div().named("width").height(10.0);
    let node = match base {
        Some(base) => node.width(f32::from(base)),
        None => node,
    };
    let scope = crate::Scope::new();
    let value = scope.run(|| Signal::new(None::<u16>));
    let node = if mapped {
        node.width(value.map(|value| f32::from(value.expect(PANIC))))
    } else {
        node.width(move || f32::from(value.get().expect(PANIC)))
    };
    let width = cold_layout(node.into_element(), true, |frame| {
        width_node(frame).bounds(OUTSIDE).width
    });
    scope.dispose();
    width
}

#[test]
fn first_bind_uses_the_previous_setter_or_default_when_the_getter_panics() {
    for (base, expected) in [(Some(25), 25.0), (None, fixed_width(None))] {
        assert_eq!(Width::new(base, None, false).settle(true), expected);
        assert_eq!(first_panic_width(base, false), expected);
    }
}

#[test]
fn rerun_holds_the_last_value_and_recovers_when_its_dependency_changes() {
    let mut width = Width::new(Some(25), Some(80), false);
    assert_eq!(width.settle(false), 80.0);
    width.inputs.value.set(None);
    assert_eq!(width.settle(true), 80.0);
    let calls = width.inputs.calls.get();
    width.inputs.change_other();
    assert_eq!(width.settle(false), 80.0);
    assert_eq!(width.inputs.calls.get(), calls);
    width.inputs.value.set(Some(60));
    assert_eq!(width.settle(false), 60.0);
}

#[test]
fn rebind_panicking_width_matches_a_fresh_mount() {
    for mapped in [true, false] {
        let mut width = Width::new(Some(25), Some(80), mapped);
        assert_eq!(width.settle(false), 80.0);
        let id = width_node(width.layout.tree.frame()).id;
        width.rebind(10, None);
        assert_eq!(width.settle(true), first_panic_width(Some(25), mapped));
        assert_eq!(width_node(width.layout.tree.frame()).id, id);
    }
}

#[test]
fn rerun_after_rebind_holds_the_rebound_getters_value() {
    let mut width = Width::new(Some(25), Some(80), false);
    assert_eq!(width.settle(false), 80.0);
    width.rebind(10, Some(80));
    assert_eq!(width.settle(false), 90.0);
    width.inputs.value.set(None);
    assert_eq!(width.settle(true), 90.0);
}

fn label(frame: &Frame, name: &str) -> Option<String> {
    let index = frame
        .nodes
        .iter()
        .position(|n| n.name == Some(name))
        .expect("labelled node");
    frame
        .behaviour
        .get(index)
        .expect("labelled behaviour")
        .semantics
        .label
        .clone()
}

fn content<'a>(frame: &'a Frame, name: &str) -> &'a Content {
    &frame
        .nodes
        .iter()
        .find(|n| n.name == Some(name))
        .expect("content node")
        .content
}

fn shown_text(frame: &Frame) -> String {
    match content(frame, "text") {
        Content::Text { content, .. } => content.to_string(),
        other => {
            assert_eq!(other, &Content::None);
            String::new()
        }
    }
}

fn compare_rebind<T: std::fmt::Debug + PartialEq>(
    good: Element,
    bad: Element,
    read: impl Fn(&Frame) -> T,
    before: T,
    fallback: T,
) {
    let mut live = Retained::new();
    assert_eq!(read(live.settle(&div().child(good).into_element(), false)), before);
    let after = read(live.settle(&div().child(bad.clone()).into_element(), true));
    let cold = cold_layout(bad, true, read);
    assert_eq!(cold, fallback);
    assert_eq!(after, cold);
}

#[test]
fn rebind_panicking_label_matches_a_fresh_mount() {
    let node = |value: Option<&'static str>| {
        div()
            .named("label")
            .aria_label("fallback")
            .aria_label(move || value.expect(PANIC).to_owned())
            .into_element()
    };
    compare_rebind(
        node(Some("old")),
        node(None),
        |frame| label(frame, "label"),
        Some("old".to_owned()),
        Some("fallback".to_owned()),
    );
}

#[test]
fn rebuilding_the_label_definition_with_the_same_getter_keeps_its_held_value() {
    struct SharedLabel(Rc<dyn Fn() -> Option<String>>);

    impl super::IntoValue<Option<String>, ()> for SharedLabel {
        fn into_value(self) -> super::Value<Option<String>> {
            super::Value::Bound(self.0)
        }
    }

    let value = Signal::new(Some("old"));
    let read: Rc<dyn Fn() -> Option<String>> = Rc::new(move || Some(value.get().expect(PANIC).to_owned()));
    let root = || {
        div()
            .child(
                div()
                    .named("label")
                    .aria_label("fallback")
                    .aria_label(SharedLabel(Rc::clone(&read))),
            )
            .into_element()
    };
    let mut live = Retained::new();
    assert_eq!(label(live.settle(&root(), false), "label").as_deref(), Some("old"));
    value.set(None);
    assert_eq!(label(live.settle(&root(), true), "label").as_deref(), Some("old"));
}

#[test]
fn rebind_panicking_text_matches_a_fresh_mount() {
    let node = |value: Option<&'static str>| {
        crate::text_bound(move || value.expect(PANIC).to_owned())
            .named("text")
            .into_element()
    };
    compare_rebind(
        node(Some("old")),
        node(None),
        shown_text,
        "old".to_owned(),
        String::new(),
    );
}

#[derive(Debug, PartialEq)]
struct Picture;

impl crate::chunk::Picture for Picture {
    fn draw(&self, _: crate::geometry::Bounds, _: f32, _: u64, _: &mut Vec<crate::scene::Item>) {}
}

#[test]
fn rebind_panicking_drawing_matches_a_fresh_mount() {
    let node = |value: Option<fn() -> Picture>| {
        crate::drawing(move || crate::chunk::Drawing::new(value.expect(PANIC)()))
            .named("drawing")
            .size(10.0)
            .into_element()
    };
    compare_rebind(
        node(Some(|| Picture)),
        node(None),
        |frame| content(frame, "drawing").clone(),
        Content::Drawn(crate::chunk::Drawing::new(Picture)),
        Content::None,
    );
}

#[cfg(debug_assertions)]
#[test]
fn cold_check_reuses_a_held_write_and_checks_other_bindings() {
    fn settle(scene: &mut crate::Scenario, panics: bool) -> f32 {
        let result = catch_unwind(AssertUnwindSafe(|| scene.settle().expect("frame")));
        check_panic(result, panics);
        width_node(scene.last()).bounds(OUTSIDE).width
    }

    for value in [None, Some(80)] {
        let inputs = Inputs::new(Some(25), value, false);
        let root = inputs.root(0);
        let mut scene = crate::Scenario::measuring(move || root, 200, 100, 1.0).expect("scenario");
        scene.check_cold(true);
        let want = f32::from(value.unwrap_or(25));
        assert_eq!(settle(&mut scene, value.is_none()), want);
        if value.is_some() {
            scene.act("panic on rerun", || inputs.value.set(None));
            assert_eq!(settle(&mut scene, true), want);
        }
        assert!(matches!(scene.check_report(), crate::engine::CheckReport::Ok));
        let cold_calls = inputs.cold_calls.get();
        scene.act("change background", || inputs.change_other());
        assert_eq!(settle(&mut scene, false), want);
        assert!(inputs.cold_calls.get() > cold_calls, "the background was checked");
    }
}

#[derive(Clone, Copy, Debug)]
enum Edit {
    Rebind(Option<u16>),
    Rerun(Option<u16>),
    Background,
}

fn bound_text_and_label(read: impl Fn() -> String + Clone + 'static, other: Signal<bool>) -> Element {
    crate::text_bound(read.clone())
        .named("text")
        .aria_label("fallback")
        .aria_label(read)
        .background(move || if other.get() { Color::BLACK } else { Color::WHITE })
        .into_element()
}

fn text_and_label(frame: &Frame) -> (String, Option<String>) {
    (shown_text(frame), label(frame, "text"))
}

/// The binding edit stream of the structural generator. On a rerun panic
/// the model supplies only the value the current getter last returned.
pub(crate) fn rebind_edits(seed: u64, steps: usize) {
    let mut rng = Rng::new(seed);
    let mapped = rng.index(2) == 0;
    let mut width = Width::new(Some(25), Some(80), mapped);
    assert_eq!(width.settle(false), 80.0);
    let mut offset = 0_u16;
    let mut value = Some(80_u16);
    let mut held = value;
    let (input, other) = (width.inputs.value, width.inputs.other);
    let bound = |offset| {
        bound_text_and_label(
            move || input.get().expect(PANIC).saturating_add(offset).to_string(),
            other,
        )
    };
    let mut root = div().child(bound(0)).into_element();
    let mut tracked = Retained::new();
    assert_eq!(
        text_and_label(tracked.settle(&root, false)),
        ("80".to_owned(), Some("80".to_owned()))
    );
    for step in 0..steps {
        // Start with a guaranteed rebind panic, then vary the edit stream.
        let next = 40_u16.saturating_add(u16::from(rng.next_u64().to_le_bytes()[0] % 40));
        let edit = match if step == 0 { 0 } else { rng.index(5) } {
            0 => Edit::Rebind(None),
            1 => Edit::Rebind(Some(next)),
            2 => Edit::Rerun(None),
            3 => Edit::Rerun(Some(next)),
            _ => Edit::Background,
        };
        let panics = match edit {
            Edit::Rebind(next_value) => {
                offset = offset.saturating_add(1);
                width.rebind(offset, next_value);
                root = div().child(bound(offset)).into_element();
                held = None;
                value = next_value;
                value.is_none()
            }
            Edit::Rerun(next_value) => {
                width.inputs.value.set(next_value);
                let was = std::mem::replace(&mut value, next_value);
                value.is_none() && was.is_some()
            }
            Edit::Background => {
                width.inputs.change_other();
                false
            }
        };
        let live = width.settle(panics);
        let live_text = text_and_label(tracked.settle(&root, panics));
        if let Some(value) = value {
            held = Some(value.saturating_add(offset));
        }
        let cold = match held {
            Some(last) => fixed_width(Some(last)),
            None => first_panic_width(Some(25), mapped),
        };
        assert_eq!(live, cold, "seed {seed}, step {step}, edit {edit:?}");
        let cold_node = match held {
            Some(last) => crate::text(last.to_string())
                .named("text")
                .aria_label(last.to_string())
                .into_element(),
            None => bound(offset),
        };
        let cold_text = cold_layout(cold_node, held.is_none(), text_and_label);
        assert_eq!(live_text, cold_text, "seed {seed}, step {step}, edit {edit:?}");
    }
}

#[test]
fn seeded_rebind_panics_match_a_cold_rebuild_after_every_edit() {
    run_seeded(8, &[], |seed| rebind_edits(seed, 20));
}
