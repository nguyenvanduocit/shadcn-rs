//! ADR-0021's checks: an update holds only what changed, keeps AccessKit's
//! contract and equals the whole tree; text fields expose their runs and
//! take a selection; virtual lists expose rows and keep pinned ones.

use crate::hash::Map;
use std::cell::Cell;

use crate::inspect::OUTSIDE;
use std::rc::Rc;

use accesskit::{Action, ActionData, ActionRequest, Node, NodeId, Role, TextPosition, TextSelection, TreeId};
use accesskit_consumer::{NodeRef, Tree, TreeChangeHandler};

use super::*;
use crate::app::Scenario;
use crate::edit::TextField;
use crate::element::{Element, IntoElement, div, icon, text, text_input};
use crate::icon::Icon;
use crate::interact::InputState;
use crate::layout::layout;
use crate::list::ListState;
use crate::prelude::*;
use crate::reactive::Signal;
use crate::window::Input;

#[test]
fn access_tree_mismatch_names_the_lowest_node() {
    fn run() -> (Option<String>, Vec<NodeId>) {
        let mut scenario = Scenario::measuring(|| div().role(Role::Group), 100, 100, 1.0).expect("a frame");
        scenario.settle().expect("settled");
        let frame = scenario.pipeline().frame();
        let mut fixture = Accessibility::default();
        let _ = fixture.update(frame, None, 1.0, "page", &mut crate::text::TextSystem::new());
        let (_, entry) = fixture.kept.into_iter().next().expect("a kept node");
        let mut left = Accessibility::default();
        let mut right = Accessibility::default();
        for i in crate::testing::drain_order_keys() {
            for (tree, children) in [(&mut left, vec![]), (&mut right, vec![NodeId(100)])] {
                tree.kept.insert(
                    NodeId(u64::from(i)),
                    Kept {
                        inputs: entry.inputs.clone(),
                        children,
                        runs: Vec::new(),
                        inline: None,
                        told: Told::default(),
                        stamp: 0,
                    },
                );
            }
        }
        (left.differs_from(&right), left.kept.keys().copied().collect())
    }
    let [a, b] = crate::testing::DRAIN_HASH_SEEDS.map(|seed| crate::testing::with_hash_seed(seed, run));
    assert_eq!(a.0.as_deref(), Some("node #0's children: [] against [#100]"));
    assert_eq!(a.0, b.0);
    // The retained tree still uses foldhash's per-instance seed.
    assert_ne!(a.1, b.1);
}

#[test]
fn frame_slot_modal_at_same_ordinal_hides_retained_layer() {
    let lower = Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            use crate::element::{Positioning, deferred};
            let bottom = |name| {
                deferred(
                    Positioning::Fill,
                    div().named(name).role(Role::Group).display(move || {
                        if lower.get() {
                            crate::style::Display::Flex
                        } else {
                            crate::style::Display::None
                        }
                    }),
                )
            };
            div()
                .child(bottom("first lower layer"))
                .child(bottom("second lower layer"))
                .child(deferred(
                    Positioning::Fill,
                    div()
                        .named("old modal")
                        .layer(move || crate::Layer::new().modal(lower.get())),
                ))
                .child(deferred(
                    Positioning::Fill,
                    div().named("retained layer").role(Role::Group),
                ))
                .child(deferred(
                    Positioning::Fill,
                    div()
                        .named("new modal")
                        .layer(move || crate::Layer::new().modal(!lower.get())),
                ))
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    let before = update(&mut s);
    let retained = s
        .last()
        .walk()
        .find(|n| n.name == Some("retained layer"))
        .expect("retained layer")
        .id;
    let retained = id_of(retained);
    let old = by_id(&before);
    assert!(!old[&retained].is_hidden());
    assert_eq!(crate::layer::Stack::of(s.last()).floor_layer, 3);
    s.act("close two layers and move the top modal", || lower.set(false));
    let delta = by_id(&update(&mut s));
    assert_eq!(crate::layer::Stack::of(s.last()).floor_layer, 3);
    let cold = by_id(&full(&mut s));
    assert!(cold[&retained].is_hidden(), "cold rebuild hides the retained layer");
    assert_eq!(delta.get(&retained), cold.get(&retained));
}

#[test]
fn frame_slot_access_patches_a_removed_subtree_without_walking_the_page() {
    let shown = Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(div().named("host").role(Role::Group).child(crate::component::show(
                    move || shown.get(),
                    || div().role(Role::Group).child(div().role(Role::Button)),
                )))
                .child(div().children((0..64).map(|_| div().role(Role::Button))))
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    update(&mut s);
    let host = s.last().walk().find(|n| n.name == Some("host")).expect("host").id;
    s.act("remove the subtree", || shown.set(false));
    s.settle().expect("settled removal");
    let before = crate::layout::walk_visits();
    let delta = s.pipeline_mut().access_update(1.0, "page");
    assert_eq!(crate::layout::walk_visits(), before);
    let host = id_of(host);
    let cold = by_id(&full(&mut s));
    assert_eq!(by_id(&delta).get(&host), cold.get(&host));
}

#[test]
fn a_screen_reader_reads_names_roles_and_focus_and_can_press_and_type() {
    let pressed = Rc::new(Cell::new(0));
    let field = TextField::new("");
    let p = Rc::clone(&pressed);
    let root = div()
        .child(
            div()
                .on_click(move |_| p.set(p.get() + 1))
                .child(icon(Icon::Plus))
                .child(text("New agent")),
        )
        .child(div().aria_label("Close").role(Role::Button).child(icon(Icon::X)))
        .child(div().aria_hidden(true).child(text("decoration")))
        .child(text_input(&field).placeholder("Ask the assistant").width(200.0))
        .into_element();
    let mut text_system = TextSystem::new();
    let mut ui = InputState::default();
    field.focus.focus();
    ui.sync_focus(&crate::layout::LayoutTree::default());
    let frame = layout(
        &root,
        400.0,
        200.0,
        ui.state(),
        &mut crate::motion::Motion::default(),
        &mut text_system,
    );
    let update = tree(&frame, crate::focus::focused(), 2.0, "Remit", &mut text_system);
    let find = |role: Role| update.nodes.iter().filter(move |(_, n)| n.role() == role);

    let (button_id, button) = find(Role::Button).next().unwrap();
    let labels: Vec<_> = button
        .children()
        .iter()
        .filter_map(|c| update.nodes.iter().find(|(id, _)| id == c))
        .map(|(_, n)| (n.role(), n.value().map(str::to_owned)))
        .collect();
    assert_eq!(
        labels,
        [(Role::Label, Some("New agent".to_owned()))],
        "a nameless icon says nothing"
    );
    assert!(button.supports_action(Action::Click));
    assert_eq!(find(Role::Button).nth(1).and_then(|(_, n)| n.label()), Some("Close"));
    assert!(
        update.nodes.iter().all(|(_, n)| n.value() != Some("decoration")),
        "what is hidden is not read"
    );
    let (input_id, input) = find(Role::TextInput).next().unwrap();
    assert_eq!(input.placeholder(), Some("Ask the assistant"));
    assert_eq!(update.focus, *input_id, "focus is where the caret is");

    let ask = |action, target_node, data| ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node,
        data,
    };
    ui.act(&frame, &mut text_system, &ask(Action::Click, *button_id, None));
    assert_eq!(pressed.get(), 1, "pressing from a screen reader clicks");
    ui.act(
        &frame,
        &mut text_system,
        &ask(Action::SetValue, *input_id, Some(ActionData::Value("hello".into()))),
    );
    assert_eq!(field.text(), "hello");
}

// ── A1: only what changed ────────────────────────────────────────────────────

/// A label and `items` clickable rows under one parent.
fn page(label: Signal<String>, items: Signal<usize>) -> impl Fn() -> Element + Clone {
    move || {
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .child(crate::text_bound(move || label.get()))
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(crate::component::each(
                        move || (0..items.get()).collect(),
                        |i| *i,
                        |row| {
                            let i = row.key();
                            div()
                                .key(u64::try_from(i).unwrap())
                                .on_click(|_| {})
                                .child(text(format!("item {i}")))
                        },
                    )),
            )
            .into_element()
    }
}

