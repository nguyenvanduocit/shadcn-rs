//! SLICE (M11, ADR-0026, ADR-0037): the acceptance scenarios and the
//! failure-class tests of the run-once tabs, through shadcn. Every
//! scenario runs with the cold check on: each step matches a cold build.
//!
//! Probes are run-once instances that count their body runs (mounts) and
//! their cleanups (unmounts), until K4f's frame-report counts land.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "a scenario that cannot run is a failed test; counters are small"
)]

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gui::app::Scenario;
use gui::component::{once, show};
use gui::events::{Modifiers, NamedKey};
use gui::prelude::*;
use gui::{Animation, Bind, Element, Signal, div, on_cleanup, text};
use shadcn::tabs;

/// Body runs and cleanups of the probes made by one [`Probes`].
#[derive(Clone, Default)]
struct Probes {
    runs: Rc<Cell<u32>>,
    cleanups: Rc<Cell<u32>>,
}

impl Probes {
    /// A run-once instance showing `label` that counts its mount and its
    /// cleanup.
    fn probe(&self, label: impl Into<String>) -> Element {
        let (runs, cleanups) = (Rc::clone(&self.runs), Rc::clone(&self.cleanups));
        let label = label.into();
        once::component(move || {
            runs.set(runs.get() + 1);
            let cleanups = Rc::clone(&cleanups);
            on_cleanup(move || cleanups.set(cleanups.get() + 1));
            div().child(text(label))
        })
        .into_element()
    }

    fn counts(&self) -> (u32, u32) {
        (self.runs.get(), self.cleanups.get())
    }
}

fn scenario(f: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(f, 800, 400, 1.0).expect("a scenario");
    s.check_cold(true);
    s.settle().expect("settled");
    s
}

fn act(s: &mut Scenario, what: &str, f: impl FnOnce()) {
    s.act(what.to_owned(), f);
    s.settle().expect("settled");
}

fn key(s: &mut Scenario, k: NamedKey) {
    s.press(k, Modifiers::default());
    s.settle().expect("settled");
}

fn shows(s: &Scenario, label: &str) -> bool {
    s.last()
        .walk()
        .any(|n| !n.look.invisible && gui::inspect::find_text(std::slice::from_ref(n), label).is_some())
}

/// Each tab's name and whether it is selected, as assistive technology is
/// told, in tree order.
fn tab_states(s: &mut Scenario) -> Vec<(String, bool)> {
    let mut ts = gui::text::TextSystem::new();
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "w", &mut ts);
    let nodes: gui::hash::Map<_, _> = tree.nodes.iter().map(|(id, n)| (*id, n)).collect();
    let mut out = Vec::new();
    let mut stack = vec![accesskit::NodeId(0)];
    while let Some(id) = stack.pop() {
        let Some(n) = nodes.get(&id) else { continue };
        if n.role() == accesskit::Role::Tab {
            let label = n
                .label()
                .map(str::to_owned)
                .or_else(|| {
                    n.children().iter().find_map(|c| {
                        nodes
                            .get(c)
                            .and_then(|k| k.label().or_else(|| k.value()))
                            .map(str::to_owned)
                    })
                })
                .unwrap_or_default();
            out.push((label, n.is_selected().unwrap_or(false)));
        }
        stack.extend(n.children().iter().rev().copied());
    }
    out
}

fn tab(i: usize) -> String {
    format!("t{i}")
}

#[test]
fn kept_row_rename_updates_the_tab_name() {
    let items = Signal::new(vec![(1u8, "First")]);
    let mut s = scenario(move || {
        tabs(Bind::default_value(1u8), move |cx| {
            vec![cx.list_each(
                move || items.get(),
                |item| item.0,
                |list, row| list.trigger(row.key(), move || row.item().1.to_owned()),
            )]
        })
        .into_element()
    });
    assert!(shows(&s, "First"));
    act(&mut s, "rename", || items.set(vec![(1, "Renamed")]));
    assert!(shows(&s, "Renamed"));
    assert!(!shows(&s, "First"));
    assert_eq!(tab_states(&mut s), [("Renamed".to_owned(), true)]);
}

#[test]
fn a_compact_list_sizes_each_trigger_to_its_label() {
    let s = scenario(|| {
        tabs(Bind::default_value(0u8), |cx| {
            vec![cx.list(|list| vec![list.trigger(0u8, "A"), list.trigger(1u8, "Account settings")])]
        })
        .into_element()
    });
    let widths: Vec<_> = s
        .last()
        .walk()
        .filter(|n| n.name == Some("tabs-trigger"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE).width)
        .collect();
    assert!(
        matches!(widths.as_slice(), [short, long] if long - short > 40.0),
        "{widths:?}"
    );
}

/// Each generated permutation must reach accessibility in source order. Use
/// numeric values to exercise the same part scopes with a non-string model.
#[test]
fn keyed_typed_tabs_fill_the_list_after_each_permutation() {
    let order = Signal::new(vec![(0u8, 0u8), (1, 0), (2, 0), (3, 0)]);
    let mut s = scenario(move || {
        div()
            .child(
                tabs(Bind::default_value(0u8), move |cx| {
                    vec![cx.list_each(
                        move || order.get(),
                        |item| item.0,
                        |list, row| {
                            let id = row.key();
                            let label = move || format!("{}-{}", id, row.item().1);
                            if id == 0 {
                                list.trigger_with(id, label, gui::icon(gui::Icon::Check))
                            } else {
                                list.trigger(id, label)
                            }
                        },
                    )]
                })
                .full_width_list()
                .width(246.0),
            )
            .into_element()
    });
    let mut seed = 42u32;
    for _ in 0..24 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let mut next = order.get_untracked();
        let [_, _, a, b] = seed.to_le_bytes();
        next.swap(usize::from(a % 4), usize::from(b % 4));
        for (_, revision) in &mut next {
            *revision = a;
        }
        act(&mut s, "permute", || order.set(next.clone()));
        let expected: Vec<_> = next
            .iter()
            .map(|(id, revision)| (format!("{id}-{revision}"), *id == 0))
            .collect();
        assert_eq!(tab_states(&mut s), expected);
        assert!(shows(&s, &format!("1-{a}")));
        for n in s.last().walk().filter(|n| n.name == Some("tabs-trigger")) {
            let width = n.bounds(gui::inspect::OUTSIDE).width;
            assert!((width - 60.0).abs() < 0.1, "fill width {width}");
        }
    }
}

/// `n` tabs on `value`, each panel holding a probe.
fn probed_tabs(n: usize, value: impl Into<Bind<String>>, keep: bool, probes: &Probes) -> Element {
    let probes = probes.clone();
    let value = value.into();
    tabs(value, move |cx| {
        let probes = probes.clone();
        std::iter::once(cx.list(|l| (0..n).map(move |i| l.trigger(tab(i), tab(i))).collect()))
            .chain((0..n).map(move |i| cx.content(tab(i)).child(probes.probe(format!("panel {i}"))).finish()))
            .collect()
    })
    .keep_mounted(keep)
    .into_element()
}

// ------------------------------------------------------------ acceptance

