//! GUI-A11Y-SET (D242): `aria_busy`, `aria_sort`, `aria_keyshortcuts` and
//! `lang` on every node kind, each a value or a closure bound in the
//! accessibility phase. A change tells the screen reader of that node alone
//! (`lang`: of the nodes under it), and `lang` reaches every node and text
//! run beneath the node that declares it, as `aria-busy` and the others
//! reach their own node only.
//!
//! Failure classes (docs/failure-classes.md): a bound value updates in place
//! with no remount (6, 8: its node keeps its identity); `None` removes an
//! attribute in place (10); a subtree moved under another language takes
//! that language (8); every step equals a cold build and an independent
//! model (11), in [`seeded_attribute_edits_match_a_cold_build_and_the_model`].

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::rc::Rc;

use accesskit::{Node, NodeId, Role, TreeId, TreeUpdate};
use accesskit_consumer::{FilterResult, Tree, common_filter};

use super::bound::{Quiet, by_id, full, held, since, update};
use crate::app::Scenario;
use crate::component::{each, structure_stats};
use crate::edit::TextField;
use crate::element::{Deferred, Div, Element, Positioning, SortDirection, deferred, div, text, text_input};
use crate::prelude::*;
use crate::reactive::Signal;

/// A window for a test that counts runs or sends: no cold check here
/// (it runs every binding again); parity is in the cold tests below.
fn counting(render: impl Fn() -> Element + Clone + 'static, height: u32) -> Scenario {
    let mut s = Scenario::measuring(render, 300, height, 1.0).unwrap();
    s.check_cold(false);
    s
}

/// The one node of `nodes` labelled `label`.
fn labelled<'a>(nodes: &'a HashMap<NodeId, Node>, label: &str) -> (NodeId, &'a Node) {
    let mut hits = nodes.iter().filter(|(_, n)| n.label() == Some(label));
    let (id, n) = hits.next().unwrap_or_else(|| panic!("no node labelled {label}"));
    assert!(hits.next().is_none(), "two nodes labelled {label}");
    (*id, n)
}

#[test]
fn a11y_set_r2_deferred_layer_inherits_its_declarers_language() {
    let lang = Signal::new("fr".to_owned());
    let mut s = Scenario::measuring(
        move || {
            div()
                .lang(move || Some(lang.get()))
                .child(deferred(
                    Positioning::At { x: 20.0, y: 20.0 },
                    div().aria_label("popup").child(text("Bonjour")),
                ))
                .into_element()
        },
        300,
        200,
        1.0,
    )
    .unwrap();
    let first = update(&mut s);
    let nodes = by_id(&first);
    let (id, popup) = labelled(&nodes, "popup");
    let child = *popup.children().first().unwrap();
    let tags = |nodes: &HashMap<NodeId, Node>| {
        [id, child].map(|id| nodes.get(&id).and_then(Node::language).map(str::to_owned))
    };
    let initial = tags(&nodes);
    let mut tree = Tree::new(first, true);
    s.act("change declarer language", || lang.set("de".to_owned()));
    let delta = update(&mut s);
    let changed = tags(&by_id(&delta));
    tree.update_and_process_changes(delta, &mut Quiet);
    assert_eq!(
        (initial, changed, tags(&held(&tree))),
        (
            [Some("fr".to_owned()), Some("fr".to_owned())],
            [Some("de".to_owned()), Some("de".to_owned())],
            [Some("de".to_owned()), Some("de".to_owned())]
        )
    );
    assert_eq!(held(&tree), by_id(&full(&mut s)));
}

#[test]
fn a11y_set_r2_empty_language_inherits() {
    let lang = Signal::new(Some("de".to_owned()));
    let mut s = Scenario::measuring(
        move || {
            div()
                .lang("fr")
                .child(div().aria_label("empty tag").lang(""))
                .child(div().aria_label("bound tag").lang(move || lang.get()))
                .into_element()
        },
        300,
        200,
        1.0,
    )
    .unwrap();
    let first = update(&mut s);
    let nodes = by_id(&first);
    let empty = labelled(&nodes, "empty tag").1.language();
    let (id, bound) = labelled(&nodes, "bound tag");
    assert_eq!(bound.language(), Some("de"));
    let mut tree = Tree::new(first, true);
    s.act("use a whitespace-only tag", || lang.set(Some(" \t\n".to_owned())));
    let delta = update(&mut s);
    let delta_nodes = by_id(&delta);
    let changed = delta_nodes.get(&id).and_then(Node::language);
    tree.update_and_process_changes(delta, &mut Quiet);
    assert_eq!((empty, changed), (Some("fr"), Some("fr")));
    assert_eq!(held(&tree), by_id(&full(&mut s)));
    s.act("clear the tag", || lang.set(None));
    assert!(
        update(&mut s).nodes.is_empty(),
        "the effective tag was already inherited"
    );
}