fn update(s: &mut Scenario) -> TreeUpdate {
    s.settle().unwrap();
    s.pipeline_mut().access_update(1.0, "page")
}

fn full(s: &mut Scenario) -> TreeUpdate {
    s.pipeline_mut().access_tree(1.0, "page")
}

fn by_id(u: &TreeUpdate) -> Map<NodeId, Node> {
    u.nodes.iter().cloned().collect()
}

#[test]
fn an_update_holds_the_nodes_that_changed_and_parents_whose_children_did() {
    let label = Signal::labeled("label", "one".to_owned());
    let items = Signal::labeled("items", 3_usize);
    let mut s = Scenario::measuring(page(label, items), 300, 300, 1.0).unwrap();

    let first = update(&mut s);
    assert!(first.tree.is_some(), "the first update is the whole tree");
    let whole = full(&mut s);
    assert_eq!(by_id(&first), by_id(&whole));
    let stats = s.pipeline().access_stats();
    assert!(stats.full && stats.sent == stats.nodes && stats.nodes == whole.nodes.len());

    let still = update(&mut s);
    assert!(
        still.nodes.is_empty(),
        "nothing changed, nothing sent: {:?}",
        still.nodes
    );
    assert!(still.tree.is_none());

    s.act("relabel", || label.set("two".to_owned()));
    let relabelled = update(&mut s);
    assert_eq!(relabelled.nodes.len(), 1, "{:?}", relabelled.nodes);
    assert_eq!(relabelled.nodes[0].1.value(), Some("two"));

    s.act("grow", || items.set(4));
    let grown = update(&mut s);
    let roles: Vec<Role> = grown.nodes.iter().map(|(_, n)| n.role()).collect();
    assert_eq!(
        grown.nodes.len(),
        3,
        "the new row, its text and their parent: {roles:?}"
    );
    let parent = grown
        .nodes
        .iter()
        .find(|(_, n)| n.children().len() == 4)
        .expect("the parent");
    assert_eq!(parent.1.role(), Role::GenericContainer);

    s.act("shrink", || items.set(1));
    let shrunk = update(&mut s);
    assert_eq!(shrunk.nodes.len(), 1, "the parent alone removes three rows");
    assert_eq!(shrunk.nodes[0].1.children().len(), 1);

    s.pipeline_mut().access_reset();
    let again = update(&mut s);
    assert!(
        again.tree.is_some(),
        "a screen reader connecting again gets the whole tree"
    );
    assert_eq!(by_id(&again), by_id(&full(&mut s)));
}

struct Quiet;

#[derive(Default)]
struct Spoken(Vec<String>);

impl TreeChangeHandler for Spoken {
    fn node_added(&mut self, node: &NodeRef<'_>) {
        if node.live() != accesskit::Live::Off
            && let Some(label) = node.label()
        {
            self.0.push(label);
        }
    }
    fn node_updated(&mut self, _: &NodeRef<'_>, _: &NodeRef<'_>) {}
    fn node_removed(&mut self, _: &NodeRef<'_>) {}
    fn focus_moved(&mut self, _: Option<&NodeRef<'_>>, _: Option<&NodeRef<'_>>) {}
}

#[test]
fn announcement_from_disposed_scope_is_inert() {
    let mut p = crate::app::Pipeline::new(div, false);
    let scope = crate::reactive::Scope::new();
    let _h = p.read(|| {
        scope.run(|| {
            scope.dispose();
            announce("late", Live::Polite)
        })
    });
    assert!(
        !p.access_tree(1.0, "")
            .nodes
            .iter()
            .any(|(_, n)| n.label() == Some("late"))
    );
}

#[test]
fn announcement_callbacks_keep_burst_order_without_a_new_frame() {
    let mut p = crate::app::Pipeline::new(div, false);
    let mut tree = Tree::new(p.access_update(1.0, ""), true);
    let messages: Vec<_> = (0..8).map(|i| format!("message {i}")).collect();
    let _h = p.read(|| {
        messages
            .iter()
            .map(|m| announce(m.as_str(), Live::Polite))
            .collect::<Vec<_>>()
    });
    let mut spoken = Spoken::default();
    for _ in &messages {
        tree.update_and_process_changes(p.access_update(1.0, ""), &mut spoken);
    }
    assert_eq!(spoken.0, messages);
}

#[test]
fn announcement_late_label_preserves_published_speech() {
    let mut p = crate::app::Pipeline::new(div, false);
    p.access_update(1.0, "");
    let handle = p.read(|| announce("ready", Live::Assertive).label("First")).unwrap();
    p.access_update(1.0, "");
    let _handle = handle.label("Second");
    assert!(p.access_update(1.0, "").nodes.is_empty());
    assert!(
        p.access_tree(1.0, "")
            .nodes
            .iter()
            .any(|(_, n)| n.label() == Some("First ready"))
    );
}

#[test]
fn announcement_lifetime_and_window_isolation() {
    let mut a = crate::app::Pipeline::new(div, false);
    let mut b = crate::app::Pipeline::new(div, false);
    let scope = crate::reactive::Scope::new();
    let add = |p: &mut crate::app::Pipeline, message| {
        p.read(|| scope.run(|| announce(message, Live::Polite).label("Status")))
            .unwrap()
    };
    let first = add(&mut a, "first");
    let _second = add(&mut b, "second");
    let spoken = |p: &mut crate::app::Pipeline| {
        p.access_tree(1.0, "")
            .nodes
            .into_iter()
            .filter_map(|(id, n)| {
                n.label()
                    .filter(|s| s.starts_with("Status"))
                    .map(|s| (id, s.to_owned()))
            })
            .collect::<Vec<_>>()
    };
    let first_id = spoken(&mut a);
    assert_eq!(first_id.len(), 1);
    assert_eq!(first_id[0].1, "Status first");
    assert_eq!(spoken(&mut b), [(first_id[0].0, "Status second".to_owned())]);
    let _withdrawn = add(&mut a, "withdrawn before publication");
    scope.dispose();
    let _late = first.label("Status late");
    assert!(spoken(&mut a).is_empty() && spoken(&mut b).is_empty());
}

#[test]
fn announcement_generator_replays_order_drop_and_timeout() {
    for seed in crate::testing::seeds(5, &[]) {
        let mut rng = crate::testing::Rng::new(seed);
        // Exercise the same retained view edits as the access delta referee.
        let rows = Signal::new(1_usize);
        let mut s = Scenario::measuring(page(Signal::new(String::from("page")), rows), 200, 100, 1.0).unwrap();
        let mut other = crate::app::Pipeline::new(div, false);
        let mut other_tree = Tree::new(other.access_update(1.0, ""), true);
        let mut tree = Tree::new(update(&mut s), true);
        let mut handles = Vec::new();
        let mut model = Vec::new();
        let mut now = 0_u64;
        for step in 0..40 {
            let mut expected_speech = Vec::new();
            match rng.below(7) {
                0 if !handles.is_empty() => {
                    let i = rng.index(handles.len());
                    drop(handles.remove(i));
                    model.remove(i);
                }
                1 => {
                    now += 4;
                    s.at(Duration::from_secs(now));
                }
                2 => {
                    let scope = crate::reactive::Scope::new();
                    let _late = s.read(|| {
                        scope.run(|| {
                            scope.dispose();
                            announce("expired owner", Live::Polite)
                        })
                    });
                }
                3 => {
                    let count = rng.index(6);
                    s.act("edit retained rows", || rows.set(count));
                }
                4 => {
                    let _h = other.read(|| announce("other window", Live::Assertive));
                    let mut spoken = Spoken::default();
                    other_tree.update_and_process_changes(other.access_update(1.0, ""), &mut spoken);
                    assert_eq!(spoken.0, ["other window"]);
                }
                _ => {
                    let lane = rng.index(2);
                    for i in 0..=rng.index(4) {
                        let message = format!("item {step}.{i}");
                        let h = s
                            .read(|| announce(message.as_str(), [Live::Polite, Live::Assertive][lane]).label("Status"));
                        let labelled = format!("Status {message}");
                        expected_speech.push(labelled.clone());
                        handles.push(h);
                        model.push((lane, labelled, now + 7));
                    }
                }
            }
            let mut spoken = Spoken::default();
            tree.update_and_process_changes(update(&mut s), &mut spoken);
            for _ in expected_speech.iter().skip(1) {
                tree.update_and_process_changes(s.pipeline_mut().access_update(1.0, "page"), &mut spoken);
            }
            assert_eq!(spoken.0, expected_speech, "callbacks at seed {seed}, step {step}");
            let nodes = held(&tree);
            let roots = nodes[&WINDOW].children();
            for (lane, live) in [accesskit::Live::Polite, accesskit::Live::Assertive]
                .into_iter()
                .enumerate()
            {
                let region = &nodes[&roots[roots.len() - 2 + lane]];
                assert_eq!(region.live(), Some(live));
                let actual: Vec<_> = region.children().iter().map(|id| nodes[id].label().unwrap()).collect();
                let want: Vec<_> = model
                    .iter()
                    .filter(|(l, _, end)| *l == lane && *end > now)
                    .map(|(_, m, _)| m.as_str())
                    .collect();
                assert_eq!(actual, want, "seed {seed}, step {step}");
            }
            assert!(update(&mut s).nodes.is_empty());
        }
    }
}

#[test]
fn announcement_replay_preserves_ids_deltas_and_exact_deadlines() {
    let replay = || {
        let mut s = Scenario::measuring(div, 200, 100, 1.0).unwrap();
        let mut tree = Tree::new(update(&mut s), true);
        let mut ids = Vec::new();
        let mut handles = Vec::new();
        for ns in [0, 1] {
            s.at(ns);
            handles.push(s.pipeline_mut().read(|| announce("same", Live::Polite)).unwrap());
            let delta = update(&mut s);
            assert_eq!(delta.nodes.len(), 2, "one parent and one new child");
            let id = delta.nodes.iter().find(|(_, n)| n.label() == Some("same")).unwrap().0;
            assert!(!ids.contains(&id));
            ids.push(id);
            tree.update_and_process_changes(delta, &mut Quiet);
        }
        for (ns, remaining) in [(6_999_999_999_u64, 2), (7_000_000_000, 1), (7_000_000_001, 0)] {
            s.at(ns);
            let delta = update(&mut s);
            assert_eq!(delta.nodes.len(), usize::from(remaining < 2));
            tree.update_and_process_changes(delta, &mut Quiet);
            let nodes = held(&tree);
            assert_eq!(nodes.values().filter(|n| n.label() == Some("same")).count(), remaining);
        }
        ids
    };
    assert_eq!(replay(), replay());
}

#[test]
fn announcement_text_conversion_can_dispose_or_unwind_before_publication() {
    struct Dispose(crate::reactive::Scope);
    impl From<Dispose> for SharedString {
        fn from(value: Dispose) -> Self {
            value.0.dispose();
            "disposed".into()
        }
    }
    struct Fail;
    impl From<Fail> for SharedString {
        fn from(_: Fail) -> Self {
            panic!("user text conversion");
        }
    }
    let mut p = crate::app::Pipeline::new(div, false);
    let scope = crate::reactive::Scope::new();
    let _late = p.read(|| scope.run(|| announce(Dispose(scope), Live::Polite)));
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.read(|| announce(Fail, Live::Polite))));
    assert!(panic.is_err());
    let _ok = p.read(|| announce("survives", Live::Polite));
    let nodes = by_id(&p.access_tree(1.0, ""));
    assert_eq!(nodes.values().filter(|n| n.label() == Some("survives")).count(), 1);
    assert!(nodes.values().all(|n| n.label() != Some("disposed")));
}