/// Acceptance 1: a controlled change, panels kept: nothing mounts or
/// unmounts; a11y and visibility follow; the bindings run stay bounded
/// per touched node and flat in the number of tabs.
#[test]
fn a_controlled_tab_change_with_kept_panels_mounts_nothing() {
    let mut bindings = Vec::new();
    for n in [3, 30] {
        let value = Signal::new(tab(0));
        let probes = Probes::default();
        let p = probes.clone();
        let mut s = scenario(move || probed_tabs(n, value, true, &p));
        // The binding count is the live frame's: a cold build runs every
        // binding of its own tree.
        s.check_cold(false);
        assert_eq!(
            probes.counts(),
            (u32::try_from(n).unwrap_or(0), 0),
            "every kept panel mounted once"
        );
        assert!(shows(&s, "panel 0") && !shows(&s, "panel 1"));
        s.act("controlled change", || value.set(tab(1)));
        let r = s.frame("controlled change").expect("a frame");
        s.settle().expect("settled");
        assert_eq!(
            probes.counts(),
            (u32::try_from(n).unwrap_or(0), 0),
            "0 mounts, 0 unmounts"
        );
        assert!(
            shows(&s, "panel 1") && !shows(&s, "panel 0"),
            "panel 0 hidden, panel 1 shown"
        );
        let states = tab_states(&mut s);
        assert_eq!(states[0], (tab(0), false));
        assert_eq!(states[1], (tab(1), true));
        assert!(states[2..].iter().all(|(_, sel)| !sel));
        assert!(r.bindings <= 8 * 4, "{} bindings for 4 touched nodes", r.bindings);
        bindings.push(r.bindings);
    }
    assert_eq!(bindings[0], bindings[1], "the same work at 3 and 30 tabs");
}

/// Acceptance 2: panels not kept: the opened panel mounts, the old one is
/// disposed, nothing else mounts.
#[test]
fn a_controlled_tab_change_mounts_the_opened_panel_and_disposes_the_old() {
    let value = Signal::new(tab(0));
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || probed_tabs(4, value, false, &p));
    assert_eq!(probes.counts(), (1, 0), "only the selected panel is mounted");
    act(&mut s, "controlled change", || value.set(tab(2)));
    assert_eq!(probes.counts(), (2, 1), "one mount, one cleanup");
    assert!(shows(&s, "panel 2") && !shows(&s, "panel 0"));
}

/// Acceptance 2, refused: a caller keeping the value as a plain value and
/// refusing the change: nothing mounts and the old tab stays selected.
#[test]
fn a_refused_tab_change_mounts_nothing() {
    let asked = Rc::new(Cell::new(0_u32));
    let a = Rc::clone(&asked);
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || {
        let a = Rc::clone(&a);
        probed_tabs(3, Bind::value(tab(0)).on_change(move |_| a.set(a.get() + 1)), false, &p)
    });
    s.click_text("t1").expect("a press");
    s.settle().expect("settled");
    assert_eq!(asked.get(), 1, "the caller is asked");
    assert_eq!(probes.counts(), (1, 0), "nothing mounts");
    assert_eq!(tab_states(&mut s)[0], (tab(0), true), "the shown value is the caller's");
}

/// Acceptance 3: triggers in an `each`, reordered by key: no trigger
/// mounts again, focus stays on its trigger, the roving order follows the
/// source, and the arrows walk the new order.
#[test]
fn reordering_tabs_by_key_remounts_nothing_and_keeps_focus() {
    let order = Signal::new(vec!["a", "b", "c"]);
    let value = Signal::new("a".to_owned());
    let probes = Probes::default();
    let cx_held: Rc<Cell<Option<primitives::tabs::Tabs<String>>>> = Rc::default();
    let (p, h) = (probes.clone(), Rc::clone(&cx_held));
    let mut s = scenario(move || {
        let (p, h) = (p.clone(), Rc::clone(&h));
        tabs(value, move |cx| {
            h.set(Some(cx.primitive()));
            let p = p.clone();
            vec![cx.list_each(
                move || order.get(),
                |v| *v,
                move |l, row| l.trigger_with(row.key(), row.key().to_uppercase(), p.probe(row.key().to_uppercase())),
            )]
        })
        .into_element()
    });
    let tabs = cx_held.get().expect("made");
    key(&mut s, NamedKey::Tab);
    key(&mut s, NamedKey::ArrowRight);
    assert_eq!(value.get_untracked(), "b");
    let focused = s.read(gui::focus::focused).expect("focus on b");
    assert_eq!(probes.counts(), (3, 0));
    act(&mut s, "reorder", || order.set(vec!["c", "a", "b"]));
    assert_eq!(probes.counts(), (3, 0), "0 mounts, 0 unmounts");
    assert_eq!(s.read(gui::focus::focused), Some(focused), "b keeps focus");
    let names: Vec<String> = tab_states(&mut s).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["C", "A", "B"]);
    let roving: Vec<String> = tabs
        .roving()
        .items()
        .with(|items| items.iter().map(|i| i.value.clone()).collect());
    assert_eq!(roving, ["c", "a", "b"], "the roving order is the source's");
    key(&mut s, NamedKey::ArrowRight);
    assert_eq!(
        value.get_untracked(),
        "c",
        "ArrowRight from the last wraps to the first"
    );
}

const EXIT_MS: f32 = 200.0;

/// Acceptance 4, variant (b): a panel leaving with an exit, its tab chosen
/// again at half the exit: the same instance comes back, its state kept.
#[test]
fn closing_then_reopening_a_tab_panel_mid_exit_revives_it() {
    let value = Signal::new("a".to_owned());
    let probes = Probes::default();
    let count: Rc<Cell<Option<Signal<u32>>>> = Rc::default();
    let (p, c) = (probes.clone(), Rc::clone(&count));
    let mut s = Scenario::measuring(
        move || {
            let (p, c) = (p.clone(), Rc::clone(&c));
            tabs(value, move |cx| {
                let (p, c) = (p.clone(), Rc::clone(&c));
                let inner = once::component(move || {
                    let n = Signal::new(0_u32);
                    c.set(Some(n));
                    div()
                        .child(p.probe("panel a"))
                        .child(gui::text_bound(move || format!("typed {}", n.get())))
                });
                vec![
                    cx.list(|l| vec![l.trigger("a", "A"), l.trigger("b", "B")]),
                    cx.content("a")
                        .duration_ms(EXIT_MS)
                        .exit_animation(Animation::exit().fade(0.0))
                        .child(inner)
                        .finish(),
                    cx.content("b").child("panel b").finish(),
                ]
            })
            .into_element()
        },
        800,
        400,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.play_motion();
    s.settle().expect("settled");
    let n = count.get().expect("panel a mounted");
    act(&mut s, "type", || n.set(7));
    assert_eq!(probes.counts(), (1, 0));
    act(&mut s, "to b", || value.set("b".to_owned()));
    s.wait(Duration::from_millis(100));
    s.settle().expect("settled");
    assert!(shows(&s, "typed 7"), "still painted while it leaves");
    act(&mut s, "back to a", || value.set("a".to_owned()));
    assert_eq!(probes.counts(), (1, 0), "revived: no new mount, no cleanup");
    assert_eq!(count.get(), Some(n), "the same state");
    s.wait(Duration::from_millis(400));
    s.settle().expect("settled");
    assert!(shows(&s, "typed 7"), "the interrupted exit never ends it");
    assert_eq!(probes.counts(), (1, 0));
}

// ------------------------------------------------------- failure classes

/// Class 1 (panic part-way): `on_change` panics on "t1": the model is
/// written before the callback, and the tabs stay consistent (the cold
/// check compares every step).
#[test]
fn a_tab_change_whose_on_change_panics_leaves_the_tabs_consistent() {
    let value = Signal::new(tab(0));
    let p = Probes::default();
    let mut s = scenario(move || {
        probed_tabs(
            3,
            Bind::model(value).on_change(|v: String| assert!(v != "t1", "the caller's callback fails on t1")),
            false,
            &p,
        )
    });
    s.act("press t1".to_owned(), || {});
    let clicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.click_text("t1")));
    assert!(clicked.is_err(), "the caller's callback panicked");
    s.settle().expect("settled after the panic");
    assert_eq!(
        value.get_untracked(),
        tab(1),
        "the model was written before the callback"
    );
    act(&mut s, "on to t2", || value.set(tab(2)));
    assert!(shows(&s, "panel 2"));
    let states = tab_states(&mut s);
    assert_eq!(
        states.iter().filter(|(_, sel)| *sel).count(),
        1,
        "one tab selected: {states:?}"
    );
}