#[test]
fn a11y_set_r2_busy_container_reaches_the_platform() {
    let busy = Signal::new(true);
    let shortcuts = Signal::new(None);
    let mut s = Scenario::measuring(
        move || {
            div()
                .aria_busy(move || busy.get())
                .aria_keyshortcuts(move || shortcuts.get())
                .child(text("Streaming reply"))
                .into_element()
        },
        300,
        200,
        1.0,
    )
    .unwrap();
    let first = update(&mut s);
    let (id, _) = first.nodes.iter().find(|(_, node)| node.is_busy()).unwrap();
    let id = *id;
    let mut tree = Tree::new(first, true);
    let filter = |tree: &Tree| common_filter(&tree.state().node_by_tree_local_id(id, TreeId::ROOT).unwrap());
    assert_eq!(filter(&tree), FilterResult::Include);

    s.act("reply finished", || busy.set(false));
    tree.update_and_process_changes(update(&mut s), &mut Quiet);
    assert_eq!(filter(&tree), FilterResult::ExcludeNode);

    s.act("shortcut added", || shortcuts.set(Some("Enter".to_owned())));
    tree.update_and_process_changes(update(&mut s), &mut Quiet);
    assert_eq!(filter(&tree), FilterResult::Include);
}

const ROWS: usize = 50;

/// Column headers `0..ROWS`; header 10 takes its busy, sort and key
/// shortcuts from the signals given, every other one none of them.
fn headers(
    busy: Signal<bool>,
    sort: Signal<Option<SortDirection>>,
    keys: Signal<Option<String>>,
) -> impl Fn() -> Element + Clone {
    move || {
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .role(Role::Row)
            .children((0..ROWS).map(|i| {
                let d = div()
                    .key(u64::try_from(i).unwrap())
                    .height(4.0)
                    .role(Role::ColumnHeader)
                    .aria_label(format!("header {i}"));
                if i == 10 {
                    d.aria_busy(move || busy.get())
                        .aria_sort(move || sort.get())
                        .aria_keyshortcuts(move || keys.get())
                } else {
                    d
                }
            }))
            .into_element()
    }
}