#[cfg(debug_assertions)]
#[test]
fn announcement_during_handler_and_fork_costs_no_view_nodes() {
    use std::cell::RefCell;
    let saved = Rc::new(RefCell::new(None));
    let out = Rc::clone(&saved);
    let mut s = Scenario::measuring(
        move || {
            let out = Rc::clone(&out);
            div()
                .on_click(move |_| {
                    let before = crate::reactive::arena();
                    out.replace(Some(announce("clicked", Live::Assertive)));
                    assert_eq!(crate::reactive::arena(), before);
                })
                .child(text("Press"))
        },
        200,
        100,
        1.0,
    )
    .unwrap();
    update(&mut s);
    let count = s.last().walk().len();
    let chunks = s.footprint().chunks;
    s.click(2.0, 2.0);
    let _cold = crate::engine::in_cold_frame(|| s.pipeline_mut().read(|| announce("cold", Live::Polite)));
    let delta = update(&mut s);
    assert!(delta.nodes.iter().any(|(_, n)| n.label() == Some("clicked")));
    assert!(full(&mut s).nodes.iter().all(|(_, n)| n.label() != Some("cold")));
    assert_eq!(s.last().walk().len(), count);
    assert_eq!(s.footprint().chunks, chunks);
}

impl TreeChangeHandler for Quiet {
    fn node_added(&mut self, _: &NodeRef<'_>) {}
    fn node_updated(&mut self, _: &NodeRef<'_>, _: &NodeRef<'_>) {}
    fn focus_moved(&mut self, _: Option<&NodeRef<'_>>, _: Option<&NodeRef<'_>>) {}
    fn node_removed(&mut self, _: &NodeRef<'_>) {}
}

/// Every node of `tree` reachable from its root.
fn held(tree: &Tree) -> Map<NodeId, Node> {
    let state = tree.state();
    let mut out = Map::default();
    let mut stack = vec![NodeId(0)];
    while let Some(id) = stack.pop() {
        let node = state
            .node_by_tree_local_id(id, TreeId::ROOT)
            .expect("a child the tree holds");
        stack.extend(node.data().children().iter().copied());
        out.insert(id, node.data().clone());
    }
    out
}

#[test]
fn incremental_updates_keep_accesskits_contract_and_equal_the_whole_tree() {
    let label = Signal::labeled("label", "one".to_owned());
    let items = Signal::labeled("items", 3_usize);
    let field = TextField::new("type here");
    let f = field;
    let page = page(label, items);
    let mut s = Scenario::measuring(
        move || {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(page())
                .child(text_input(&f).width(200.0))
                .into_element()
        },
        300,
        300,
        1.0,
    )
    .unwrap();
    let mut tree = Tree::new(update(&mut s), true);
    let steps: Vec<Box<dyn Fn()>> = vec![
        Box::new(move || label.set("two".to_owned())),
        Box::new(move || items.set(6)),
        Box::new(move || items.set(2)),
        Box::new(move || field.focus.focus()),
        Box::new(move || field.set_text("typed\nover two lines")),
        Box::new(move || items.set(0)),
        Box::new(move || label.set("three".to_owned())),
    ];
    for (k, step) in steps.iter().enumerate() {
        s.act(format!("step {k}"), step);
        let u = update(&mut s);
        let focus = u.focus;
        tree.update_and_process_changes(u, &mut Quiet);
        let whole = full(&mut s);
        assert_eq!(focus, whole.focus, "step {k}: focus is in every update");
        assert_eq!(held(&tree), by_id(&whole), "step {k}: the tree held is the whole tree");
    }
}

// ── A2: text runs ────────────────────────────────────────────────────────────

fn field_scenario(field: &TextField, multiline: bool) -> Scenario {
    let f = *field;
    let mut s = Scenario::measuring(
        move || {
            let input = text_input(&f).width(240.0);
            let input = if multiline {
                input.multiline().height(80.0)
            } else {
                input
            };
            div().child(input).into_element()
        },
        300,
        200,
        1.0,
    )
    .unwrap();
    s.settle().unwrap();
    s
}

/// The input node of `u` and its runs.
fn input_and_runs(u: &TreeUpdate, role: Role) -> ((NodeId, Node), Vec<(NodeId, Node)>) {
    let nodes = by_id(u);
    let (id, input) = u
        .nodes
        .iter()
        .find(|(_, n)| n.role() == role)
        .cloned()
        .expect("the input");
    let runs = input
        .children()
        .iter()
        .map(|c| (*c, nodes.get(c).cloned().expect("a run sent with its field")))
        .collect();
    ((id, input), runs)
}

#[test]
fn a_text_field_exposes_its_characters_words_and_caret_as_runs() {
    let field = TextField::new("hello world");
    let mut s = field_scenario(&field, false);
    s.act("focus", || field.focus.focus());
    let u = update(&mut s);
    let ((input_id, input), runs) = input_and_runs(&u, Role::TextInput);
    assert_eq!(runs.len(), 1);
    let (run_id, run) = &runs[0];
    assert_eq!(run.role(), Role::TextRun);
    assert_eq!(run.value(), Some("hello world"));
    assert_eq!(run.character_lengths(), &[1_u8; 11]);
    assert_eq!(run.word_starts(), &[0, 6]);
    let positions = run.character_positions().unwrap();
    assert_eq!(positions.len(), 11);
    assert!(positions.windows(2).all(|w| w[0] < w[1]), "{positions:?}");
    assert!(run.character_widths().unwrap().iter().all(|w| *w > 0.0));
    let b = run.bounds().unwrap();
    let ib = input.bounds().unwrap();
    assert!(
        b.x0 >= ib.x0 && b.x1 <= ib.x1 && b.y0 >= ib.y0 && b.y1 <= ib.y1,
        "{b:?} in {ib:?}"
    );
    let caret = TextPosition {
        node: *run_id,
        character_index: 11,
    };
    assert_eq!(
        input.text_selection(),
        Some(&TextSelection {
            anchor: caret,
            focus: caret
        }),
        "the caret after the last character"
    );
    assert!(input.supports_action(Action::SetTextSelection));
    assert_eq!(u.focus, input_id);

    // A screen reader selects "hello": the field's selection, and only the
    // field is sent again (its run did not change).
    let at = |character_index| TextPosition {
        node: *run_id,
        character_index,
    };
    let out = s.send(Input::Act(ActionRequest {
        action: Action::SetTextSelection,
        target_tree: TreeId::ROOT,
        target_node: input_id,
        data: Some(ActionData::SetTextSelection(TextSelection {
            anchor: at(0),
            focus: at(5),
        })),
    }));
    assert!(out.handled_by.is_some());
    let e = field.edit.get_untracked();
    assert_eq!((e.anchor, e.caret), (0, 5));
    let selected = update(&mut s);
    assert_eq!(selected.nodes.len(), 1, "{:?}", selected.nodes);
    assert_eq!(
        selected.nodes[0].1.text_selection(),
        Some(&TextSelection {
            anchor: at(0),
            focus: at(5)
        })
    );

    // Typing changes the field and its run, nothing else.
    s.type_text("!");
    let typed = update(&mut s);
    assert_eq!(typed.nodes.len(), 2, "{:?}", typed.nodes);
    assert!(typed.nodes.iter().any(|(_, n)| n.value() == Some("! world")));
}

#[test]
fn a_multiline_field_has_a_run_per_line_and_its_break_ends_the_first() {
    let field = TextField::new("ab\ncd");
    field.edit.update(|e| {
        e.caret = 3;
        e.anchor = 3;
    });
    let mut s = field_scenario(&field, true);
    let u = update(&mut s);
    let ((_, input), runs) = input_and_runs(&u, Role::MultilineTextInput);
    let values: Vec<_> = runs.iter().map(|(_, n)| n.value().unwrap().to_owned()).collect();
    assert_eq!(values, ["ab\n", "cd"]);
    assert_eq!(runs[0].1.character_lengths(), &[1, 1, 1]);
    assert!(runs[1].1.bounds().unwrap().y0 > runs[0].1.bounds().unwrap().y0);
    let sel = input.text_selection().unwrap();
    assert_eq!(
        sel.focus,
        TextPosition {
            node: runs[1].0,
            character_index: 0
        },
        "the caret at the start of the second line"
    );
    assert_ne!(runs[0].0, runs[1].0);
}

#[test]
fn an_empty_field_has_one_empty_run_for_the_caret() {
    let field = TextField::new("");
    let mut s = field_scenario(&field, false);
    let u = update(&mut s);
    let ((_, input), runs) = input_and_runs(&u, Role::TextInput);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].1.value(), Some(""));
    assert_eq!(input.text_selection().unwrap().focus.character_index, 0);
}