/// Class 2 (re-entry): the tab's `on_change` moves the chosen tab first in
/// the triggers' own source, in the same turn: one commit, no reentrant
/// borrow, focus kept.
#[test]
fn on_change_that_reorders_the_tabs_it_came_from() {
    let order = Signal::new(vec!["a", "b", "c"]);
    let value = Signal::new("a".to_owned());
    let mut s = scenario(move || {
        let bind = Bind::model(value).on_change(move |v: String| {
            order.update(|o| {
                if let Some(at) = o.iter().position(|x| *x == v) {
                    let x = o.remove(at);
                    o.insert(0, x);
                }
            });
        });
        tabs(bind, move |cx| {
            vec![cx.list_each(
                move || order.get(),
                |v| *v,
                move |l, row| l.trigger(row.key(), row.key()),
            )]
        })
        .into_element()
    });
    key(&mut s, NamedKey::Tab);
    let before = s.read(gui::focus::focused);
    key(&mut s, NamedKey::ArrowRight);
    assert_eq!(value.get_untracked(), "b");
    assert_eq!(order.get_untracked(), ["b", "a", "c"], "moved first in the same turn");
    let focused = s.read(gui::focus::focused);
    assert!(focused.is_some() && focused != before, "focus on b, wherever it moved");
}

/// Class 3 (disposal mid-flight): the whole tabs leave while a panel's
/// exit plays: nothing runs into them, each cleanup runs once.
#[test]
fn tabs_removed_while_a_panel_exit_plays() {
    let value = Signal::new("a".to_owned());
    let shown = Signal::new(true);
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = Scenario::measuring(
        move || {
            let p = p.clone();
            div()
                .child(show(
                    move || shown.get(),
                    move || {
                        let p = p.clone();
                        tabs(value, move |cx| {
                            vec![
                                cx.list(|l| vec![l.trigger("a", "A"), l.trigger("b", "B")]),
                                cx.content("a")
                                    .duration_ms(EXIT_MS)
                                    .exit_animation(Animation::exit().fade(0.0))
                                    .child(p.probe("panel a"))
                                    .finish(),
                                cx.content("b").child(p.probe("panel b")).finish(),
                            ]
                        })
                    },
                ))
                .into_element()
        },
        800,
        400,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.play_motion();
    s.settle().expect("settled");
    act(&mut s, "to b", || value.set("b".to_owned()));
    s.wait(Duration::from_millis(50));
    s.settle().expect("settled");
    act(&mut s, "remove the tabs", || shown.set(false));
    s.wait(Duration::from_millis(500));
    s.settle().expect("settled");
    assert_eq!(probes.counts(), (2, 2), "both panels torn down once");
    act(&mut s, "a write after", || value.set("a".to_owned()));
    assert_eq!(probes.counts(), (2, 2), "nothing of the gone tabs runs");
}

/// Class 7 (nesting): tabs inside a kept panel of tabs, as the docs
/// wrapper nests them: the inner tabs keep their value and their state
/// while the outer panel is hidden, and the arrows act on their own group.
#[test]
fn tabs_inside_a_kept_panel_of_tabs() {
    let outer = Signal::new("preview".to_owned());
    let inner = Signal::new("x".to_owned());
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || {
        let p = p.clone();
        tabs(outer, move |cx| {
            let p = p.clone();
            let nested = tabs(inner, move |c| {
                vec![
                    c.list(|l| vec![l.trigger("x", "X"), l.trigger("y", "Y")]),
                    c.content("x").child(p.probe("inner x")).finish(),
                    c.content("y").child(p.probe("inner y")).finish(),
                ]
            });
            vec![
                cx.list(|l| vec![l.trigger("preview", "Preview"), l.trigger("code", "Code")]),
                cx.content("preview").child(nested).finish(),
                cx.content("code").child("code").finish(),
            ]
        })
        .keep_mounted(true)
        .into_element()
    });
    s.click_text("Y").expect("a press");
    s.settle().expect("settled");
    assert_eq!(inner.get_untracked(), "y");
    key(&mut s, NamedKey::ArrowLeft);
    assert_eq!(inner.get_untracked(), "x", "the inner group's arrows");
    assert_eq!(outer.get_untracked(), "preview", "not the outer's");
    let mounted = probes.counts();
    act(&mut s, "outer to code", || outer.set("code".to_owned()));
    act(&mut s, "outer back", || outer.set("preview".to_owned()));
    assert_eq!(probes.counts(), mounted, "the kept outer panel mounted nothing again");
    assert_eq!(inner.get_untracked(), "x", "the inner value kept");
    assert!(shows(&s, "inner x"));
}

/// The virtual-list page: a command of `n` items whose row closure counts
/// the rows it builds.
fn counted_command(n: usize, built: &Rc<Cell<u32>>, search: Signal<String>) -> Element {
    let built = Rc::clone(built);
    let sections = std::sync::Arc::new(vec![shadcn::CommandSection::group(
        Some("Numbers"),
        (0..n).map(|i| shadcn::CommandItem::new(format!("number {i}"))),
    )]);
    shadcn::command()
        .search(search)
        .width(400.0)
        .child(shadcn::command_input("Search"))
        .child(shadcn::command_list(sections, move |item, row| {
            built.set(built.get() + 1);
            row.child(text(item.value.clone()))
        }))
        .into_element()
}