/// Each of the three attributes written: the header is sent alone, with
/// the new value; nothing mounts, renders, lays out or paints, and one
/// binding runs.
#[test]
fn busy_sort_and_key_shortcuts_tell_their_node_alone() {
    let (busy, sort, keys) = (Signal::new(false), Signal::new(None), Signal::new(None));
    let mut s = counting(headers(busy, sort, keys), 400);
    let mut tree = Tree::new(update(&mut s), true);
    type Step = (&'static str, Box<dyn Fn()>);
    let steps: [Step; 7] = [
        ("busy", Box::new(move || busy.set(true))),
        (
            "sort ascending",
            Box::new(move || sort.set(Some(SortDirection::Ascending))),
        ),
        ("keys", Box::new(move || keys.set(Some("Control+Enter".to_owned())))),
        (
            "sort descending",
            Box::new(move || sort.set(Some(SortDirection::Descending))),
        ),
        ("idle", Box::new(move || busy.set(false))),
        ("no keys", Box::new(move || keys.set(None))),
        ("no sort", Box::new(move || sort.set(None))),
    ];
    for (what, step) in &steps {
        let before = structure_stats();
        s.take_reports();
        s.act(*what, step);
        let u = update(&mut s);
        let d = since(before);
        assert_eq!((d.mounts, d.unmounts, d.moves), (0, 0, 0), "{what}: nothing mounts");
        let reports = s.take_reports();
        let last = reports.last().unwrap();
        assert_eq!(last.bindings, 1, "{what}: its binding alone runs");
        assert!(last.setups.is_empty(), "{what}: {:?}", last.setups);
        assert_eq!(last.layout.calls, 0, "{what}: nothing lays out");
        assert_eq!(last.paint.recorded, 0, "{what}: nothing paints");
        assert_eq!(u.nodes.len(), 1, "{what}: that node alone: {:?}", u.nodes);
        let (_, n) = u.nodes.first().unwrap();
        assert_eq!(n.label(), Some("header 10"));
        assert_eq!(n.is_busy(), busy.get_untracked(), "{what}");
        assert_eq!(n.sort_direction(), sort.get_untracked(), "{what}");
        assert_eq!(n.keyboard_shortcut(), keys.get_untracked().as_deref(), "{what}");
        tree.update_and_process_changes(u, &mut Quiet);
        assert_eq!(held(&tree), by_id(&full(&mut s)), "{what}");
    }
}

/// ARIA's `none`: a sort cleared is removed from the node the reader holds,
/// which keeps its identity; set again, it comes back on the same node.
#[test]
fn a_sort_cleared_is_removed_in_place() {
    let (busy, sort, keys) = (
        Signal::new(false),
        Signal::new(Some(SortDirection::Ascending)),
        Signal::new(None),
    );
    let mut s = counting(headers(busy, sort, keys), 400);
    let first = update(&mut s);
    let nodes = by_id(&first);
    let (id, n) = labelled(&nodes, "header 10");
    assert_eq!(n.sort_direction(), Some(SortDirection::Ascending));
    let mut tree = Tree::new(first, true);
    for want in [None, Some(SortDirection::Descending), None, Some(SortDirection::Other)] {
        let before = structure_stats();
        s.act("sort", || sort.set(want));
        let u = update(&mut s);
        assert_eq!(since(before).unmounts, 0, "{want:?}: nothing remounts");
        assert_eq!(u.nodes.len(), 1, "{want:?}");
        tree.update_and_process_changes(u, &mut Quiet);
        let now = held(&tree);
        let (same, n) = labelled(&now, "header 10");
        assert_eq!(same, id, "{want:?}: the header keeps its node");
        assert_eq!(n.sort_direction(), want);
    }
}

/// `lang` on a box: the box, its text, a text input and the input's runs
/// beneath it carry the tag (an AccessKit adapter reads it from the node
/// itself); a box under it with its own tag keeps that one; a node beside
/// it carries none. A change sends the nodes under the box only.
fn lang_reaches_every_node_and_run_beneath(cold: bool) {
    let lang = Signal::new(Some("fr".to_owned()));
    let field = TextField::new("bonjour à tous");
    let f = field;
    let mut s = Scenario::measuring(
        move || {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(
                    div()
                        .aria_label("section")
                        .role(Role::Group)
                        .lang(move || lang.get())
                        .child(text("bonjour"))
                        .child(text_input(&f).aria_label("field").width(200.0))
                        .child(
                            div()
                                .aria_label("english")
                                .role(Role::Group)
                                .lang("en")
                                .child(text("hello")),
                        ),
                )
                .child(text("beside"))
                .into_element()
        },
        300,
        200,
        1.0,
    )
    .unwrap();
    s.check_cold(cold);
    let first = update(&mut s);
    let mut tree = Tree::new(first, true);
    let check = |nodes: &HashMap<NodeId, Node>, want: Option<&str>| {
        assert_eq!(labelled(nodes, "section").1.language(), want, "the box");
        let value = |v: &str| {
            nodes
                .values()
                .find(|n| n.value() == Some(v) && n.role() == Role::Label)
                .unwrap_or_else(|| panic!("no text {v}"))
        };
        assert_eq!(value("bonjour").language(), want, "its text");
        let (_, input) = labelled(nodes, "field");
        assert_eq!(input.language(), want, "its input");
        assert!(!input.children().is_empty(), "the input has runs");
        for run in input.children() {
            let run = &nodes[run];
            assert_eq!(run.role(), Role::TextRun);
            assert_eq!(run.language(), want, "the input's run");
        }
        assert_eq!(labelled(nodes, "english").1.language(), Some("en"), "its own tag wins");
        assert_eq!(value("hello").language(), Some("en"), "under its own tag");
        assert_eq!(value("beside").language(), None, "beside it");
    };
    check(&held(&tree), Some("fr"));
    for want in [Some("de"), None, Some("vi"), Some("vi")] {
        s.act("lang", || lang.set(want.map(str::to_owned)));
        let u = update(&mut s);
        let sent: Vec<Option<&str>> = u.nodes.iter().map(|(_, n)| n.language()).collect();
        let roles: Vec<Role> = u.nodes.iter().map(|(_, n)| n.role()).collect();
        if want == Some("vi") && sent.is_empty() {
            // The same tag written again: nothing is sent.
        } else {
            // The box, its text, its input and the input's runs; not the
            // box with its own tag, nor what is beside it.
            assert!(
                u.nodes.iter().all(|(_, n)| n.language() == want),
                "{want:?}: only nodes under the box: {roles:?} {sent:?}"
            );
            assert!(
                roles.contains(&Role::TextRun),
                "{want:?}: the run is sent again: {roles:?}"
            );
            assert!(!roles.contains(&Role::Window), "{want:?}");
        }
        tree.update_and_process_changes(u, &mut Quiet);
        check(&held(&tree), want);
        assert_eq!(
            held(&tree),
            by_id(&full(&mut s)),
            "{want:?}: the tree held is the whole tree"
        );
    }
    // Text typed under a tag takes it in its new runs.
    s.act("type", || field.set_text("au revoir\net merci"));
    tree.update_and_process_changes(update(&mut s), &mut Quiet);
    check(&held(&tree), Some("vi"));
}

#[test]
fn lang_reaches_every_node_and_text_run_beneath_it() {
    lang_reaches_every_node_and_run_beneath(false);
}

#[test]
fn lang_beneath_a_node_matches_a_cold_build() {
    lang_reaches_every_node_and_run_beneath(true);
}

/// One row of [`Model`].
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    key: u64,
    section: usize,
    busy: bool,
    sort: Option<SortDirection>,
    keys: Option<String>,
    lang: Option<String>,
}