// ── A3: virtual lists ────────────────────────────────────────────────────────

const ROWS: u64 = 1000;

fn list_scenario(state: &ListState, rows: impl Fn(u64) -> Element + 'static, table: bool) -> Scenario {
    let st = *state;
    let rows = Rc::new(rows);
    let mut s = Scenario::measuring(
        move || {
            let r = Rc::clone(&rows);
            let list = crate::list::virtual_each(&st, || ROWS, |i| i, move |row| r(row.key())).height(200.0);
            let list = if table { list.role(Role::Table) } else { list };
            div().width(300.0).child(list).into_element()
        },
        300,
        300,
        1.0,
    )
    .unwrap();
    s.settle().unwrap();
    s
}

#[test]
fn a_virtual_list_says_how_many_rows_it_has_and_where_each_is() {
    let state = ListState::new(24.0);
    let mut s = list_scenario(
        &state,
        |i| div().height(24.0).child(text(format!("row {i}"))).into_element(),
        false,
    );
    let u = full(&mut s);
    let list = u.nodes.iter().find(|(_, n)| n.role() == Role::List).expect("the list");
    assert_eq!(list.1.row_count(), Some(usize::try_from(ROWS).unwrap()));
    let items: Vec<&Node> = u
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == Role::ListItem)
        .map(|(_, n)| n)
        .collect();
    assert!(!items.is_empty() && items.len() < 100, "{} rows built", items.len());
    for item in &items {
        assert_eq!(item.size_of_set(), Some(usize::try_from(ROWS).unwrap()));
        let at = item.position_in_set().unwrap();
        assert_eq!(item.row_index(), Some(at));
    }
    assert_eq!(items[0].position_in_set(), Some(0));
}

#[test]
fn a_row_that_names_its_role_carries_its_index_itself() {
    let state = ListState::new(24.0);
    let mut s = list_scenario(
        &state,
        |i| {
            div()
                .role(Role::Row)
                .height(24.0)
                .child(text(format!("row {i}")))
                .into_element()
        },
        true,
    );
    let u = full(&mut s);
    assert!(u.nodes.iter().all(|(_, n)| n.role() != Role::ListItem));
    let rows: Vec<&Node> = u
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == Role::Row)
        .map(|(_, n)| n)
        .collect();
    assert!(!rows.is_empty());
    assert_eq!(rows[2].row_index(), Some(2));
    assert_eq!(rows[2].position_in_set(), Some(2));
    assert_eq!(rows[2].size_of_set(), Some(usize::try_from(ROWS).unwrap()));
    let table = u.nodes.iter().find(|(_, n)| n.role() == Role::Table).unwrap();
    assert_eq!(table.1.row_count(), Some(usize::try_from(ROWS).unwrap()));
}

#[test]
fn virtual_rows_with_a_semantic_component_root_are_announced_once() {
    let state = ListState::new(24.0);
    let branch = crate::Signal::new(false);
    let mut s = list_scenario(
        &state,
        move |index| {
            crate::component::dynamic_view(
                move || branch.get(),
                move |second| {
                    div()
                        .role(Role::Row)
                        .height(24.0)
                        .child(text(format!("{index}:{second}")))
                },
            )
            .into_element()
        },
        true,
    );
    for flipped in [false, true] {
        branch.set(flipped);
        s.settle().expect("frame");
        let tree = full(&mut s);
        // In tree order: `TreeUpdate::nodes` has no order of its own (it
        // follows frame slots, which a rebuilt row takes in any order).
        fn rows_under(nodes: &Map<NodeId, Node>, id: NodeId, out: &mut Vec<Node>) {
            let Some(node) = nodes.get(&id) else { return };
            if node.role() == Role::Row {
                out.push(node.clone());
            }
            for &child in node.children() {
                rows_under(nodes, child, out);
            }
        }
        let nodes = by_id(&tree);
        let (table, _) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.role() == Role::Table)
            .expect("the table");
        let mut rows = Vec::new();
        rows_under(&nodes, *table, &mut rows);
        assert!(!rows.is_empty());
        assert_eq!(
            rows.len(),
            tree.nodes.iter().filter(|(_, n)| n.role() == Role::Row).count(),
            "every row is in the table"
        );
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row.row_index(), Some(i), "one row per item");
            assert_eq!(row.size_of_set(), usize::try_from(ROWS).ok());
        }
    }
}