/// Acceptance (the virtual-list page, ADR-0026): moving the highlight
/// through a command of a million items builds again the two rows it
/// touches, not the window, and scrolling the window builds only the rows
/// coming into view.
#[test]
fn a_highlight_move_in_a_million_row_command_builds_two_rows() {
    let built = Rc::new(Cell::new(0_u32));
    let b = Rc::clone(&built);
    let search = Signal::new(String::new());
    let mut s = scenario(move || counted_command(1_000_000, &b, search));
    let window = built.get();
    assert!(window > 2 && window < 100, "only the window is built: {window}");
    for step in 0..5 {
        let before = built.get();
        key(&mut s, NamedKey::ArrowDown);
        let rebuilt = built.get() - before;
        let mut ts = gui::text::TextSystem::new();
        let focus = s.read(gui::focus::focused);
        let tree = gui::access::tree(s.last(), focus, 1.0, "w", &mut ts);
        let active = tree.nodes.iter().find_map(|(_, n)| n.active_descendant());
        let option = tree.nodes.iter().find(|(id, _)| Some(*id) == active);
        assert_eq!(option.and_then(|(_, n)| n.position_in_set()), Some(step + 1));
        assert!(
            rebuilt <= 2,
            "step {step}: {rebuilt} rows built again for one highlight move"
        );
    }
    assert!(shows(&s, "number 5"));
}

/// Class 8 (identity across change) on the virtual-list page: a search
/// that keeps an item keeps its row, and clearing it brings the list back.
#[test]
fn a_search_keeps_the_rows_it_keeps() {
    let built = Rc::new(Cell::new(0_u32));
    let b = Rc::clone(&built);
    let search = Signal::new(String::new());
    let mut s = scenario(move || counted_command(1_000, &b, search));
    act(&mut s, "search", || search.set("number 99".to_owned()));
    assert!(shows(&s, "number 99"));
    assert!(shows(&s, "number 990"));
    assert!(!shows(&s, "number 1"), "filtered out");
    act(&mut s, "clear", || search.set(String::new()));
    assert!(shows(&s, "number 1"));
}

fn command_groups_scenario(f: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(f, 800, 400, 1.0).expect("a scenario");
    s.settle().expect("settled");
    s
}

fn command_groups_tree(s: &mut Scenario) -> accesskit_consumer::Tree {
    let focus = s.read(gui::focus::focused);
    let mut text = gui::text::TextSystem::new();
    accesskit_consumer::Tree::new(gui::access::tree(s.last(), focus, 1.0, "w", &mut text), true)
}

fn command_groups_option<'a>(tree: &'a accesskit_consumer::Tree, label: &str) -> accesskit_consumer::NodeRef<'a> {
    let mut stack = vec![tree.state().root()];
    loop {
        let node = stack.pop().expect("option in tree");
        if node.role() == gui::Role::ListBoxOption && node.label().as_deref() == Some(label) {
            return node;
        }
        stack.extend(node.children());
    }
}

fn command_groups_parent(node: accesskit_consumer::NodeRef<'_>) -> accesskit_consumer::NodeRef<'_> {
    std::iter::successors(node.parent(), accesskit_consumer::NodeRef::parent)
        .find(|parent| parent.role() == gui::Role::Group)
        .expect("option's group")
}

#[test]
fn command_groups_keep_the_scrolled_heading_and_list_wide_rank() {
    use gui::inspect::OUTSIDE;
    use shadcn::{CommandItem, CommandSection};

    let sections = Arc::new(vec![
        CommandSection::group(Some("Letters"), [CommandItem::new("Alpha")]),
        CommandSection::Separator,
        CommandSection::group(
            Some("Numbers"),
            (0..80).map(|i| CommandItem::new(format!("Number {i}"))),
        ),
    ]);
    for combobox in [false, true] {
        let sections = Arc::clone(&sections);
        let open = Signal::new(true);
        let mut s = command_groups_scenario(move || {
            if combobox {
                shadcn::combobox(
                    div().child("Choose"),
                    shadcn::combobox_list(
                        "Search",
                        shadcn::combobox_items(Arc::clone(&sections), |item, row, _| {
                            row.aria_label(item.value.clone()).child(item.value.clone())
                        })
                        .max_h_px(120.0),
                    ),
                )
                .default_value(None::<String>)
                .open(open)
                .width(300.0)
                .into_element()
            } else {
                shadcn::command()
                    .width(300.0)
                    .child(shadcn::command_input("Search"))
                    .child(
                        shadcn::command_list(Arc::clone(&sections), |item, row| {
                            row.aria_label(item.value.clone()).child(item.value.clone())
                        })
                        .max_h_px(120.0),
                    )
                    .into_element()
            }
        });
        let tree = command_groups_tree(&mut s);
        assert_eq!(
            command_groups_parent(command_groups_option(&tree, "Alpha"))
                .label()
                .as_deref(),
            Some("Letters")
        );
        let mut stack = vec![tree.state().root()];
        while let Some(node) = stack.pop() {
            assert_ne!(node.role(), gui::Role::Splitter);
            stack.extend(node.children());
        }

        key(&mut s, NamedKey::End);
        let tree = command_groups_tree(&mut s);
        let option = command_groups_option(&tree, "Number 79");
        let group = command_groups_parent(option);
        assert_eq!(group.label().as_deref(), Some("Numbers"));
        assert_eq!(group.size_of_set(), None);
        assert_eq!(option.position_in_set(), Some(80));
        assert_eq!(
            option.size_of_set_from_container(&|_| accesskit_consumer::FilterResult::Include),
            Some(81)
        );

        let list_name = if combobox { "combobox-viewport" } else { "command-list" };
        let viewport = s.last().walk().find(|n| n.name == Some(list_name)).expect("viewport");
        let heading = s
            .last()
            .walk()
            .find(|n| matches!(&n.content, gui::layout::Content::Text { content, .. } if &**content == "Numbers"))
            .expect("pinned heading");
        let heading = heading.bounds(OUTSIDE);
        assert!(heading.y + heading.height <= viewport.bounds(OUTSIDE).y);
    }
}

#[test]
fn command_groups_move_a_combobox_option_without_remounting() {
    combobox_group_move(false);
}

#[test]
fn command_groups_keep_an_unkeyed_duplicate_that_crosses_its_disabled_peer() {
    combobox_group_move(true);
}

fn combobox_group_move(duplicate: bool) {
    use shadcn::{CommandItem, CommandSection};

    let moved = Signal::new(false);
    let open = Signal::new(true);
    let probes = Probes::default();
    let row_probe = probes.clone();
    let mut s = command_groups_scenario(move || {
        let probes = row_probe.clone();
        shadcn::combobox(
            div().child("Choose"),
            shadcn::combobox_list(
                "Search",
                shadcn::combobox_items(
                    move || {
                        let mut left = vec![CommandItem::new("Stay left")];
                        let mut right = vec![if duplicate {
                            CommandItem::new("Same").disabled(true)
                        } else {
                            CommandItem::new("Stay right")
                        }];
                        let moving = CommandItem::new(if duplicate { "Same" } else { "Moving" });
                        if moved.get() {
                            right.push(moving);
                        } else {
                            left.push(moving);
                        }
                        Arc::new(vec![
                            CommandSection::group(Some("First"), left),
                            CommandSection::Separator,
                            CommandSection::group(Some("Second"), right),
                        ])
                    },
                    move |item, row, _| {
                        let moving = !item.disabled && matches!(item.value.as_str(), "Moving" | "Same");
                        row.aria_label(item.value.clone())
                            .child(item.value.clone())
                            .when(moving, |row| row.child(probes.probe("")))
                    },
                ),
            ),
        )
        .default_value(None::<String>)
        .open(open)
        .width(300.0)
        .into_element()
    });

    let tree = command_groups_tree(&mut s);
    let label = if duplicate { "Same" } else { "Moving" };
    let option = command_group_options(&tree, label).remove(0);
    assert_eq!(command_groups_parent(option).label().as_deref(), Some("First"));
    assert_eq!(option.position_in_set(), Some(1));
    assert_eq!(probes.counts(), (1, 0));
    if duplicate {
        assert_command_ambiguity(&mut s, "unkeyed value \"Same\"");
    }

    act(&mut s, "move the option to the second group", || moved.set(true));
    let tree = command_groups_tree(&mut s);
    let moved_option = command_group_options(&tree, label).remove(0);
    assert_eq!(command_groups_parent(moved_option).label().as_deref(), Some("Second"));
    assert_eq!(moved_option.position_in_set(), Some(if duplicate { 1 } else { 2 }));
    assert_eq!(probes.counts(), (1, 0));
    assert_eq!(moved_option.id(), option.id());
    if duplicate {
        assert!(moved_option.is_disabled());
        assert_command_ambiguity(&mut s, "unkeyed value \"Same\"");
    }
}

fn assert_command_ambiguity(s: &mut Scenario, message: &str) {
    let reports: Vec<_> = s.take_reports().into_iter().flat_map(|r| r.duplicate_keys).collect();
    let duplicates: Vec<_> = reports
        .iter()
        .filter(|r| r.node == "command ambiguous identity")
        .collect();
    assert_eq!(duplicates.len(), 1, "{reports:?}");
    let report = duplicates.first().expect("ambiguity report");
    assert!(report.key.contains(message), "{report:?}");
    assert_eq!(report.count, 2);
}

fn command_group_edit_scenario(
    main: Signal<Arc<Vec<shadcn::CommandSection>>>,
    footer: Signal<Arc<Vec<shadcn::CommandSection>>>,
    probes: &Probes,
) -> Scenario {
    let open = Signal::new(true);
    let probes = probes.clone();
    command_groups_scenario(move || {
        let probes = probes.clone();
        shadcn::combobox(
            div().child("Choose"),
            shadcn::combobox_list(
                "Search",
                shadcn::combobox_items(
                    move || main.get(),
                    move |item, row, _| {
                        row.aria_label(item.value.clone())
                            .child(item.value.clone())
                            .child(probes.probe(""))
                    },
                )
                .footer(move || footer.get()),
            ),
        )
        .default_value(None::<String>)
        .open(open)
        .width(300.0)
        .into_element()
    })
}

#[test]
fn command_groups_keyed_move_with_disabled_flip_keeps_body() {
    use shadcn::{CommandItem, CommandSection};
    let sections = |moved| {
        let moving = CommandItem::new("Same").key(9).disabled(moved);
        let peer = CommandItem::new("Same");
        let stay = CommandItem::new("Stay");
        let (left, right) = if moved {
            (vec![stay], vec![peer, moving])
        } else {
            (vec![stay, moving], vec![peer])
        };
        Arc::new(vec![
            CommandSection::group(Some("First"), left),
            CommandSection::group(Some("Second"), right),
        ])
    };
    let main = Signal::new(sections(false));
    let probes = Probes::default();
    let mut s = command_group_edit_scenario(main, Signal::new(Arc::default()), &probes);
    let tree = command_groups_tree(&mut s);
    let moving = command_group_options(&tree, "Same").remove(0);
    act(&mut s, "move and disable the keyed option", || main.set(sections(true)));
    let tree = command_groups_tree(&mut s);
    let moved = command_group_options(&tree, "Same").remove(1);
    assert_eq!(probes.counts(), (3, 0));
    assert_eq!(moved.id(), moving.id());
    assert!(moved.is_disabled());
    assert_eq!(command_groups_parent(moved).label().as_deref(), Some("Second"));
}

fn command_group_options<'a>(tree: &'a accesskit_consumer::Tree, label: &str) -> Vec<accesskit_consumer::NodeRef<'a>> {
    command_all_options(tree)
        .into_iter()
        .filter(|node| node.label().as_deref() == Some(label))
        .collect()
}