/// What the generated page shows: a root tag, two sections with a tag of
/// their own and keyed rows in each, one deferred text input in the first.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Model {
    root: Option<String>,
    sections: [Option<String>; 2],
    rows: Vec<Row>,
    popup_busy: bool,
}

impl Model {
    /// The tag a row is read in, from the model alone (the referee's own
    /// rule, not the walk's).
    fn lang_of(&self, row: &Row) -> Option<String> {
        model_tag(row.lang.as_deref()).or_else(|| self.section_lang(row.section))
    }

    fn section_lang(&self, section: usize) -> Option<String> {
        self.sections
            .get(section)
            .and_then(|tag| model_tag(tag.as_deref()))
            .or_else(|| model_tag(self.root.as_deref()))
    }

    fn row(&self, key: u64) -> Option<&Row> {
        self.rows.iter().find(|r| r.key == key)
    }
}

fn model_tag(tag: Option<&str>) -> Option<String> {
    tag.filter(|tag| tag.chars().any(|c| !c.is_whitespace()))
        .map(str::to_owned)
}

const TAGS: [Option<&str>; 6] = [None, Some("fr"), Some("de"), Some("ja"), Some(""), Some(" \t")];
const SORTS: [Option<SortDirection>; 4] = [
    None,
    Some(SortDirection::Ascending),
    Some(SortDirection::Descending),
    Some(SortDirection::Other),
];
const KEYS: [Option<&str>; 3] = [None, Some("Enter"), Some("Control+Enter Meta+Enter")];

fn tag(rng: &mut crate::testing::Rng) -> Option<String> {
    rng.pick(&TAGS).copied().flatten().map(str::to_owned)
}

/// A row as the live page builds it: every attribute a closure reading the
/// model by its key.
fn live_row(model: Signal<Model>, key: u64) -> Div {
    let at = move |f: fn(&Row) -> Option<String>| move || model.with(|m| m.row(key).and_then(f));
    div()
        .key(key)
        .height(10.0)
        .role(Role::ColumnHeader)
        .aria_label(format!("row {key}"))
        .aria_busy(move || model.with(|m| m.row(key).is_some_and(|r| r.busy)))
        .aria_sort(move || model.with(|m| m.row(key).and_then(|r| r.sort)))
        .aria_keyshortcuts(at(|r| r.keys.clone()))
        .lang(at(|r| r.lang.clone()))
        .child(text(format!("text {key}")))
}