#[test]
fn a_second_outermost_item_moves_the_semantic_slot_back_to_its_wrapper() {
    for seed in crate::testing::seeds(5, &[]) {
        let mut rng = crate::testing::Rng::new(seed);
        let roles = [Role::ListBoxOption, Role::Tab, Role::TreeItem];
        let nested_role = roles[rng.index(roles.len())];
        let depth = rng.below(4);
        let extra = Signal::new(true);
        let state = ListState::new(24.0);
        let mut s = list_scenario(
            &state,
            move |i| {
                if i != 0 {
                    return div().height(24.0).into_element();
                }
                crate::component(move || {
                    div()
                        .height(24.0)
                        .child(div().role(Role::Row).aria_label("first").aria_selected(true).child(
                            (0..depth).fold(div().role(nested_role).aria_label("nested"), |child, _| {
                                div().child(child)
                            }),
                        ))
                        .child(crate::component::show(
                            move || extra.get(),
                            || div().role(Role::Tab).aria_label("second"),
                        ))
                })
                .named("MultiRow")
                .into_element()
            },
            true,
        );
        for doubled in [true, false, true, false] {
            s.act("change row structure", || extra.set(doubled));
            s.settle().expect("settled");
            let faults: Vec<_> = s.last().row_role_faults().collect();
            assert_eq!(faults.len(), usize::from(doubled));
            if let Some(fault) = faults.first() {
                assert_eq!(fault.component, "MultiRow");
                assert!(fault.site.file().ends_with("access/tests.rs"));
                assert!(fault.site.line() > 0);
            }
            let u = full(&mut s);
            let labelled = |label| u.nodes.iter().find(|(_, n)| n.label() == Some(label)).map(|(_, n)| n);
            let first = labelled("first").expect("first");
            assert_eq!(
                labelled("nested").expect("nested").role(),
                if doubled { Role::GenericContainer } else { nested_role },
                "seed {seed}"
            );
            let (_, slot) = u
                .nodes
                .iter()
                .find(|(_, n)| n.position_in_set() == Some(0))
                .expect("slot");
            assert_eq!(slot.size_of_set(), usize::try_from(ROWS).ok());
            if doubled {
                assert_eq!(first.role(), Role::GenericContainer);
                assert_eq!(labelled("second").expect("second").role(), Role::GenericContainer);
                assert_eq!(slot.role(), Role::Row);
            } else {
                assert_eq!(first.position_in_set(), Some(0));
                assert_eq!(first.is_selected(), Some(true));
                assert!(labelled("second").is_none());
            }
        }
    }
}

#[derive(Clone, Copy)]
struct GroupedRows {
    mismatch: bool,
}

impl crate::list::ListRows for GroupedRows {
    fn row_count(&self) -> u64 {
        5
    }
    fn item_count(&self) -> usize {
        3
    }
    fn item_position(&self, index: usize) -> Option<usize> {
        match index {
            0 if self.mismatch => Some(1),
            1 if !self.mismatch => Some(1),
            3 => Some(2),
            4 => Some(3),
            _ => None,
        }
    }
}

fn grouped_list(mismatch: bool, decoration: Role, item: Role) -> Scenario {
    let state = ListState::new(24.0);
    let mut s = Scenario::measuring(
        move || {
            crate::list::virtual_each(
                &state,
                GroupedRows { mismatch },
                |i| i,
                move |row| {
                    let role = match row.key() {
                        0 => decoration,
                        2 => Role::Splitter,
                        _ => item,
                    };
                    crate::component(move || div().height(24.0).role(role).child(text(format!("row {}", row.key()))))
                },
            )
            .role(Role::ListBox)
            .height(200.0)
        },
        300,
        300,
        1.0,
    )
    .unwrap();
    s.settle().unwrap();
    s
}

#[test]
fn a_heading_and_separator_are_outside_the_virtual_item_set() {
    let mut s = grouped_list(false, Role::Heading, Role::ListBoxOption);
    let tree = full(&mut s);
    let items: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == Role::ListBoxOption)
        .map(|(_, n)| (n.position_in_set(), n.size_of_set()))
        .collect();
    assert_eq!(items, [(Some(0), Some(3)), (Some(1), Some(3)), (Some(2), Some(3))]);
    for role in [Role::Heading, Role::Splitter] {
        let (_, n) = tree.nodes.iter().find(|(_, n)| n.role() == role).unwrap();
        assert_eq!((n.position_in_set(), n.size_of_set()), (None, None));
    }
    assert_eq!(s.last().row_role_faults().count(), 0);
}

#[test]
fn generated_explicit_non_item_roles_are_decorative() {
    let decors = [Role::Note, Role::Button, Role::Group, Role::Heading];
    let items = [Role::ListBoxOption, Role::TreeItem, Role::Tab];
    for seed in crate::testing::seeds(8, &[]) {
        let mut rng = crate::testing::Rng::new(seed);
        let decor = if seed == 0 {
            Role::Note
        } else {
            decors[rng.index(decors.len())]
        };
        let item = items[rng.index(items.len())];
        let mut s = grouped_list(false, decor, item);
        assert_eq!(s.last().row_role_faults().count(), 0, "{decor:?}, seed {seed}");
        let u = full(&mut s);
        assert!(
            u.nodes
                .iter()
                .any(|(_, n)| n.role() == decor && n.position_in_set().is_none())
        );
        // The set's size is on its listbox (D278) and on each of its 3 items.
        let sized: Vec<Role> = u
            .nodes
            .iter()
            .filter(|(_, n)| n.size_of_set() == Some(3))
            .map(|(_, n)| n.role())
            .collect();
        assert_eq!(sized.len(), 4, "{sized:?}");
        assert_eq!(sized.iter().filter(|r| **r == Role::ListBox).count(), 1, "{sized:?}");
        assert_eq!(sized.iter().filter(|r| **r == item).count(), 3, "{sized:?}");
    }
}

#[test]
fn both_kinds_of_disagreement_between_virtual_roles_and_item_positions_name_the_list() {
    let s = grouped_list(true, Role::Heading, Role::ListBoxOption);
    let faults: Vec<_> = s.last().row_role_faults().collect();
    assert_eq!(faults.len(), 2);
    assert!(
        faults
            .iter()
            .all(|fault| fault.site.file().ends_with("access/tests.rs") && fault.list.contains("grouped_list"))
    );
    assert!(faults.iter().any(|fault| fault.reason == "item-row-without-position"));
    assert!(
        faults
            .iter()
            .any(|fault| fault.reason == "decorative-row-with-position")
    );
}

/// A retained decorative row and its neighbours keep their ranks across an offset-only scroll.
#[test]
fn scrolling_a_grouped_window_does_not_read_item_positions_again() {
    #[derive(Clone)]
    struct Alternating {
        reads: Rc<Cell<usize>>,
    }
    impl crate::list::ListRows for Alternating {
        fn row_count(&self) -> u64 {
            1_000_000
        }
        fn item_count(&self) -> usize {
            500_000
        }
        fn item_position(&self, index: usize) -> Option<usize> {
            if !crate::engine::forking() {
                self.reads.set(self.reads.get().saturating_add(1));
            }
            (!index.is_multiple_of(2)).then(|| index / 2 + 1)
        }
    }
    let state = ListState::new(24.0);
    let reads = Rc::new(Cell::new(0));
    let model = Alternating {
        reads: Rc::clone(&reads),
    };
    let mut s = Scenario::measuring(
        move || {
            crate::list::virtual_each(
                &state,
                model,
                |i| i,
                |row| {
                    let role = if row.key().is_multiple_of(2) {
                        Role::Heading
                    } else {
                        Role::ListBoxOption
                    };
                    div().role(role).height(24.0)
                },
            )
            .role(Role::ListBox)
            .height(200.0)
        },
        300,
        300,
        1.0,
    )
    .unwrap();
    s.settle().unwrap();
    assert!(reads.replace(0) > 0);
    s.take_reports();
    s.act("scroll within the heading", || {
        state.scroll_to(crate::list::Anchor {
            row: 0,
            key: Some(0),
            offset: 2.0,
        })
    });
    s.settle().unwrap();
    assert_eq!(state.anchor().offset, 2.0);
    assert_eq!(reads.get(), 0);
    assert_eq!(
        s.take_reports().iter().map(|f| f.visits.row_role_checks).sum::<u64>(),
        0
    );
}