fn command_all_options(tree: &accesskit_consumer::Tree) -> Vec<accesskit_consumer::NodeRef<'_>> {
    let mut stack = vec![tree.state().root()];
    let mut options = Vec::new();
    while let Some(node) = stack.pop() {
        if node.role() == gui::Role::ListBoxOption {
            options.push(node);
        }
        stack.extend(node.children().rev());
    }
    options
}

#[test]
fn command_groups_unkeyed_disabled_flip_keeps_both_occurrences() {
    use shadcn::{CommandItem, CommandSection};
    let sections = |disabled| {
        Arc::new(vec![
            CommandSection::group(Some("First"), [CommandItem::new("Same").disabled(disabled)]),
            CommandSection::group(Some("Second"), [CommandItem::new("Same")]),
        ])
    };
    let main = Signal::new(sections(false));
    let probes = Probes::default();
    let mut s = command_group_edit_scenario(main, Signal::new(Arc::default()), &probes);
    let before = command_groups_tree(&mut s);
    act(&mut s, "disable the first unkeyed occurrence", || {
        main.set(sections(true))
    });
    let after = command_groups_tree(&mut s);
    let ids = |tree| {
        command_group_options(tree, "Same")
            .iter()
            .map(|n| n.id())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&after), ids(&before));
    assert_eq!(probes.counts(), (2, 0));
    assert!(command_group_options(&after, "Same").remove(0).is_disabled());
}

#[test]
fn command_groups_keyed_footer_move_keeps_body() {
    use shadcn::{CommandItem, CommandSection};
    let sections = |moved| {
        let mut left = vec![CommandItem::new("Stay left")];
        let mut right = vec![CommandItem::new("Stay right")];
        let moving = CommandItem::new("Moving").key(9);
        if moved {
            right.push(moving);
        } else {
            left.push(moving);
        }
        Arc::new(vec![
            CommandSection::group(Some("First"), left),
            CommandSection::group(Some("Second"), right),
        ])
    };
    let footer = Signal::new(sections(false));
    let probes = Probes::default();
    let mut s = command_group_edit_scenario(Signal::new(Arc::default()), footer, &probes);
    let before = command_groups_tree(&mut s);
    let moving = command_groups_option(&before, "Moving");
    act(&mut s, "move the keyed footer option", || footer.set(sections(true)));
    let after = command_groups_tree(&mut s);
    let moved = command_groups_option(&after, "Moving");
    assert_eq!(probes.counts(), (3, 0));
    assert_eq!(moved.id(), moving.id());
    assert_eq!(moved.description().as_deref(), Some("Second"));
}