/// A row as a cold page builds it: every attribute a value.
fn fixed_row(r: &Row) -> Div {
    div()
        .key(r.key)
        .height(10.0)
        .role(Role::ColumnHeader)
        .aria_label(format!("row {}", r.key))
        .aria_busy(r.busy)
        .aria_sort(r.sort)
        .aria_keyshortcuts(r.keys.clone())
        .lang(r.lang.clone())
        .child(text(format!("text {}", r.key)))
}

fn section(index: usize) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .role(Role::Group)
        .aria_label(format!("section {index}"))
}

fn popup<M>(field: TextField, busy: impl crate::value::IntoValue<bool, M>) -> Deferred {
    deferred(
        Positioning::At { x: 40.0, y: 200.0 },
        div()
            .aria_label("generated popup")
            .aria_busy(busy)
            .child(text_input(&field).aria_label("field").width(200.0)),
    )
}

/// The live page: the root and sections' tags bound, rows in a keyed
/// `each` per section, so a row moved to the other section is a subtree
/// moved under another tag.
fn live_page(model: Signal<Model>, field: TextField) -> impl Fn() -> Element + Clone {
    move || {
        let sections = (0..2).map(|s| {
            let rows = each(
                move || model.with(|m| m.rows.iter().filter(|r| r.section == s).map(|r| r.key).collect()),
                |k| *k,
                move |row| live_row(model, row.key()),
            );
            let d = section(s).lang(move || model.with(|m| m.sections.get(s).cloned().flatten()));
            let d = if s == 0 {
                d.child(
                    div()
                        .aria_hidden(true)
                        .child(popup(field, move || model.with(|m| m.popup_busy))),
                )
            } else {
                d
            };
            d.child(rows)
        });
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .lang(move || model.with(|m| m.root.clone()))
            .children(sections.collect::<Vec<_>>())
            .into_element()
    }
}

/// The page `m` describes, every attribute a value.
fn fixed_page(m: &Model, field: TextField) -> Element {
    let sections = (0..2).map(|s| {
        let d = section(s).lang(m.sections.get(s).cloned().flatten());
        let d = if s == 0 {
            d.child(div().aria_hidden(true).child(popup(field, m.popup_busy)))
        } else {
            d
        };
        d.children(
            m.rows
                .iter()
                .filter(|r| r.section == s)
                .map(fixed_row)
                .collect::<Vec<_>>(),
        )
    });
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .lang(m.root.clone())
        .children(sections.collect::<Vec<_>>())
        .into_element()
}

/// The tree a reader holds, without ids (a row moved to the other section
/// is a new node there): role, name, value and the four attributes, by
/// child order from the window.
fn canon(nodes: &HashMap<NodeId, Node>) -> String {
    fn walk(nodes: &HashMap<NodeId, Node>, id: NodeId, depth: usize, out: &mut String) {
        let Some(n) = nodes.get(&id) else {
            writeln!(out, "{:depth$}missing {id:?}", "").unwrap();
            return;
        };
        writeln!(
            out,
            "{:depth$}{:?} {:?} {:?} busy={} sort={:?} keys={:?} lang={:?}",
            "",
            n.role(),
            n.label(),
            n.value(),
            n.is_busy(),
            n.sort_direction(),
            n.keyboard_shortcut(),
            n.language(),
        )
        .unwrap();
        for c in n.children() {
            walk(nodes, *c, depth.saturating_add(1), out);
        }
    }
    let mut out = String::new();
    walk(nodes, NodeId(0), 0, &mut out);
    out
}

/// The model's referee: each row as the reader holds it (the raw node, not
/// AccessKit's inherited reading) states what the model says, its text the
/// row's tag; the input's runs the first section's.
fn matches_model(nodes: &HashMap<NodeId, Node>, m: &Model) -> Result<(), String> {
    for r in &m.rows {
        let (_, n) = labelled(nodes, &format!("row {}", r.key));
        let lang = m.lang_of(r);
        let got = (n.is_busy(), n.sort_direction(), n.keyboard_shortcut(), n.language());
        let want = (r.busy, r.sort, r.keys.as_deref(), lang.as_deref());
        if got != want {
            return Err(format!("row {}: {got:?} against {want:?}", r.key));
        }
        let child = n.children().first().and_then(|c| nodes.get(c));
        if child.and_then(Node::language) != lang.as_deref() {
            return Err(format!(
                "row {}'s text: {:?} against {lang:?}",
                r.key,
                child.map(Node::language)
            ));
        }
    }
    let (_, input) = labelled(nodes, "field");
    let want = m.section_lang(0);
    let (_, popup) = labelled(nodes, "generated popup");
    if popup.language() != want.as_deref() || popup.is_busy() != m.popup_busy {
        return Err(format!(
            "the popup: lang={:?} busy={} against {want:?}, {}",
            popup.language(),
            popup.is_busy(),
            m.popup_busy
        ));
    }
    if input.language() != want.as_deref() || input.children().is_empty() {
        return Err(format!("the popup's field must carry {want:?} and have text runs"));
    }
    for run in input.children() {
        if nodes.get(run).and_then(Node::language) != want.as_deref() {
            return Err(format!("a run of the field: against {want:?}"));
        }
    }
    Ok(())
}