#[test]
fn scrolling_inside_the_same_virtual_window_checks_no_row_roles() {
    let state = ListState::new(24.0);
    let mut s = list_scenario(
        &state,
        |_| div().role(Role::ListItem).height(24.0).into_element(),
        false,
    );
    let before = state.anchor().offset;
    s.take_reports();
    s.act("scroll within row zero", || {
        state.scroll_to(crate::list::Anchor {
            row: 0,
            key: Some(0),
            offset: 2.0,
        })
    });
    s.settle().expect("scroll frame");
    assert_ne!(before, state.anchor().offset, "scroll actually moved");
    let frames = s.take_reports();
    assert!(!frames.is_empty());
    assert_eq!(frames.iter().map(|f| f.visits.row_role_checks).sum::<u64>(), 0);
}

#[test]
fn the_focused_and_the_active_rows_stay_when_scrolled_out_of_view() {
    let state = ListState::new(24.0);
    let mut s = list_scenario(
        &state,
        |i| {
            div()
                .focusable()
                .height(24.0)
                .child(text(format!("row {i}")))
                .into_element()
        },
        false,
    );
    let (x, y) = s.locate("row 3").unwrap();
    s.click(x, y);
    s.settle().unwrap();
    assert_eq!(state.focused_row(), Some(3));
    let focused_id = full(&mut s).focus;
    assert_ne!(focused_id, NodeId(0));

    s.act("far", || {
        state.scroll_to_row(500);
        state.set_active(Some(800));
    });
    s.settle().unwrap();
    s.settle().unwrap();
    assert_eq!(state.pinned(), [3, 800], "focus and the active row stay built");
    let u = full(&mut s);
    assert_eq!(u.focus, focused_id, "focus is still on the row");
    let tree = Tree::new(u.clone(), true);
    let mut pending = vec![tree.state().root()];
    let mut positions = Vec::new();
    while let Some(node) = pending.pop() {
        if node.role() == Role::ListItem {
            positions.extend(node.position_in_set());
        }
        pending.extend(node.children().rev());
    }
    assert!(positions.contains(&3) && positions.contains(&800), "{positions:?}");
    assert_eq!(
        positions.first(),
        Some(&3),
        "a pinned row above is read before the window"
    );
    assert_eq!(positions.last(), Some(&800), "one below, after it");
    let top = s.locate("row 500").unwrap();
    assert!(top.1 > 0.0, "the window shows row 500");
    assert!(s.locate("row 3").unwrap().1 < 0.0, "the pinned row is not shown");

    // A screen reader asks for the focused row: the list brings it back.
    let row3 = u
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::ListItem && n.position_in_set() == Some(3))
        .map(|(id, _)| *id)
        .unwrap();
    let out = s.send(Input::Act(ActionRequest {
        action: Action::ScrollIntoView,
        target_tree: TreeId::ROOT,
        target_node: row3,
        data: None,
    }));
    assert!(out.handled_by.is_some());
    s.act("no active row", || state.set_active(None));
    s.settle().unwrap();
    s.settle().unwrap();
    assert!(state.pinned().is_empty(), "{:?}", state.pinned());
    assert!(s.locate("row 3").unwrap().1 >= 0.0, "row 3 is in view again");
}

#[test]
fn a_scroll_sends_the_container_alone() {
    let mut s = Scenario::measuring(
        || {
            div()
                .child(
                    div()
                        .width(200.0)
                        .height(100.0)
                        .overflow_y(Overflow::Scroll)
                        .overflow_x(Overflow::Hidden)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .children((0..20).map(|i| div().height(30.0).on_click(|_| {}).child(text(format!("row {i}"))))),
                )
                .into_element()
        },
        300,
        300,
        1.0,
    )
    .unwrap();
    let mut tree = Tree::new(update(&mut s), true);
    s.hover(50.0, 50.0);
    s.wheel(45.0);
    let u = update(&mut s);
    assert_eq!(u.nodes.len(), 1, "{:?}", u.nodes);
    let t = u.nodes[0].1.transform().expect("the container moves its content");
    assert_eq!(t.as_coeffs()[5], -45.0);
    tree.update_and_process_changes(u, &mut Quiet);
    assert_eq!(held(&tree), by_id(&full(&mut s)));
}

#[test]
fn what_an_unavailable_node_holds_is_read_as_disabled_and_keeps_its_focus_and_clicks() {
    let off = Signal::labeled("unavailable", false);
    let mut s = Scenario::measuring(
        move || {
            div()
                .role(Role::Group)
                .aria_label("Group")
                .unavailable(off)
                .child(
                    div()
                        .role(Role::Button)
                        .aria_label("Inner")
                        .focusable()
                        .on_click(|_| {})
                        .child(div().role(Role::Image).aria_label("Glyph")),
                )
                .into_element()
        },
        200,
        100,
        1.0,
    )
    .unwrap();
    s.check_cold(true);
    let find = |u: &TreeUpdate, role: Role| {
        u.nodes
            .iter()
            .find(|(_, n)| n.role() == role)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| panic!("a {role:?} node in {:?}", u.nodes))
    };
    let first = update(&mut s);
    assert!(!find(&first, Role::Group).is_disabled());
    assert!(!find(&first, Role::Button).is_disabled());

    s.act("unavailable", || off.set(true));
    let now = update(&mut s);
    let (group, button, glyph) = (
        find(&now, Role::Group),
        find(&now, Role::Button),
        find(&now, Role::Image),
    );
    assert!(group.is_disabled(), "the unavailable node is read as disabled");
    assert!(
        button.is_disabled(),
        "and what it holds, as Chrome reads aria-disabled's descendants"
    );
    assert!(glyph.is_disabled(), "all the way down");
    assert!(button.supports_action(Action::Focus), "it keeps its focus");
    assert!(button.supports_action(Action::Click), "and its own click");
    let whole = by_id(&full(&mut s));
    for (id, n) in &now.nodes {
        assert_eq!(whole.get(id), Some(n), "the update equals the tree read whole");
    }

    s.act("available", || off.set(false));
    let back = update(&mut s);
    assert!(!find(&back, Role::Button).is_disabled(), "available again, it is not");
    assert!(!find(&back, Role::Image).is_disabled());
}

#[test]
fn a_word_back_from_the_end_of_a_full_run_is_its_last_word() {
    // 256 characters on one line: AccessKit counts a run's positions in a
    // `u8`, so a run holds at most 255, its end (255) still one. From the
    // text's end a screen reader's word back is "bc", at 254.
    let content = format!("{}bc", "a ".repeat(127));
    let field = TextField::new(content.as_str());
    let f = field;
    let mut s = Scenario::measuring(
        move || div().child(text_input(&f).width(4000.0)).into_element(),
        4100,
        100,
        1.0,
    )
    .unwrap();
    s.settle().unwrap();
    let u = full(&mut s);
    let ((input_id, _), runs) = input_and_runs(&u, Role::TextInput);
    for (_, r) in &runs {
        assert!(
            r.character_lengths().len() <= 255,
            "a run of {}",
            r.character_lengths().len()
        );
    }
    let tree = Tree::new(u, true);
    let state = tree.state();
    let node = state.node_by_tree_local_id(input_id, TreeId::ROOT).unwrap();
    let back = node.document_end().backward_to_word_start();
    assert_eq!(back.to_global_usv_index(), 254, "the last word's start");
}