#[test]
fn command_groups_repeated_key_names_the_keyboard_target() {
    use shadcn::{CommandItem, CommandSection};
    let mut s = command_groups_scenario(|| {
        shadcn::command()
            .width(300.0)
            .child(shadcn::command_input("Search"))
            .child(shadcn::command_list(
                Arc::new(vec![
                    CommandSection::group(Some("First"), [CommandItem::new("Alpha").key(9)]),
                    CommandSection::group(Some("Second"), [CommandItem::new("Beta").key(9)]),
                ]),
                |item, row| row.aria_label(item.value.clone()).child(item.value.clone()),
            ))
            .into_element()
    });
    assert_command_ambiguity(&mut s, "repeated author key 9");
    for (k, label) in [(NamedKey::Home, "Alpha"), (NamedKey::End, "Beta")] {
        key(&mut s, k);
        let focus = s.read(gui::focus::focused);
        let mut text = gui::text::TextSystem::new();
        let update = gui::access::tree(s.last(), focus, 1.0, "w", &mut text);
        let target = update
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(label))
            .map(|(id, _)| *id);
        assert!(target.is_some());
        assert_eq!(update.nodes.iter().find_map(|(_, n)| n.active_descendant()), target);
    }
}

#[derive(Clone, Copy)]
struct CommandEditItem {
    key: Option<u64>,
    value: &'static str,
    disabled: bool,
    footer: bool,
    group: usize,
}

impl CommandEditItem {
    fn identity(self) -> (Option<u64>, &'static str) {
        (self.key, if self.key.is_some() { "" } else { self.value })
    }

    fn declaration(self) -> shadcn::CommandItem {
        let item = shadcn::CommandItem::new(self.value).disabled(self.disabled);
        match self.key {
            Some(key) => item.key(key),
            None => item,
        }
    }
}

fn command_edit_sections(items: &[CommandEditItem], footer: bool) -> Arc<Vec<shadcn::CommandSection>> {
    Arc::new(
        ["First", "Second"]
            .into_iter()
            .enumerate()
            .map(|(group, name)| {
                let items = items.iter().filter(|n| n.footer == footer && n.group == group);
                shadcn::CommandSection::group(Some(name), items.map(|n| n.declaration()))
            })
            .collect(),
    )
}

type CommandOccurrence = (bool, (Option<u64>, &'static str), usize);

fn command_edit_model(items: &[CommandEditItem], filtered: bool) -> Vec<(CommandOccurrence, CommandEditItem)> {
    let mut visible = Vec::new();
    for footer in [false, true] {
        let mut seen = Vec::new();
        for group in 0..2 {
            for &item in items.iter().filter(|n| n.footer == footer && n.group == group) {
                let identity = item.identity();
                let occurrence = seen.iter().filter(|&&previous| previous == identity).count();
                seen.push(identity);
                if !filtered || item.value.starts_with("Keep") {
                    visible.push(((footer, identity, occurrence), item));
                }
            }
        }
    }
    visible
}

#[test]
fn command_groups_seeded_occurrences_match_their_lifetimes() {
    let mut items = [
        (Some(9), "Other Alpha", false, false, 0),
        (None, "Keep Same", false, false, 0),
        (Some(1), "Keep Pick", false, false, 0),
        (None, "Keep Same", false, false, 1),
        (Some(9), "Keep Beta", false, false, 1),
        (None, "Keep Footer", true, true, 1),
    ]
    .map(|(key, value, disabled, footer, group)| CommandEditItem {
        key,
        value,
        disabled,
        footer,
        group,
    });
    let main = Signal::new(command_edit_sections(&items, false));
    let footer = Signal::new(command_edit_sections(&items, true));
    let probes = Probes::default();
    let mut s = command_group_edit_scenario(main, footer, &probes);
    key(&mut s, NamedKey::End);
    let tree = command_groups_tree(&mut s);
    let beta = command_groups_option(&tree, "Keep Beta");
    let mut stack = vec![tree.state().root()];
    let mut active = None;
    while let Some(node) = stack.pop() {
        active = active.or_else(|| node.active_descendant());
        stack.extend(node.children());
    }
    assert_eq!(active.map(|node| node.id()), Some(beta.id()));

    let mut rng = gui::testing::Rng::new(759);
    let mut last = Vec::new();
    let mut previous_counts = (0, 0);
    let mut filtered = false;
    for step in 0..=24 {
        let expected = command_edit_model(&items, filtered);
        let tree = command_groups_tree(&mut s);
        let options = command_all_options(&tree);
        assert_eq!(options.len(), expected.len(), "step {step}");
        let mut observed = Vec::new();
        let mut retained = 0;
        for ((occurrence, item), option) in expected.into_iter().zip(options) {
            assert_eq!(option.label().as_deref(), Some(item.value), "step {step}");
            assert_eq!(option.is_disabled(), item.disabled, "step {step}");
            let group = if item.group == 0 { "First" } else { "Second" };
            let actual_group = if item.footer {
                option.description()
            } else {
                command_groups_parent(option).label()
            };
            assert_eq!(actual_group.as_deref(), Some(group), "step {step}");
            let id = option.id();
            if let Some((_, _, previous_id)) = last
                .iter()
                .find(|&&(old, value, _)| old == occurrence && value == item.value)
            {
                retained += 1;
                assert_eq!(id, *previous_id, "step {step}, {occurrence:?}");
            }
            observed.push((occurrence, item.value, id));
        }
        let (mounts, cleanups) = probes.counts();
        assert_eq!(
            (mounts - previous_counts.0, cleanups - previous_counts.1),
            (
                u32::try_from(observed.len() - retained).expect("mounts"),
                u32::try_from(last.len() - retained).expect("cleanups")
            ),
            "step {step}"
        );
        last = observed;
        previous_counts = (mounts, cleanups);
        if step == 24 {
            break;
        }

        s.take_reports();
        if step % 4 == 2 {
            if filtered {
                key(&mut s, NamedKey::Backspace);
            } else {
                s.type_text("k");
                s.settle().expect("filter settled");
            }
            filtered = !filtered;
            assert!(s.take_reports().iter().all(|r| r.duplicate_keys.is_empty()));
        } else {
            let index = rng.index(items.len());
            let item = items.get_mut(index).expect("generated item");
            match step % 4 {
                0 => item.disabled = !item.disabled,
                1 => item.group = 1 - item.group,
                _ => item.footer = !item.footer,
            }
            act(&mut s, "edit command declarations", || {
                main.set(command_edit_sections(&items, false));
                footer.set(command_edit_sections(&items, true));
            });
        }
    }
}

// ---------------------------------------------------------------- select

#[test]
fn a_keyed_insert_in_a_select_group_shows_the_option_and_separator() {
    let choices = Signal::new(vec!["Pear"]);
    let mut s = scenario(move || {
        shadcn::select(Bind::<Option<String>>::default(), move |cx| {
            vec![
                cx.content(move |c| {
                    vec![c.group("Fruit", |_, group| {
                        group.each(
                            move || choices.get(),
                            |name| *name,
                            |g, slots, row| {
                                slots.push(g.item(row.key(), row.key()).finish());
                                slots.push(g.separator());
                            },
                        );
                    })]
                })
                .finish(),
            ]
        })
        .default_open(true)
        .width(180.0)
        .into_element()
    });
    let separators = |s: &Scenario| {
        s.last()
            .walk()
            .filter(|n| n.name == Some("select-separator") && !n.look.invisible && !n.look.dormant)
            .count()
    };
    assert!(on_screen(&s, "Pear"));
    assert_eq!(separators(&s), 1);
    act(&mut s, "insert an option before the kept row", || {
        choices.set(vec!["Apple", "Pear"])
    });
    assert!(on_screen(&s, "Apple") && on_screen(&s, "Pear"));
    assert_eq!(separators(&s), 2);
}

#[test]
fn retained_select_row_reports_its_new_name() {
    let rows = Signal::new(vec![("pear", "Pear")]);
    let mut s = scenario(move || {
        shadcn::select(Bind::<Option<String>>::default(), move |cx| {
            vec![
                cx.value("Choose"),
                cx.content_layout(move |_, slots| {
                    slots.each(
                        move || rows.get(),
                        |row| row.0,
                        |c, slots, row| slots.push(c.item(row.key(), move || row.item().1).finish()),
                    );
                })
                .finish(),
            ]
        })
        .default_open(true)
        .into_element()
    });
    assert!(on_screen(&s, "Pear"));
    act(&mut s, "rename the retained option", || {
        rows.set(vec![("pear", "Poire")])
    });
    assert!(on_screen(&s, "Poire"));
    assert!(!on_screen(&s, "Pear"));
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "w", &mut gui::text::TextSystem::new());
    let (_, option) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.role() == gui::Role::ListBoxOption)
        .expect("option");
    assert_eq!(option.label(), Some("Poire"));
}