/// One seeded edit of `m`; what it did, and the keys of the rows it alone
/// touched when the edit is one row's busy, sort or keys (sent alone).
fn edit(m: &mut Model, field: TextField, rng: &mut crate::testing::Rng) -> (String, Option<u64>) {
    let n = m.rows.len();
    let i = rng.index(n);
    let key = m.rows.get(i).map_or(0, |r| r.key);
    let Some(r) = m.rows.get_mut(i) else {
        return ("nothing".to_owned(), None);
    };
    match rng.below(11) {
        0 => {
            r.busy = !r.busy;
            (format!("row {key} busy {}", r.busy), Some(key))
        }
        1 => {
            r.sort = rng.pick(&SORTS).copied().flatten();
            (format!("row {key} sort {:?}", r.sort), Some(key))
        }
        2 => {
            r.keys = rng.pick(&KEYS).copied().flatten().map(str::to_owned);
            (format!("row {key} keys {:?}", r.keys), Some(key))
        }
        3 => {
            r.lang = tag(rng);
            (format!("row {key} lang {:?}", r.lang), None)
        }
        4 => {
            let s = rng.index(2);
            let t = tag(rng);
            if let Some(slot) = m.sections.get_mut(s) {
                slot.clone_from(&t);
            }
            (format!("section {s} lang {t:?}"), None)
        }
        5 => {
            m.root = tag(rng);
            (format!("root lang {:?}", m.root), None)
        }
        6 | 7 => {
            r.section = usize::from(r.section == 0);
            (format!("row {key} moved to section {}", r.section), None)
        }
        8 => {
            m.rows.reverse();
            ("rows reversed".to_owned(), None)
        }
        9 => {
            let words = ["un", "deux trois", "quatre\ncinq", ""];
            let w = rng.pick(&words).copied().unwrap_or("");
            field.set_text(w);
            (format!("typed {w:?}"), None)
        }
        _ => {
            m.popup_busy = !m.popup_busy;
            (format!("popup busy {}", m.popup_busy), None)
        }
    }
}

/// The generator for these attributes (D242): seeded edits set and clear
/// busy, sort, key shortcuts and tags on rows, sections and the root, move
/// rows between sections and reorder them, type in the deferred input,
/// and toggle the popup's platform-visible busy state. Every
/// step: the live window's incremental tree equals a cold one
/// (`GUI_COLD_CHECK`'s check, on), the tree a reader holds equals a page
/// built from the model with values, and the model's own rule for each row.
/// A row's busy, sort or keys edit sends that row alone.
#[test]
fn seeded_attribute_edits_match_a_cold_build_and_the_model() {
    for seed in crate::testing::seeds(6, &[]) {
        let mut rng = crate::testing::Rng::new(seed);
        let rows = (0..6_u64)
            .map(|key| Row {
                key,
                section: rng.index(2),
                busy: rng.chance(0.3),
                sort: rng.pick(&SORTS).copied().flatten(),
                keys: rng.pick(&KEYS).copied().flatten().map(str::to_owned),
                lang: tag(&mut rng),
            })
            .collect();
        let model = Signal::new(Model {
            root: tag(&mut rng),
            sections: [tag(&mut rng), tag(&mut rng)],
            rows,
            popup_busy: true,
        });
        let field = TextField::new("salut");
        let mut s = Scenario::measuring(live_page(model, field), 300, 400, 1.0).unwrap();
        s.check_cold(true);
        let mut tree = Tree::new(update(&mut s), true);
        for step in 0..30 {
            let mut what = (String::new(), None);
            s.act(format!("edit {step}"), || {
                model.update(|m| what = edit(m, field, &mut rng))
            });
            let u: TreeUpdate = update(&mut s);
            let (what, alone) = what;
            if let Some(key) = alone {
                let label = format!("row {key}");
                assert!(
                    u.nodes.len() <= 1 && u.nodes.iter().all(|(_, n)| n.label() == Some(label.as_str())),
                    "seed {seed} step {step} ({what}): that row alone: {:?}",
                    u.nodes
                );
            }
            tree.update_and_process_changes(u, &mut Quiet);
            let live = held(&tree);
            let m = model.get_untracked();
            matches_model(&live, &m).unwrap_or_else(|e| panic!("seed {seed} step {step} ({what}): {e}"));
            if m.popup_busy {
                let (id, _) = labelled(&live, "generated popup");
                let node = tree.state().node_by_tree_local_id(id, TreeId::ROOT).unwrap();
                assert_eq!(
                    common_filter(&node),
                    FilterResult::Include,
                    "seed {seed} step {step} ({what})"
                );
            }
            let mut cold = Scenario::measuring(move || fixed_page(&m, field), 300, 400, 1.0).unwrap();
            cold.settle().unwrap();
            assert_eq!(
                canon(&live),
                canon(&by_id(&full(&mut cold))),
                "seed {seed} step {step} ({what}): the tree held against a page built with values"
            );
        }
    }
}