#[test]
fn a_clamped_fields_runs_keep_its_lines_and_agree_with_its_hits() {
    // A multiline field clamped to two lines, not being edited: its runs
    // are linked line by line, two lines in all (what the clamp hides is
    // read on the second, zero wide at the ellipsis), and a point over the
    // ellipsis is the text's end for a screen reader as for the pointer.
    let field = TextField::new("one two three four five six seven eight nine ten eleven twelve");
    let f = field;
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(text_input(&f).width(120.0).multiline().height(80.0).line_clamp(2))
                .into_element()
        },
        300,
        200,
        1.0,
    )
    .unwrap();
    s.settle().unwrap();
    let u = full(&mut s);
    let ((input_id, _), runs) = input_and_runs(&u, Role::MultilineTextInput);
    let starts = runs.iter().filter(|(_, n)| n.previous_on_line().is_none()).count();
    assert_eq!(starts, 2, "two lines: {runs:?}");
    for (i, (id, n)) in runs.iter().enumerate() {
        if let Some(before) = n.previous_on_line() {
            assert_eq!(before, runs[i - 1].0);
            assert_eq!(runs[i - 1].1.next_on_line(), Some(*id));
        }
    }
    // The hidden text's runs sit at the ellipsis's start.
    let last = runs.last().unwrap().1.bounds().unwrap();
    let (x, y) = (last.x0 + 2.0, (last.y0 + last.y1) / 2.0);
    let tree = Tree::new(u, true);
    let state = tree.state();
    let node = state.node_by_tree_local_id(input_id, TreeId::ROOT).unwrap();
    assert!(
        node.text_position_at_point(accesskit::Point::new(x, y))
            .is_document_end()
    );
    let frame = s.pipeline().frame();
    let n = frame
        .walk()
        .find(|n| matches!(n.content, Content::Input { .. }))
        .unwrap();
    let Content::Input {
        edit,
        text: t,
        multiline,
        ..
    } = &n.content
    else {
        unreachable!()
    };
    let mut ts = TextSystem::new();
    let it = crate::layout::input_text(
        &mut ts,
        &edit.text,
        t,
        n.content_box(OUTSIDE),
        *multiline,
        false,
        n.scroll(OUTSIDE).map_or((0.0, 0.0), |s| s.applied),
    );
    let at = ts.hit(
        &edit.text,
        &it.t,
        it.width,
        crate::convert::f64_to_f32(x) - it.origin.0,
        crate::convert::f64_to_f32(y) - it.origin.1,
    );
    assert_eq!(at, edit.text.len(), "the pointer finds the end there too");
}

#[test]
fn a_point_over_a_clamped_fields_ellipsis_is_its_end_in_either_direction() {
    // A field clamped to one line, not being edited, right to left (its
    // ellipsis left of its first run) and left to right: a screen reader's
    // point over the ellipsis is the text's end, as the pointer's hit is.
    for (content, direction) in [
        (
            "\u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{5e2}\u{5d5}\u{5dc}\u{5dd} \u{5d6}\u{5d4} \u{5d8}\u{5e7}\u{5e1}\u{5d8} \u{5d0}\u{5e8}\u{5d5}\u{5da} \u{5de}\u{5d0}\u{5d5}\u{5d3}",
            Direction::Rtl,
        ),
        ("one two three four five six seven eight", Direction::Ltr),
    ] {
        let field = TextField::new(content);
        let f = field;
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(
                        text_input(&f)
                            .width(120.0)
                            .multiline()
                            .height(80.0)
                            .line_clamp(1)
                            .direction(direction),
                    )
                    .into_element()
            },
            300,
            200,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        let frame = s.pipeline().frame();
        let n = frame
            .walk()
            .find(|n| matches!(n.content, Content::Input { .. }))
            .unwrap()
            .clone();
        let Content::Input {
            edit,
            text: t,
            multiline,
            ..
        } = &n.content
        else {
            unreachable!()
        };
        let mut ts = TextSystem::new();
        let it = crate::layout::input_text(
            &mut ts,
            &edit.text,
            t,
            n.content_box(OUTSIDE),
            *multiline,
            false,
            n.scroll(OUTSIDE).map_or((0.0, 0.0), |s| s.applied),
        );
        // The kept text ends by the ellipsis, which is on its end side.
        let edge = ts.caret(&edit.text, &it.t, it.width, edit.text.len());
        let x = if direction == Direction::Rtl {
            edge.x - 3.0
        } else {
            edge.x + 3.0
        };
        let y = edge.y + edge.height / 2.0;
        assert_eq!(
            ts.hit(&edit.text, &it.t, it.width, x, y),
            edit.text.len(),
            "{direction:?}: the pointer finds the end"
        );
        let u = full(&mut s);
        let ((input_id, _), _) = input_and_runs(&u, Role::MultilineTextInput);
        let tree = Tree::new(u, true);
        let state = tree.state();
        let node = state.node_by_tree_local_id(input_id, TreeId::ROOT).unwrap();
        let point = accesskit::Point::new(f64::from(x + it.origin.0), f64::from(y + it.origin.1));
        assert!(
            node.text_position_at_point(point).is_document_end(),
            "{direction:?}: a screen reader finds the end"
        );
    }
}

#[test]
fn a_point_over_a_truncated_fields_ellipsis_is_its_end_in_either_direction() {
    // A field truncated, not being edited: its one line is one word, one
    // run of one direction, which the cut splits into what shows and what
    // is hidden (read at the ellipsis, right to left as left to right): a
    // screen reader's point over the ellipsis is the text's end, as the
    // pointer's hit is.
    for (content, direction) in [
        (
            "\u{5e9}\u{5dc}\u{5d5}\u{5dd}\u{5e2}\u{5d5}\u{5dc}\u{5dd}\u{5d6}\u{5d4}\u{5d8}\u{5e7}\u{5e1}\u{5d8}\u{5d0}\u{5e8}\u{5d5}\u{5da}\u{5de}\u{5d0}\u{5d5}\u{5d3}\u{5e9}\u{5dc}\u{5d5}\u{5dd}",
            Direction::Rtl,
        ),
        ("onetwothreefourfivesixseveneightnine", Direction::Ltr),
    ] {
        let field = TextField::new(content);
        let f = field;
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(
                        text_input(&f)
                            .width(120.0)
                            .multiline()
                            .height(80.0)
                            .truncate(true)
                            .direction(direction),
                    )
                    .into_element()
            },
            300,
            200,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        let frame = s.pipeline().frame();
        let n = frame
            .walk()
            .find(|n| matches!(n.content, Content::Input { .. }))
            .unwrap()
            .clone();
        let Content::Input {
            edit,
            text: t,
            multiline,
            ..
        } = &n.content
        else {
            unreachable!()
        };
        let mut ts = TextSystem::new();
        let it = crate::layout::input_text(
            &mut ts,
            &edit.text,
            t,
            n.content_box(OUTSIDE),
            *multiline,
            false,
            n.scroll(OUTSIDE).map_or((0.0, 0.0), |s| s.applied),
        );
        // The kept text ends by the ellipsis, which is on its end side.
        let edge = ts.caret(&edit.text, &it.t, it.width, edit.text.len());
        let x = if direction == Direction::Rtl {
            edge.x - 3.0
        } else {
            edge.x + 3.0
        };
        let y = edge.y + edge.height / 2.0;
        assert_eq!(
            ts.hit(&edit.text, &it.t, it.width, x, y),
            edit.text.len(),
            "{direction:?}: the pointer finds the end"
        );
        let u = full(&mut s);
        let ((input_id, _), _) = input_and_runs(&u, Role::MultilineTextInput);
        let tree = Tree::new(u, true);
        let state = tree.state();
        let node = state.node_by_tree_local_id(input_id, TreeId::ROOT).unwrap();
        let point = accesskit::Point::new(f64::from(x + it.origin.0), f64::from(y + it.origin.1));
        assert!(
            node.text_position_at_point(point).is_document_end(),
            "{direction:?}: a screen reader finds the end"
        );
    }
}

#[test]
fn an_arrow_in_a_ten_thousand_line_textarea_builds_no_runs() {
    // The caret moves over the runs sent: the field is sent again with its
    // selection, and none of its runs is built again, its text unchanged.
    use crate::events::{Modifiers, NamedKey};
    let doc: String = (0..10_000).map(|n| format!("line {n}\n")).collect();
    let field = TextField::new(doc);
    let mut s = field_scenario(&field, true);
    s.act("focus", || field.focus.focus());
    field.edit.update(|e| e.place(0, false));
    let first = update(&mut s);
    let built = s.pipeline().access_stats().runs_built;
    assert!(built >= 10_000, "its runs built once: {built}");
    let ((_, input), runs) = input_and_runs(&first, Role::MultilineTextInput);
    assert_eq!(input.text_selection().unwrap().focus.node, runs[0].0);
    s.press(NamedKey::ArrowDown, Modifiers::default());
    let moved = update(&mut s);
    assert_eq!(s.pipeline().access_stats().runs_built, 0, "an arrow built runs");
    let (_, input) = moved
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::MultilineTextInput)
        .expect("the field sent again");
    assert_eq!(
        input.text_selection().unwrap().focus,
        TextPosition {
            node: runs[1].0,
            character_index: 0
        },
        "its caret on the second line, over the runs sent"
    );
    assert!(
        moved.nodes.iter().all(|(_, n)| n.role() != Role::TextRun),
        "no run sent again"
    );
}