#[test]
fn kept_select_option_and_group_follow_label_edits() {
    let choices = Signal::new(vec![("pear", "Pear")]);
    let heading = Signal::new("Fruit");
    let picked = Signal::new(Some("pear".to_owned()));
    let open = Signal::new(true);
    let mut s = scenario(move || {
        shadcn::select(picked, move |cx| {
            vec![
                cx.value("Choose"),
                cx.content(move |c| {
                    vec![c.group(
                        move || heading.get(),
                        |_, slots| {
                            slots.each(
                                move || choices.get(),
                                |choice| choice.0,
                                |g, slots, row| {
                                    slots.push(g.item(row.key(), move || row.item().1).finish());
                                    slots.push(g.separator());
                                },
                            );
                        },
                    )]
                })
                .finish(),
            ]
        })
        .open(open)
        .into_element()
    });
    let option_id = |s: &Scenario| {
        s.last()
            .walk()
            .find(|n| n.name == Some("select-item"))
            .expect("option")
            .id
    };
    let first = option_id(&s);
    assert!(on_screen(&s, "Pear"));
    act(&mut s, "rename the retained option and its group", || {
        choices.set(vec![("pear", "Poire")]);
        heading.set("Fruits frais");
    });
    assert!(
        s.last().walk().any(|n| {
            n.name == Some("select-item-text")
                && !n.look.invisible
                && !n.look.dormant
                && gui::inspect::find_text(std::slice::from_ref(n), "Poire").is_some()
        }),
        "renamed option is painted"
    );
    assert!(!on_screen(&s, "Pear"));
    assert_eq!(option_id(&s), first, "renaming keeps the option mounted");
    assert!(on_screen(&s, "Fruits frais"));

    act(&mut s, "insert a second grouped option", || {
        choices.set(vec![("pear", "Poire"), ("apple", "Pomme")]);
    });
    assert!(on_screen(&s, "Pomme"));
    assert_eq!(
        s.last()
            .walk()
            .filter(|n| n.name == Some("select-separator") && !n.look.dormant)
            .count(),
        2,
        "each grouped row contributes its separator"
    );
    let mut ts = gui::text::TextSystem::new();
    let focus = s.read(gui::focus::focused);
    let tree = accesskit_consumer::Tree::new(gui::access::tree(s.last(), focus, 1.0, "w", &mut ts), true);
    let mut stack = vec![tree.state().root()];
    let mut names = Vec::new();
    while let Some(node) = stack.pop() {
        if matches!(node.role(), gui::Role::Group | gui::Role::ListBoxOption) {
            names.push((node.role(), node.label()));
        }
        stack.extend(node.children().rev());
    }
    assert_eq!(
        names,
        [
            (gui::Role::Group, Some("Fruits frais".to_owned())),
            (gui::Role::ListBoxOption, Some("Poire".to_owned())),
            (gui::Role::ListBoxOption, Some("Pomme".to_owned())),
        ]
    );
    act(&mut s, "close the popup", || open.set(false));
    assert!(on_screen(&s, "Poire"), "the selected value uses the edited label");
}

#[path = "support/scheme.rs"]
mod scheme;

#[test]
fn focused_trigger_uses_current_scheme() {
    scheme::compare_scheme(
        || {
            tabs(Bind::default_value(1u8), |cx| {
                vec![cx.list(|l| vec![l.trigger(1u8, "First")])]
            })
            .into_element()
        },
        &["tabs-trigger"],
        true,
    );
}

#[test]
fn scheme_switch_reaches_the_select_trigger() {
    fn fixture() -> Element {
        let choice = Signal::new(Some(String::from("apple")));
        div()
            .child(tabs(Signal::new(String::from("a")), |cx| {
                vec![cx.list(|l| vec![l.trigger("a", "A")])]
            }))
            .child(
                shadcn::select(choice, |cx| {
                    vec![
                        cx.value("Fruit"),
                        cx.content(|c| vec![c.item("apple", "Apple").finish()]).finish(),
                    ]
                })
                .default_open(true),
            )
            .into_element()
    }
    let names = [
        "tabs-list",
        "tabs-trigger",
        "select-trigger",
        "select-content",
        "select-item",
        "select-item-text",
        "select-check",
    ];
    scheme::assert_scheme_switch(fixture, &names);
}

#[test]
fn select_flags_follow_bindings_on_the_mounted_trigger() {
    let flags = Signal::new(0_u8);
    let mut s = scenario(move || {
        shadcn::select(Bind::<Option<String>>::default(), |cx| vec![cx.value("Fruit")])
            .disabled(true)
            .disabled(move || flags.get() & 1 != 0)
            .required(move || flags.get() & 2 != 0)
            .invalid(move || flags.get() & 4 != 0)
            .into_element()
    });
    for bits in [7, 2, 4, 1, 6, 3, 5, 0] {
        act(&mut s, "change field flags", || flags.set(bits));
        let mut ts = gui::text::TextSystem::new();
        let focus = s.read(gui::focus::focused);
        let tree = gui::access::tree(s.last(), focus, 1.0, "w", &mut ts);
        let (_, trigger) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.role() == accesskit::Role::ComboBox)
            .expect("trigger");
        assert_eq!(trigger.is_disabled(), bits & 1 != 0);
        assert_eq!(trigger.is_required(), bits & 2 != 0);
        assert_eq!(trigger.invalid().is_some(), bits & 4 != 0);
    }
}

#[test]
fn unmounted_tabs_and_select_drop_late_model_writes() {
    use primitives::form::FormValue;
    let tab = Signal::new("a".to_owned());
    let fruit = Signal::new(None::<String>);
    let mounted = Signal::new(true);
    let handles = Rc::new(Cell::new(None));
    let tab_handle = Rc::new(Cell::new(None));
    let (a, b) = (tab_handle.clone(), handles.clone());
    let mut s = scenario(move || {
        let (a, b) = (a.clone(), b.clone());
        div()
            .child(show(
                move || mounted.get(),
                move || {
                    let (a, b) = (a.clone(), b.clone());
                    div()
                        .child(tabs(tab, move |cx| {
                            a.set(Some(cx.primitive()));
                            vec![cx.list(|l| vec![l.trigger("a", "A")])]
                        }))
                        .child(shadcn::select(fruit, move |cx| {
                            b.set(Some(cx.primitive()));
                            vec![cx.value("Fruit")]
                        }))
                },
            ))
            .into_element()
    });
    act(&mut s, "unmount", || mounted.set(false));
    act(&mut s, "late writes", || {
        tab_handle.get().expect("tabs").select("b".to_owned());
        handles.get().expect("select").set_value(Some("apple".to_owned()));
    });
    assert_eq!(tab.get_untracked(), "a");
    assert_eq!(fruit.get_untracked(), None);
}