/// The model's referee catches a walk that does not carry a tag down: a
/// row's text built without the row's tag is a mismatch.
#[test]
fn the_model_referee_catches_a_tag_not_carried_down() {
    let m = Model {
        root: None,
        sections: [Some("fr".to_owned()), None],
        popup_busy: false,
        rows: vec![Row {
            key: 1,
            section: 0,
            busy: false,
            sort: None,
            keys: None,
            lang: None,
        }],
    };
    let field = TextField::new("x");
    let mut s = Scenario::measuring(
        {
            let m = m.clone();
            move || fixed_page(&m, field)
        },
        300,
        200,
        1.0,
    )
    .unwrap();
    s.settle().unwrap();
    let mut nodes = by_id(&full(&mut s));
    assert_eq!(matches_model(&nodes, &m), Ok(()));
    // The broken variant: the row's text sent with no tag of its own.
    let (_, row) = labelled(&nodes, "row 1");
    let text = *row.children().first().unwrap();
    if let Some(t) = nodes.get_mut(&text) {
        t.clear_language();
    }
    assert!(
        matches_model(&nodes, &m).is_err(),
        "a text without its row's tag is caught"
    );
}

/// A node that uses none of the setters binds nothing for them, and one
/// that gives them as values binds nothing either.
#[test]
fn values_and_unused_setters_bind_nothing() {
    let renders = Rc::new(Cell::new(0_u32));
    let r = Rc::clone(&renders);
    let lit = Signal::new(false);
    let mut s = counting(
        move || {
            r.set(r.get().saturating_add(1));
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(
                    div()
                        .height(4.0)
                        .aria_busy(true)
                        .aria_sort(SortDirection::Ascending)
                        .aria_keyshortcuts("Enter")
                        .lang("fr")
                        .aria_label("fixed"),
                )
                .child(div().height(4.0).aria_label("plain"))
                .child(crate::element::text_bound(move || {
                    if lit.get() { "on" } else { "off" }.to_owned()
                }))
                .into_element()
        },
        100,
    );
    let first = update(&mut s);
    let nodes = by_id(&first);
    let (_, n) = labelled(&nodes, "fixed");
    assert_eq!(
        (n.is_busy(), n.sort_direction(), n.keyboard_shortcut(), n.language()),
        (true, Some(SortDirection::Ascending), Some("Enter"), Some("fr"))
    );
    let mounted: u64 = s.take_reports().iter().map(|report| report.bindings).sum();
    assert_eq!(mounted, 1, "only the text's binding runs at mount");
    s.act("lit", || lit.set(true));
    let _ = update(&mut s);
    let report = s.take_reports().pop().unwrap();
    assert_eq!(report.bindings, 1, "the text's binding alone");
    assert_eq!(renders.get(), 1);
    println!(
        "A11Y-SET-MEASURE mount_bindings={mounted} edit_bindings={} setter_bindings=0",
        report.bindings
    );
}