#[test]
fn a_scrolled_textarea_keeps_its_runs_and_a_point_finds_the_line_shown_there() {
    // Its runs are in its content's space, as laid out unscrolled; the
    // node's transform carries the scroll. Scrolled by the wheel, it is
    // sent again alone, no run built or moved, and a point a screen reader
    // asks about finds the line the pointer finds there.
    let doc: String = (0..200).map(|n| format!("line {n}\n")).collect();
    let field = TextField::new(doc.clone());
    let mut s = field_scenario(&field, true);
    let _ = update(&mut s);
    let (_, before) = input_and_runs(&full(&mut s), Role::MultilineTextInput);
    s.hover(40.0, 40.0);
    s.settle().unwrap();
    s.wheel(20.0);
    let scrolled = update(&mut s);
    let frame = s.pipeline().frame();
    let n = frame
        .walk()
        .find(|n| matches!(n.content, Content::Input { .. }))
        .unwrap()
        .clone();
    let sc = n.scroll(OUTSIDE).expect("it scrolls");
    assert!(sc.offset.1 > 0.0, "scrolled: {:?}", sc.offset);
    let offset = sc.applied;
    assert_eq!(s.pipeline().access_stats().runs_built, 0, "a scroll built runs");
    assert!(
        scrolled.nodes.iter().all(|(_, n)| n.role() != Role::TextRun),
        "a run sent again"
    );
    let after = full(&mut s);
    let ((input_id, _), runs) = input_and_runs(&after, Role::MultilineTextInput);
    let bounds = |r: &[(NodeId, Node)]| r.iter().map(|(_, n)| n.bounds()).collect::<Vec<_>>();
    assert_eq!(bounds(&runs), bounds(&before), "its runs stay where they are");
    // Ten pixels into its box, in the window.
    let (x, y) = (n.content_box(OUTSIDE).x + 5.0, n.content_box(OUTSIDE).y + 10.0);
    let tree = Tree::new(after, true);
    let state = tree.state();
    let node = state.node_by_tree_local_id(input_id, TreeId::ROOT).unwrap();
    let local = node.transform().inverse() * accesskit::Point::new(f64::from(x), f64::from(y));
    let read = node.text_position_at_point(local).to_global_usv_index();
    let Content::Input { edit, text: t, .. } = &n.content else {
        unreachable!()
    };
    let mut ts = TextSystem::new();
    let it = crate::layout::input_text(&mut ts, &edit.text, t, n.content_box(OUTSIDE), true, false, offset);
    let hit = ts.hit(&edit.text, &it.t, it.width, x - it.origin.0, y - it.origin.1);
    let line = |at: usize| doc[..at].matches('\n').count();
    assert!(line(hit) > 0, "the scroll took the first line up");
    assert_eq!(line(read), line(hit), "a screen reader finds the line the pointer does");
}

#[test]
fn a_clamped_textarea_of_a_hundred_thousand_lines_resized_compares_each_run_once() {
    // Each width the field is laid out at changes its runs' boxes: each
    // run is compared with the one sent at its index alone, never with
    // every run sent before.
    let mut doc = "word ".repeat(2_000);
    doc.push('\n');
    for n in 1..100_000 {
        doc.push_str(&format!("line {n}\n"));
    }
    let field = TextField::new(&doc);
    let width = Signal::labeled("width", 200.0_f32);
    let (f, w) = (field, width);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    text_input(&f)
                        .width(move || w.get())
                        .multiline()
                        .height(80.0)
                        .line_clamp(3),
                )
                .into_element()
        },
        400,
        200,
        1.0,
    )
    .unwrap();
    s.settle().unwrap();
    let _ = update(&mut s);
    for px in [230.0, 260.0, 290.0] {
        s.act("resize", || width.set(px));
        let u = update(&mut s);
        let stats = s.pipeline().access_stats();
        assert!(!u.nodes.is_empty(), "at {px}px its runs moved");
        assert!(
            stats.compared > 100_000 && stats.compared <= stats.nodes,
            "at {px}px: {} runs compared of {} nodes",
            stats.compared,
            stats.nodes
        );
    }
}

// ── Text in a selection area (ADR-0059) ─────────────────────────────────────

/// Two paragraphs of one selection area, the second with a mark.
fn area_scenario(area: crate::SelectionArea) -> Scenario {
    let mut s = Scenario::measuring(
        move || {
            div()
                .width(300.0)
                .child(div().selection_area(&area).child(crate::text("hello world")).child(
                    crate::text("second one").marks(vec![
                        crate::TextMark::new(1, crate::TextRange::new(0..6)).meaning(crate::MarkMeaning::SearchMatch),
                    ]),
                ))
                .into_element()
        },
        300,
        200,
        1.0,
    )
    .unwrap();
    s.check_cold(true);
    s.settle().unwrap();
    s
}

/// The label of `u` holding `runs` of text, with those runs.
fn label_of(u: &TreeUpdate, text: &str) -> Option<(NodeId, Node)> {
    let nodes: Map<NodeId, &Node> = u.nodes.iter().map(|(id, n)| (*id, n)).collect();
    u.nodes
        .iter()
        .find(|(_, n)| {
            let said: String = n.children().iter().filter_map(|c| nodes.get(c)?.value()).collect();
            n.role() == Role::Label && said == text
        })
        .map(|(id, n)| (*id, n.clone()))
}

/// What `node` has selected, as a screen reader reads it.
fn said_selected(u: TreeUpdate, node: NodeId) -> Option<String> {
    let tree = Tree::new(u, true);
    let node = tree.state().node_by_tree_local_id(node, TreeId::ROOT).unwrap();
    assert!(node.supports_text_ranges());
    node.text_selection().map(|range| range.text())
}

#[test]
fn a_selection_over_two_paragraphs_is_told_as_each_ones_part_and_can_be_set() {
    let area = crate::SelectionArea::new();
    let mut s = area_scenario(area);
    let first = update(&mut s);
    let (hello, node) = label_of(&first, "hello world").expect("the first paragraph");
    let (second, _) = label_of(&first, "second one").expect("the marked paragraph");
    assert!(node.supports_action(Action::SetTextSelection));
    assert!(node.is_read_only(), "it is no input");
    assert_eq!(said_selected(first, hello), None);

    // All of it, as ⌘A selects it: each paragraph is told its own part.
    let run = node.children()[0];
    let at = |character_index| TextPosition {
        node: run,
        character_index,
    };
    let select = |anchor, focus| {
        Input::Act(ActionRequest {
            action: Action::SetTextSelection,
            target_tree: TreeId::ROOT,
            target_node: hello,
            data: Some(ActionData::SetTextSelection(TextSelection {
                anchor: at(anchor),
                focus: at(focus),
            })),
        })
    };
    assert!(s.send(select(11, 6)).handled_by.is_some());
    s.settle().unwrap();
    assert_eq!(area.selected().unwrap().text, "world");
    let moved = update(&mut s);
    assert_eq!(moved.nodes.len(), 1, "its runs stay: {:?}", moved.nodes);
    assert_eq!(said_selected(full(&mut s), hello).as_deref(), Some("world"));
    assert_eq!(said_selected(full(&mut s), second), None);

    let mut command = crate::Modifiers::default();
    if cfg!(target_os = "macos") {
        command.command = true;
    } else {
        command.control = true;
    }
    s.shortcut('a', command);
    s.settle().unwrap();
    assert_eq!(said_selected(full(&mut s), hello).as_deref(), Some("hello world"));
    assert_eq!(said_selected(full(&mut s), second).as_deref(), Some("second one"));
}