/// Whether `label` is on screen: shown, and not in a sleeping list.
fn on_screen(s: &Scenario, label: &str) -> bool {
    s.last().walk().any(|n| {
        !n.look.invisible && !n.look.dormant && gui::inspect::find_text(std::slice::from_ref(n), label).is_some()
    })
}

/// A shadcn select of three fruits, each item holding a probe.
fn probed_select(value: impl Into<Bind<Option<String>>>, open: Signal<bool>, probes: &Probes) -> Element {
    let probes = probes.clone();
    shadcn::select(value, move |cx| {
        let probes = probes.clone();
        vec![
            cx.value("Pick a fruit"),
            cx.content_layout(move |_, r| {
                r.each(
                    || vec![("apple", "Apple"), ("banana", "Banana"), ("cherry", "Cherry")],
                    |(v, _)| *v,
                    move |c, r, row| {
                        let (v, l) = row.item_untracked();
                        let probes = probes.clone();
                        r.push(
                            c.item(v, l)
                                .body(move || vec![probes.probe(format!("probe {v}"))])
                                .finish(),
                        );
                        if v == "banana" {
                            r.push(c.separator());
                        }
                    },
                );
            })
            .finish(),
        ]
    })
    .open(open)
    .width(180.0)
    .into_element()
}

/// Acceptance (the slice's select): opening and closing the list mounts
/// no option and disposes none; it is a layer only while open.
#[test]
fn opening_and_closing_a_select_mounts_no_option() {
    let (value, open) = (Signal::new(None::<String>), Signal::new(false));
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || div().child(probed_select(value, open, &p)).into_element());
    assert_eq!(probes.counts(), (3, 0), "the items are mounted once, closed");
    for round in 0..3 {
        s.click_text("Pick a fruit").expect("the trigger");
        s.settle().expect("settled");
        assert!(open.get_untracked(), "a press opens it, round {round}");
        assert_eq!(s.open_layers().len(), 1);
        assert!(on_screen(&s, "Cherry"));
        key(&mut s, NamedKey::Escape);
        assert!(!open.get_untracked(), "Escape closes it, round {round}");
        assert!(s.open_layers().is_empty());
        assert!(!on_screen(&s, "Cherry"), "asleep, not shown");
    }
    assert_eq!(
        probes.counts(),
        (3, 0),
        "nothing mounted or disposed by opening and closing"
    );
}

/// Acceptance: a click picks, closes the list and shows the pick on the
/// trigger.
#[test]
fn a_click_picks_and_the_trigger_shows_it() {
    let (value, open) = (Signal::new(None::<String>), Signal::new(false));
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || div().child(probed_select(value, open, &p)).into_element());
    act(&mut s, "open", || open.set(true));
    s.click_text("Banana").expect("banana on screen");
    s.settle().expect("settled");
    assert_eq!(value.get_untracked().as_deref(), Some("banana"));
    assert!(!open.get_untracked(), "a single select closes as it picks");
    assert!(on_screen(&s, "Banana"), "the trigger shows the pick");
    assert!(!on_screen(&s, "Pick a fruit"));
    assert_eq!(probes.counts(), (3, 0));
}

/// Acceptance: from the keyboard, the trigger opens on an arrow key, the
/// arrows move the highlight, and Enter picks and closes.
#[test]
fn the_keyboard_opens_moves_and_picks() {
    let (value, open) = (Signal::new(Some("apple".to_owned())), Signal::new(false));
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || div().child(probed_select(value, open, &p)).into_element());
    key(&mut s, NamedKey::Tab);
    key(&mut s, NamedKey::ArrowDown);
    assert!(open.get_untracked(), "an arrow key opens it");
    key(&mut s, NamedKey::ArrowDown);
    key(&mut s, NamedKey::Enter);
    assert_eq!(
        value.get_untracked().as_deref(),
        Some("banana"),
        "the next item after the chosen one"
    );
    assert!(!open.get_untracked());
    assert!(on_screen(&s, "Banana"));
    assert_eq!(probes.counts(), (3, 0));
}

/// Class 7 (nesting): a select inside a kept tab panel: it picks, and
/// leaving the panel and coming back mounts nothing and keeps the pick.
#[test]
fn a_select_inside_a_kept_tab_panel() {
    let (tab_value, value, open) = (
        Signal::new("a".to_owned()),
        Signal::new(None::<String>),
        Signal::new(false),
    );
    let probes = Probes::default();
    let p = probes.clone();
    let mut s = scenario(move || {
        let p = p.clone();
        tabs(tab_value, move |cx| {
            vec![
                cx.list(|l| vec![l.trigger("a", "a"), l.trigger("b", "b")]),
                cx.content("a").child("panel a").finish(),
                cx.content("b").child(probed_select(value, open, &p)).finish(),
            ]
        })
        .keep_mounted(true)
        .into_element()
    });
    assert_eq!(probes.counts(), (3, 0), "the kept panel's select is mounted once");
    act(&mut s, "to b", || tab_value.set("b".to_owned()));
    act(&mut s, "open", || open.set(true));
    s.click_text("Cherry").expect("cherry on screen");
    s.settle().expect("settled");
    assert_eq!(value.get_untracked().as_deref(), Some("cherry"));
    act(&mut s, "to a", || tab_value.set("a".to_owned()));
    assert!(!on_screen(&s, "Cherry"), "the hidden panel shows nothing");
    act(&mut s, "back to b", || tab_value.set("b".to_owned()));
    assert!(on_screen(&s, "Cherry"), "the trigger keeps the pick");
    assert_eq!(probes.counts(), (3, 0), "nothing mounted again");
}

/// Class 8 (identity across change): a tab value removed and issued again
/// is a new trigger: the panel shown is named by the live trigger, and
/// the selection follows the value.
#[test]
fn a_removed_tab_value_reissued_names_the_new_trigger() {
    let order = Signal::new(vec!["a", "b"]);
    let value = Signal::new("b".to_owned());
    let mut s = scenario(move || {
        tabs(value, move |cx| {
            vec![
                cx.list_each(
                    move || order.get(),
                    |v| *v,
                    move |l, row| l.trigger(row.key(), row.key()),
                ),
                cx.content("b").child("panel b").finish(),
            ]
        })
        .into_element()
    });
    act(&mut s, "remove b", || order.set(vec!["a"]));
    act(&mut s, "b again", || order.set(vec!["a", "b"]));
    let states = tab_states(&mut s);
    assert_eq!(states, [("a".to_owned(), false), ("b".to_owned(), true)]);
    assert!(shows(&s, "panel b"));
}
