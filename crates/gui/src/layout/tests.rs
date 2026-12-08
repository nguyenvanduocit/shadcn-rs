use super::binding::Tracked;
use super::*;
use crate::compositor::motion::units2;
use crate::element::{IntoElement, Side, SideAlign, Text, deferred, div, key_of, span, text};
use crate::focus::FocusHandle;
use crate::placement::EDGE_MARGIN;
use crate::prelude::*;
use crate::styled::Styled;

mod peer;

fn frame(root: impl IntoElement) -> Frame {
    let mut ts = TextSystem::new();
    layout(
        &root.into_element(),
        400.0,
        300.0,
        &UiState::default(),
        &mut Motion::default(),
        &mut ts,
    )
}

fn find<'a>(f: &'a Frame, name: &str) -> &'a FrameNode {
    f.nodes.iter().find(|n| n.name == Some(name)).expect("node")
}

// D258 classes 3, 9, 11 and 32: layout publishes only visible geometry, with
// source offsets, and a handle ceases to query its former node after removal.
#[test]
fn text_range_geometry_tracks_wrapping_case_and_unmount() {
    use crate::{TextRange, TextRef};

    let reference = TextRef::new();
    let source = "ß A 👩‍💻 abc def ghi jkl mno pqr";
    let whole = TextRange::new(0..source.len());
    let root = text(source)
        .text_ref(&reference)
        .text_case(crate::style::TextCase::Upper)
        .into_element();
    let mut tree = LayoutTree::new();
    let (mut motion, mut text) = (Motion::default(), TextSystem::new());
    let state = UiState::default();
    tree.layout(&root, 400.0, 300.0, &state, &mut motion, &mut text);
    let wide = reference.lines(whole);
    assert_eq!(wide.len(), 1);
    assert!(
        !reference.rects(TextRange::new(1..2)).is_empty(),
        "the inside of ß maps to SS"
    );
    assert!(reference.rects(TextRange::new(0..source.len() + 1)).is_empty());
    tree.layout(&root, 60.0, 300.0, &state, &mut motion, &mut text);
    assert!(reference.lines(whole).len() > wide.len());
    tree.layout(&div().into_element(), 60.0, 300.0, &state, &mut motion, &mut text);
    assert!(reference.rects(whole).is_empty());
    assert_eq!(reference.map(whole), None);
}

#[test]
fn text_range_mark_setters_resolve_last_and_drop_invalid_updates() {
    use crate::{MarkMeaning, TextMark, TextRange};
    let end = crate::Signal::new(4_usize);
    let root = text("some text")
        .marks(vec![
            TextMark::new(1, TextRange::new(5..9)).meaning(MarkMeaning::Grammar),
        ])
        .marks(move || vec![TextMark::new(2, TextRange::new(0..end.get())).meaning(MarkMeaning::Spelling)])
        .into_element();
    let (mut tree, mut motion, mut text) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    let marked = |frame: &Frame, text: &mut TextSystem| {
        crate::access::tree(frame, None, 1.0, "marks", text)
            .nodes
            .into_iter()
            .filter_map(|(_, node)| node.is_spelling_error().then(|| node.value().unwrap_or("").to_owned()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        marked(lay(&mut tree, &root, &mut motion, &mut text), &mut text),
        ["some"]
    );
    end.set(99);
    assert!(marked(lay(&mut tree, &root, &mut motion, &mut text), &mut text).is_empty());
    end.set(2);
    assert_eq!(marked(lay(&mut tree, &root, &mut motion, &mut text), &mut text), ["so"]);
}

#[test]
fn text_range_marked_access_merges_back_to_the_same_inline_tree() {
    use crate::{MarkMeaning, TextMark, TextRange};
    use accesskit::{NodeId, Role, TreeUpdate};

    #[derive(Debug, PartialEq, Eq)]
    struct ReadingNode {
        id: NodeId,
        role: Role,
        value: String,
        label: Option<String>,
        children: Vec<Self>,
    }

    fn merged(tree: &TreeUpdate, id: NodeId) -> ReadingNode {
        let (_, node) = tree.nodes.iter().find(|(key, _)| *key == id).expect("accessible child");
        let mut children: Vec<ReadingNode> = Vec::new();
        for &id in node.children() {
            let child = merged(tree, id);
            if child.children.is_empty()
                && matches!(child.role, Role::Label | Role::TextRun)
                && let Some(last) = children.last_mut()
                && last.children.is_empty()
                && last.role == child.role
            {
                last.value.push_str(&child.value);
            } else {
                children.push(child);
            }
        }
        ReadingNode {
            id,
            role: node.role(),
            value: node.value().unwrap_or_default().to_owned(),
            label: node.label().map(str::to_owned),
            children,
        }
    }

    let highlighted = crate::Signal::new(None);
    let root = text("before ")
        .span(span("linked").on_click(|_| {}))
        .span(" after")
        .marks(move || {
            highlighted
                .get()
                .map(|range| TextMark::new(1, range).meaning(MarkMeaning::Spelling))
                .into_iter()
                .collect::<Vec<_>>()
        })
        .into_element();
    let (mut tree, mut motion, mut text) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    let mut access = crate::access::Accessibility::default();
    let bare = access.update(
        lay(&mut tree, &root, &mut motion, &mut text),
        None,
        1.0,
        "marks",
        &mut text,
    );
    let root_id = bare.tree.as_ref().expect("access tree").root;
    let expected = merged(&bare, root_id);
    for (mark, word) in [
        (Some(TextRange::new(2..4)), Some("fo")),
        (Some(TextRange::new(9..11)), Some("nk")),
        (None, None),
    ] {
        highlighted.set(mark);
        access.update(
            lay(&mut tree, &root, &mut motion, &mut text),
            None,
            1.0,
            "marks",
            &mut text,
        );
        let cold = layout_carrying(
            &root,
            400.0,
            300.0,
            &UiState::default(),
            &mut motion,
            &mut text,
            Some(&tree),
        );
        let mut cold_access = crate::access::Accessibility::default();
        let cold = cold_access.update(&cold, None, 1.0, "marks", &mut text);
        let flagged: Vec<_> = cold
            .nodes
            .iter()
            .filter_map(|(_, node)| node.is_spelling_error().then(|| node.value()).flatten())
            .collect();
        assert_eq!(flagged, word.into_iter().collect::<Vec<_>>());
        assert_eq!(merged(&cold, root_id), expected);
        assert_eq!(access.differs_from(&cold_access), None);
    }
}

#[test]
fn text_range_marks_binding_panic_holds_last_value() {
    use crate::{TextMark, TextRange};
    let fail = crate::Signal::new(false);
    let root = text("some text")
        .marks(move || {
            assert!(!fail.get(), "test panic in the marks closure");
            vec![TextMark::new(7, TextRange::new(0..4)).fill(crate::Color::BLACK)]
        })
        .into_element();
    let (mut tree, mut motion, mut text) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    let keep = lay(&mut tree, &root, &mut motion, &mut text)
        .nodes
        .first()
        .and_then(|n| n.text_marks.clone());
    assert!(keep.is_some());
    fail.set(true);
    let result = crate::engine::turn_own(&crate::focus::FocusRoot::new(), |_| {
        lay(&mut tree, &root, &mut motion, &mut text);
    });
    assert!(matches!(result, Err(Some(_))));
    assert_eq!(tree.frame().nodes.first().and_then(|n| n.text_marks.clone()), keep);
    fail.set(false);
    assert_eq!(
        lay(&mut tree, &root, &mut motion, &mut text)
            .nodes
            .first()
            .and_then(|n| n.text_marks.clone()),
        keep
    );
}

#[test]
fn text_range_queued_marks_drop_with_their_owner() {
    let owner = crate::reactive::Scope::new();
    let changed = crate::Signal::new(0_u64);
    let calls = Rc::new(std::cell::Cell::new(0_u64));
    let seen = calls.clone();
    let root = owner.run(|| {
        text("owned annotation")
            .marks(move || {
                seen.set(seen.get().saturating_add(1));
                vec![crate::TextMark::new(changed.get(), crate::TextRange::new(0..5)).fill(crate::Color::BLACK)]
            })
            .into_element()
    });
    let (mut tree, mut motion, mut text) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    lay(&mut tree, &root, &mut motion, &mut text);
    assert_eq!(calls.get(), 1);
    changed.set(1);
    owner.dispose();
    let frame = lay(&mut tree, &root, &mut motion, &mut text);
    assert!(frame.nodes.first().and_then(|node| node.text_marks.as_ref()).is_none());
    assert_eq!(calls.get(), 1, "the queued binding cannot call a disposed owner");
}

#[test]
fn text_range_drops_marks_when_the_getter_disposes_the_field() {
    use crate::{TextMark, TextRange, TextRef};
    let scope = crate::reactive::Scope::new();
    let field = scope.run(|| crate::TextField::new("disposed before placement"));
    let revision = field.revision();
    let reference = TextRef::new();
    let range = TextRange::at(revision, 0..4);
    let root = crate::text_input(&field)
        .text_ref(&reference)
        .marks(move || {
            scope.dispose();
            vec![TextMark::new(5, range).fill(crate::Color::BLACK)]
        })
        .into_element();
    let (mut tree, mut motion, mut text) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    let frame = lay(&mut tree, &root, &mut motion, &mut text);
    assert!(!field.is_alive());
    assert!(reference.rects(range).is_empty());
    assert!(frame.nodes.first().is_some_and(|node| node.text_marks.is_none()));
    assert!(frame.behaviour(0).is_some_and(|b| b.field.is_none()));
}

#[test]
fn text_range_a_mark_write_cannot_move_a_late_answer_onto_new_text() {
    use crate::{TextMark, TextRange};
    let field = crate::TextField::new("some text");
    let revision = field.revision();
    let root = crate::text_input(&field)
        .marks(move || {
            field.set_text("else text");
            vec![TextMark::new(5, TextRange::at(revision, 0..4)).fill(crate::Color::BLACK)]
        })
        .into_element();
    let (mut tree, mut motion, mut text) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    let first = lay(&mut tree, &root, &mut motion, &mut text);
    let first = first.nodes.first().expect("first field");
    assert!(matches!(&first.content, Content::Input { edit, .. } if edit.text.as_ref() == "some text"));
    assert!(first.text_marks.as_ref().is_some_and(|m| !m.fragments.is_empty()));
    assert_eq!(field.text(), "else text", "the mark getter wrote a new live value");
    let next = lay(&mut tree, &root, &mut motion, &mut text);
    let next = next.nodes.first().expect("next field");
    assert!(matches!(&next.content, Content::Input { edit, .. } if edit.text.as_ref() == "else text"));
    assert!(next.text_marks.as_ref().is_none_or(|m| m.fragments.is_empty()));
}

#[test]
fn text_range_mark_writes_take_effect_in_the_next_presentation() -> Result<(), crate::ScenarioError> {
    use crate::{TextMark, TextRange};
    let field = crate::TextField::new("some text");
    let revision = field.revision();
    let write = crate::Signal::new(false);
    let mut scenario = crate::Scenario::measuring(
        move || {
            crate::text_input(&field).marks(move || {
                if write.get() {
                    field.set_text("else text");
                }
                vec![TextMark::new(5, TextRange::at(revision, 0..4)).fill(crate::Color::BLACK)]
            })
        },
        160,
        40,
        1.0,
    )?;
    scenario.frame("mount")?;
    write.set(true);
    scenario.frame("write from marks")?;
    let first = scenario.last().nodes.first().expect("field");
    assert!(matches!(&first.content, Content::Input { edit, .. } if edit.text.as_ref() == "some text"));
    assert!(first.text_marks.as_ref().is_some_and(|m| !m.fragments.is_empty()));
    scenario.frame("next presentation")?;
    let next = scenario.last().nodes.first().expect("field");
    assert!(matches!(&next.content, Content::Input { edit, .. } if edit.text.as_ref() == "else text"));
    assert!(next.text_marks.as_ref().is_none_or(|m| m.fragments.is_empty()));
    Ok(())
}

#[test]
fn gui_span_click_creates_a_focusable_link_node() {
    let f = frame(text("before ").span(span("link").on_click(|_| {})).span(" after"));
    let link = f
        .nodes
        .iter()
        .enumerate()
        .find(|(i, n)| {
            n.parent == Some(0)
                && f.behaviour(*i)
                    .is_some_and(|b| b.focus.is_some() && b.semantics.role == Some(accesskit::Role::Link))
        })
        .expect("a focusable link child of the paragraph");
    assert_eq!(f.span_bounds("link"), Some(link.1.bounds));
}

#[test]
fn gui_span_unkeyed_identity_follows_the_span_index() {
    let prefix = crate::Signal::new(false);
    let root = crate::text_spans(move || {
        let mut spans = Vec::new();
        if prefix.get() {
            spans.push(span("inserted").on_click(|_| {}));
        }
        spans.push(span(" original").on_click(|_| {}));
        spans
    })
    .into_element();
    let mut tree = LayoutTree::new();
    let (mut motion, mut ts) = (Motion::default(), TextSystem::new());
    let state = UiState::default();
    let before = tree.layout(&root, 400.0, 300.0, &state, &mut motion, &mut ts);
    let old = before
        .nodes
        .iter()
        .find(|n| n.span.is_some())
        .expect("original span")
        .id;
    prefix.set(true);
    let after = tree.layout(&root, 400.0, 300.0, &state, &mut motion, &mut ts);
    let inserted = after.index_of(old).expect("index zero kept its identity");
    assert_eq!(after.span_text(inserted), Some("inserted"));
    assert!(
        after
            .nodes
            .iter()
            .any(|n| n.seg == PathSeg::SpanIndex(1) && n.id != old)
    );
}

fn changed(index: u32, x: f32, repainted: bool) -> Changed {
    Changed {
        index,
        before: Bounds {
            x,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        },
        repainted,
    }
}

/// A log of `n` entries, node `i % 4` each, its box before at `i`.
fn logged(n: u16) -> Changes {
    let mut c = Changes::default();
    c.rebuilt(0);
    c.log
        .extend((0..n).map(|i| changed(u32::from(i % 4), f32::from(i), false)));
    c
}

/// Room for no more than 2 * 0 + 64 entries: a trim of 100 keeps the
/// last 32 and counts 68 dropped.
#[test]
fn a_trim_drops_the_older_half_and_counts_it() {
    let mut c = logged(100);
    let mut at_start = ReadAt::default();
    assert_eq!(c.since(&mut at_start), Since::Rebuilt, "never read: the whole frame");
    let (mut at_dropped, mut before_dropped, mut at_end) = (at_start, at_start, at_start);
    at_dropped.at = 68;
    before_dropped.at = 67;
    at_end.at = 100;
    c.trim(0);
    assert_eq!((c.log.len(), c.end()), (32, 100));
    let Since::Logged(log) = c.since(&mut at_dropped) else {
        panic!("a reader at the first entry kept reads on");
    };
    assert_eq!(log, &c.log[..]);
    assert_eq!(log.first().map(|e| e.before.x), Some(68.0));
    assert_eq!(
        c.since(&mut before_dropped),
        Since::FellBehind,
        "one entry it had not read was dropped"
    );
    assert_eq!(c.since(&mut at_end), Since::Logged(&[]));
    // Each moved to the end.
    assert_eq!(c.since(&mut before_dropped), Since::Logged(&[]));
    assert_eq!(at_dropped.at, 100);
    // The count keeps growing past what the log holds.
    c.log.push(changed(1, 0.0, true));
    assert_eq!(c.end(), 101);
    assert!(matches!(c.since(&mut at_end), Since::Logged([e]) if e.repainted));
}

#[test]
fn a_rebuild_resets_what_was_dropped_and_every_reader() {
    let mut c = logged(100);
    let mut read = ReadAt::default();
    let _ = c.since(&mut read);
    c.trim(0);
    let epoch = c.epoch;
    c.rebuilt(0);
    assert_ne!(c.epoch, epoch);
    assert_eq!((c.log.len(), c.dropped, c.end()), (0, 0, 0));
    assert_eq!(c.since(&mut read), Since::Rebuilt, "indices it held mean nothing");
    c.log.push(changed(0, 0.0, false));
    assert_eq!(c.since(&mut read), Since::Logged(&[changed(0, 0.0, false)]));
}

/// The reader of every change (the frame report's diff) never falls
/// behind: what
/// a trim drops before it read it is kept for it, a node's first box
/// before and whether any entry repainted it.
#[test]
fn what_a_trim_drops_unread_is_kept_for_the_reader_of_every_change() {
    let mut c = logged(10);
    let mut got = Vec::new();
    assert!(!c.unread(&mut got), "its first read compares the whole frame");
    assert!(c.unread(&mut got) && got.is_empty());
    c.log
        .extend((10..100_u16).map(|i| changed(u32::from(i % 4), f32::from(i), i == 50)));
    c.trim(0);
    assert!(c.unread(&mut got));
    // The 58 dropped since it read (10..68), one per node, then the log.
    let (kept, log) = got.split_at(4);
    assert_eq!(
        kept,
        [
            changed(0, 12.0, false),
            changed(1, 13.0, false),
            changed(2, 10.0, true),
            changed(3, 11.0, false)
        ]
    );
    assert_eq!(log, &c.log[..]);
    // What it read is not kept again.
    c.log.extend((100..200_u16).map(|i| changed(5, f32::from(i), false)));
    c.trim(0);
    assert!(c.unread(&mut got));
    assert_eq!(got.first(), Some(&changed(5, 100.0, false)));
    assert_eq!(got.len(), 1 + 32);
    // A rebuild from node 3 on keeps what was written before it.
    c.log.push(changed(1, 7.0, true));
    c.log.push(changed(3, 8.0, true));
    c.rebuilt(3);
    assert!(c.unread(&mut got));
    assert_eq!(got, [changed(1, 7.0, true)]);
}

/// Pass 0 writes nodes in place; pass 1 rebuilds from a node before
/// them, and pass 2 from one before that (the kept nodes merged): what
/// is kept is the frame as painted, each node's first box before, and
/// the one repainted marked so.
#[test]
fn a_rebuild_keeps_the_nodes_as_painted_not_as_earlier_passes_wrote_them() {
    let mut f = frame(div().children((0..8).map(|_| div().size(10.0))));
    let mut got = Vec::new();
    // Painted: the frame report read it.
    let _ = f.changes.unread(&mut got);
    f.before = None;
    let painted = f.nodes.clone();
    let len = f.nodes.len();
    assert!(len >= 8);
    let at = |x: f32| Bounds {
        x,
        y: 0.0,
        width: 10.0,
        height: 10.0,
    };
    // Pass 0: node 7 moved twice (its first box before counts), node 5
    // repainted, node 3 moved.
    for (index, x, repainted) in [
        (7_usize, 50.0, false),
        (7, 60.0, false),
        (5, -1.0, true),
        (3, 40.0, false),
    ] {
        let n = &mut f.nodes[index];
        f.changes.log.push(Changed {
            index: u32::try_from(index).expect("small"),
            before: n.bounds,
            repainted,
        });
        if x >= 0.0 {
            n.bounds = at(x);
        }
    }
    let written = f.nodes.clone();
    // Pass 1 rebuilds from 4, writing the nodes as they are now.
    LayoutTree::rebuild_from(&mut f, 4);
    f.nodes.extend_from_slice(&written[4..]);
    f.changes.rebuilt(4);
    // Pass 2 rebuilds from 2.
    LayoutTree::rebuild_from(&mut f, 2);
    f.nodes.extend_from_slice(&written[2..]);
    f.changes.rebuilt(2);
    let before = f.before.take().expect("kept");
    assert_eq!(before.at, 2);
    assert_eq!(
        before.nodes.iter().map(|n| n.bounds).collect::<Vec<_>>(),
        painted[2..].iter().map(|n| n.bounds).collect::<Vec<_>>(),
        "as painted"
    );
    assert_eq!(before.repainted, [5 - 2]);
    // Nothing written in place stays to read: the kept nodes hold it.
    assert!(f.changes.unread(&mut got) && got.is_empty());
    let d = before.diff(&f);
    let changed: Vec<(Bounds, Bounds, bool)> = d
        .changes
        .iter()
        .filter_map(|c| match c.change {
            crate::inspect::Change::Updated {
                before,
                after,
                repainted,
            } => Some((before, after, repainted)),
            _ => None,
        })
        .collect();
    assert_eq!(d.changes.len(), 3, "{d}");
    assert_eq!(order(&f, &d), [3, 5, 7], "in tree order: {d}");
    assert!(changed.contains(&(painted[7].bounds, at(60.0), false)), "{d}");
    assert!(changed.contains(&(painted[3].bounds, at(40.0), false)), "{d}");
    assert!(changed.contains(&(painted[5].bounds, painted[5].bounds, true)), "{d}");
}

/// A frame of eight boxes the frame report has read (painted), as
/// painted: what the tests of a rebuild's undo start from.
fn painted_frame() -> (Frame, Vec<FrameNode>) {
    let mut f = frame(div().children((0..8).map(|_| div().size(10.0))));
    let _ = f.changes.unread(&mut Vec::new());
    f.before = None;
    let painted = f.nodes.clone();
    assert!(painted.len() >= 9);
    (f, painted)
}

/// A pass writes node `index` in place: its box to `x` (none when
/// `x` is negative), logged with its box before.
fn write_at(f: &mut Frame, index: usize, x: f32, repainted: bool) {
    let n = &mut f.nodes[index];
    f.changes.log.push(Changed {
        index: u32::try_from(index).expect("small"),
        before: n.bounds,
        repainted,
    });
    if x >= 0.0 {
        n.bounds.x = x;
    }
}

/// A pass rebuilds the frame from `start`, writing its nodes as `now`.
fn rebuild_as(f: &mut Frame, start: usize, now: &[FrameNode]) {
    LayoutTree::rebuild_from(f, start);
    f.nodes.extend_from_slice(&now[start..]);
    f.changes.rebuilt(start);
}

/// The order of the changed nodes in `d`, by index in `f`: each
/// change is of a node still in `f` (one that went has no index; see
/// the removal test for those).
fn order(f: &Frame, d: &crate::inspect::LayoutDiff) -> Vec<usize> {
    d.changes
        .iter()
        .map(|c| {
            f.nodes
                .iter()
                .position(|n| n.id == c.id)
                .unwrap_or_else(|| panic!("{:?} is not in the frame: {d}", c.id))
        })
        .collect()
}

/// A write the frame report read before the rebuild is part of the
/// frame as painted: the rebuild undoes only what came after it.
#[test]
fn a_rebuild_does_not_undo_what_the_report_already_read() {
    let (mut f, painted) = painted_frame();
    write_at(&mut f, 5, 50.0, false);
    // Painted again: the report read the move.
    let mut got = Vec::new();
    assert!(f.changes.unread(&mut got) && got.len() == 1);
    write_at(&mut f, 6, 60.0, true);
    let now = f.nodes.clone();
    rebuild_as(&mut f, 4, &now);
    let before = f.before.take().expect("kept");
    assert_eq!(before.nodes[5 - 4].bounds.x, 50.0, "read: as painted, moved");
    assert_eq!(before.nodes[6 - 4].bounds, painted[6].bounds, "unread: undone");
    assert_eq!(before.repainted, [6 - 4]);
    let d = before.diff(&f);
    assert_eq!(order(&f, &d), [6], "{d}");
}

/// A trim folds the writes the report had not read; a rebuild in the
/// same frame undoes them from what it folded.
#[test]
fn a_rebuild_after_a_trim_undoes_what_the_trim_folded() {
    let (mut f, painted) = painted_frame();
    write_at(&mut f, 5, 50.0, false);
    write_at(&mut f, 7, -1.0, true);
    write_at(&mut f, 5, 55.0, false);
    // Enough writes (each leaving node 1 where it was) that a trim
    // drops those above.
    for _ in 0..(2 * f.nodes.len() + 64) {
        write_at(&mut f, 1, -1.0, false);
    }
    f.changes.trim(f.nodes.len());
    assert!(f.changes.dropped >= 3, "the trim dropped them");
    assert!(f.changes.log.iter().all(|c| c.index == 1));
    let now = f.nodes.clone();
    rebuild_as(&mut f, 4, &now);
    let before = f.before.take().expect("kept");
    assert_eq!(before.nodes[5 - 4].bounds, painted[5].bounds, "its first box before");
    assert_eq!(before.repainted, [7 - 4]);
    let d = before.diff(&f);
    assert_eq!(order(&f, &d), [5, 7], "in tree order: {d}");
}

/// Between two rebuilds, from A then from S before it, passes write in
/// place: the second undoes the writes into [S, A), and ignores those
/// into nodes from A on, which the first kept as painted.
#[test]
fn a_second_rebuild_undoes_only_writes_into_what_it_newly_keeps() {
    let (mut f, painted) = painted_frame();
    let (s, a) = (2, 5);
    let now = f.nodes.clone();
    rebuild_as(&mut f, a, &now);
    write_at(&mut f, 3, 30.0, false);
    write_at(&mut f, 3, 35.0, false);
    write_at(&mut f, 4, -1.0, true);
    write_at(&mut f, 6, 60.0, true);
    write_at(&mut f, 7, 70.0, false);
    let now = f.nodes.clone();
    rebuild_as(&mut f, s, &now);
    let before = f.before.take().expect("kept");
    assert_eq!(before.at, s);
    assert_eq!(
        before.nodes.iter().map(|n| n.bounds).collect::<Vec<_>>(),
        painted[s..].iter().map(|n| n.bounds).collect::<Vec<_>>(),
        "as painted"
    );
    assert_eq!(before.repainted, [4 - s], "node 6's write ignored");
    let d = before.diff(&f);
    assert_eq!(order(&f, &d), [3, 4, 6, 7], "in tree order: {d}");
}

/// A rebuild that drops a marked node and reorders keyed ones: every
/// change, removals included, in tree order then gone, each once; the
/// marked node that went shows only as removed.
#[test]
fn a_rebuild_reports_a_removal_beside_a_keyed_reorder_once_each() {
    use crate::inspect::Change;
    let mut f = frame(div().children((0..8).map(|k| div().key(key_of(&format!("c{k}"))).size(10.0))));
    let _ = f.changes.unread(&mut Vec::new());
    f.before = None;
    // Child `k` of the root lies at node `k + 1`.
    let child = |k: usize| k + 1;
    for k in 0..8 {
        let key = key_of(&format!("c{k}"));
        assert_eq!(f.nodes[child(k)].seg, PathSeg::Key(key));
    }
    // Painted, then c2 and c5 repainted in place.
    write_at(&mut f, child(2), -1.0, true);
    write_at(&mut f, child(5), -1.0, true);
    let painted = f.nodes.clone();
    // Rebuilt without c5, c1 and c3 swapped: each takes the box of
    // the place it lands in.
    let landed = [0, child(0), child(3), child(2), child(1), child(4), child(6), child(7)];
    let now: Vec<FrameNode> = landed
        .iter()
        .enumerate()
        .map(|(at, &k)| FrameNode {
            span: None,
            acting_text: false,
            bounds: painted[at].bounds,
            ..painted[k].clone()
        })
        .collect();
    rebuild_as(&mut f, 1, &now);
    let before = f.before.take().expect("kept");
    assert_eq!(before.repainted, [child(2) - 1, child(5) - 1]);
    let d = before.diff(&f);
    let got: Vec<(NodeId, Change)> = d.changes.iter().map(|c| (c.id, c.change.clone())).collect();
    let path = |k: usize| painted[child(k)].id;
    let bounds = |at: usize| painted[at].bounds;
    let moved = |k: usize, to: usize| Change::Updated {
        before: bounds(child(k)),
        after: bounds(to),
        repainted: false,
    };
    let expected = vec![
        (path(3), moved(3, child(1))),
        (
            path(2),
            Change::Updated {
                before: bounds(child(2)),
                after: bounds(child(2)),
                repainted: true,
            },
        ),
        (path(1), moved(1, child(3))),
        (path(6), moved(6, child(5))),
        (path(7), moved(7, child(6))),
        (
            path(5),
            Change::Removed {
                before: bounds(child(5)),
            },
        ),
    ];
    assert_eq!(got, expected, "{d}");
}

/// A binding that panics leaves no tracker subscribed: what held its
/// trackers drops while the thread unwinds, and disposes them then.
#[test]
fn trackers_dropped_while_unwinding_leave_the_graph() {
    let marks: Marks = Rc::default();
    let read = crate::reactive::Signal::new(1_u32);
    let before = crate::reactive::graph();
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut tracked: Tracked<dyn Fn() -> u32, u32> = Tracked::new(&marks, 0);
        let f: Rc<dyn Fn() -> u32> = Rc::new(move || read.get());
        let _ = tracked.get(&f, || f());
        let mut d = div().width(move || f32::from(u16::try_from(read.get()).unwrap_or(0)));
        let (style, bindings) = d.style_and_bindings();
        let ops = Rc::clone(bindings.and_then(|b| b.ops()).expect("bound"));
        let mut sb = binding::StyleBinding::new(&marks, 0);
        let _ = sb.get(&ops, style, &[]);
        std::panic::panic_any("a binding panicked");
    }));
    assert!(unwound.is_err());
    let after = crate::reactive::graph();
    assert_eq!(after.renders, before.renders, "both trackers left the graph");
    assert_eq!(after.subscriptions, before.subscriptions, "and their reads with them");
    read.set(2);
    assert!(marks.with(Vec::is_empty), "a write marks no node");
}

/// Children hidden by a source stay retained offstage, each keeping its
/// own registration (K4e r3: nothing is handed to the parent): the parent
/// resolved again resolves none of them, and the source shows them, the
/// nodes they were.
#[test]
fn hidden_children_keep_their_own_sources_and_come_back() {
    let (tick, shown) = (
        crate::reactive::Signal::new(0.0_f32),
        crate::reactive::Signal::new(false),
    );
    let hidden = |name: &'static str| {
        div()
            .named(name)
            .size(10.0)
            .display(shown.map(|on| if *on { Display::Block } else { Display::None }))
    };
    let root = div()
        .width(move || 100.0 + tick.get())
        .child(hidden("one"))
        .child(hidden("two"))
        .into_element();
    let mut tree = LayoutTree::new();
    let (mut motion, mut ts) = (Motion::default(), TextSystem::new());
    lay(&mut tree, &root, &mut motion, &mut ts);
    // The second mount of `shown` made its hub and woke the first to move
    // in (value::source, `join`): that one resolve is the source's, once.
    lay(&mut tree, &root, &mut motion, &mut ts);
    let arena = tree.extras.len();
    for k in 2..6_u8 {
        tick.set(f32::from(k));
        lay(&mut tree, &root, &mut motion, &mut ts);
        assert_eq!(tree.visits().resolved, 1, "resolve {k}: the parent alone");
        assert_eq!(tree.extras.len(), arena, "resolve {k}: nothing built");
    }
    shown.set(true);
    let f = lay(&mut tree, &root, &mut motion, &mut ts);
    assert!(f.nodes.iter().any(|n| n.name == Some("one")) && f.nodes.iter().any(|n| n.name == Some("two")));
    assert_eq!(tree.extras.len(), arena, "shown: nothing built");
}

/// Lay `root` out on `tree`, live; the widths of the nodes named `names`.
fn widths<const N: usize>(tree: &mut LayoutTree, root: &Element, names: [&str; N]) -> [f32; N] {
    let mut ts = TextSystem::new();
    let f = tree.layout(root, 400.0, 300.0, &UiState::default(), &mut Motion::default(), &mut ts);
    names.map(|n| find(f, n).bounds.width)
}

#[test]
fn intrinsic_flags_invalidate_the_warm_ancestors() {
    let mut tree = LayoutTree::new();
    for mark in [false, true, false] {
        let label = text("Invalid").tracking(0.013).named("label");
        let label = if mark { label.width_rounds_up() } else { label };
        let header = div().padding_x(3.0).child(div().width(210.0));
        let header = if mark { header.width_ignores_content() } else { header };
        let element = div()
            .child(div().named("select").width(Length::FitContent).child(label))
            .child(
                div()
                    .named("card")
                    .width(Length::FitContent)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(header)
                    .child(div().width(120.0)),
            )
            .into_element();
        let warm = widths(&mut tree, &element, ["select", "card"]);
        let cold = widths(&mut LayoutTree::new(), &element, ["select", "card"]);
        assert_eq!(warm, cold, "mark {mark}");
        assert_eq!(warm[1], if mark { 120.0 } else { 216.0 });
        if mark {
            assert_eq!(warm[0], warm[0].ceil());
        } else {
            assert_ne!(warm[0], warm[0].ceil());
        }
    }
}

#[test]
fn intrinsic_flags_keep_block_stretch_and_typed_fill() {
    let child = || {
        div()
            .width_ignores_content()
            .padding_x(5.0)
            .child(div().width(pct(100.0)).height(30.0).named("inside"))
    };
    for root in [
        div().width(110.0).child(child().named("contained")),
        crate::column(|lay| {
            lay.fill(1.0, child().named("contained"));
        })
        .width(110.0)
        .height(90.0),
    ] {
        let frame = frame(div().child(root));
        assert_eq!(find(&frame, "contained").bounds.width, 110.0);
        assert_eq!(find(&frame, "inside").bounds.width, 100.0);
        assert_eq!(find(&frame, "inside").bounds.height, 30.0);
    }
    for root in [
        div().width(Length::FitContent).child(child().child(div().width(90.0))),
        crate::row(|lay| {
            lay.hug(child().child(div().width(90.0)));
        })
        .width(Length::FitContent),
    ] {
        let frame = frame(div().child(root.named("fit")));
        assert_eq!(find(&frame, "fit").bounds.width, 10.0);
    }
}

#[test]
fn intrinsic_flags_apply_to_atomic_inlines() {
    let paragraph = text(" ")
        .child(
            div()
                .width_ignores_content()
                .padding_x(5.0)
                .border(2.0)
                .named("contained")
                .child(div().width(90.0).height(12.0)),
        )
        .width(Length::FitContent);
    let frame = frame(div().child(paragraph));
    let bounds = find(&frame, "contained").bounds;
    assert_eq!((bounds.width, bounds.height), (14.0, 16.0));
}

#[test]
fn intrinsic_flags_keep_the_width_transferred_from_a_definite_height() -> Result<(), crate::ScenarioError> {
    let mut scene = crate::Scenario::measuring(
        || {
            div().child(
                text(" ").child(
                    div()
                        .named("contained")
                        .width_ignores_content()
                        .height(20.0)
                        .aspect_ratio(2.0)
                        .child(div().width(120.0)),
                ),
            )
        },
        400,
        120,
        1.0,
    )?;
    scene.settle()?;
    assert_eq!(find(scene.last(), "contained").bounds.width, 40.0);
    Ok(())
}

#[test]
fn intrinsic_flags_keep_width_constraints_transferred_from_height_limits() -> Result<(), crate::ScenarioError> {
    let mut scene = crate::Scenario::measuring(
        || {
            div().child(
                text(" ").child(
                    div()
                        .named("contained")
                        .display(Display::Flex)
                        .width_ignores_content()
                        .min_height(20.0)
                        .max_height(20.0)
                        .aspect_ratio(2.0)
                        .child(div().width(120.0)),
                ),
            )
        },
        400,
        120,
        1.0,
    )?;
    scene.settle()?;
    assert_eq!(find(scene.last(), "contained").bounds.width, 40.0);
    Ok(())
}

/// Two nodes, one bound setter: one width closure cloned onto both.
fn twins(w: crate::reactive::Signal<f32>) -> Element {
    let bound = div().height(10.0).width(move || w.get());
    div()
        .child(bound.clone().named("a"))
        .child(bound.named("b"))
        .into_element()
}

/// One bound setter cloned onto two nodes: each node keeps what the
/// closure gave there, so each gets its first write and every change
/// after, whichever runs first.
#[test]
fn one_binding_on_two_nodes_writes_each_its_first_and_later_values() {
    let w = crate::reactive::Signal::new(40.0_f32);
    let root = twins(w);
    let mut tree = LayoutTree::new();
    assert_eq!(widths(&mut tree, &root, ["a", "b"]), [40.0, 40.0], "both first writes");
    for v in [60.0, 80.0, 60.0] {
        w.set(v);
        assert_eq!(widths(&mut tree, &root, ["a", "b"]), [v, v], "both take {v}");
    }
}

/// A cold build (the cold check, a fork: a tree of its own) runs the
/// same bound setters the live tree mounted, and leaves what the live
/// nodes last gave as it was: the live tree still sees the change.
#[test]
fn a_cold_build_of_the_same_bindings_leaves_the_live_ones_as_they_were() {
    let w = crate::reactive::Signal::new(40.0_f32);
    let root = twins(w);
    let mut live = LayoutTree::new();
    assert_eq!(widths(&mut live, &root, ["a", "b"]), [40.0, 40.0]);
    w.set(70.0);
    let mut ts = TextSystem::new();
    let cold = layout(
        &root,
        400.0,
        300.0,
        &UiState::default(),
        &mut Motion::default(),
        &mut ts,
    );
    assert_eq!(find(&cold, "a").bounds.width, 70.0, "the cold build runs them");
    assert_eq!(
        widths(&mut live, &root, ["a", "b"]),
        [70.0, 70.0],
        "the live nodes write the change they had not seen"
    );
}

/// A bound setter's or bound text's closure that panics in a cold build
/// (its tree dropped while the panic unwinds) leaves no tracker in the
/// graph and no read subscribed.
#[test]
fn a_binding_that_panics_leaves_no_tracker_subscribed() {
    on_its_own_thread(a_binding_that_panics_leaves_no_tracker_subscribed_here);
}

fn a_binding_that_panics_leaves_no_tracker_subscribed_here() {
    let read = crate::reactive::Signal::new(1_u32);
    let style = move || -> Element {
        div()
            .width(move || {
                if read.get() > 0 {
                    std::panic::panic_any("a binding panicked");
                }
                10.0
            })
            .into_element()
    };
    let content = move || -> Element {
        crate::element::text_bound(move || {
            if read.get() > 0 {
                std::panic::panic_any("a binding panicked");
            }
            String::new()
        })
        .into_element()
    };
    for root in [style(), content()] {
        let before = crate::reactive::graph();
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| frame(root)));
        assert!(unwound.is_err(), "the closure panicked");
        let after = crate::reactive::graph();
        assert_eq!(after.renders, before.renders, "its trackers left the graph");
        assert_eq!(after.subscriptions, before.subscriptions, "and their reads with them");
    }
}

/// A retained node whose only bound setter is replaced by a fixed value
/// drops its trackers: a write to what the old closure read asks for no
/// resolve.
#[test]
fn a_node_whose_last_binding_went_reads_nothing() {
    let w = crate::reactive::Signal::new(40.0_f32);
    let mut tree = LayoutTree::new();
    let bound = div()
        .child(div().named("a").height(10.0).width(move || w.get()))
        .into_element();
    assert_eq!(widths(&mut tree, &bound, ["a"]), [40.0]);
    let fixed = div().child(div().named("a").height(10.0).width(50.0)).into_element();
    assert_eq!(widths(&mut tree, &fixed, ["a"]), [50.0]);
    w.set(60.0);
    assert!(tree.marks.with(Vec::is_empty), "the old closure's read marks nothing");
}

/// A closure that gives a constant, as a component built again gives it:
/// the same closure type each time, another value.
fn constant(x: f32) -> impl Fn() -> f32 {
    move || x
}

/// Built again with another closure of the same setter, no signal
/// written: the node's mount takes the new closure and runs it.
#[test]
fn a_binding_built_again_runs_its_new_closure() {
    let mut tree = LayoutTree::new();
    let built = |x| {
        div()
            .child(div().named("a").height(10.0).width(constant(x)))
            .into_element()
    };
    assert_eq!(widths(&mut tree, &built(10.0), ["a"]), [10.0]);
    assert_eq!(widths(&mut tree, &built(20.0), ["a"]), [20.0]);
}

/// A pass over a retained tree that panics in one node's binding leaves
/// the tree as a new one: tried again on the same tree, it holds the
/// trackers and reads a fresh tree holds, no more, and shows the values
/// as they are now.
#[test]
fn a_pass_that_panics_leaves_the_tree_as_a_fresh_one() {
    on_its_own_thread(|| {
        let w = crate::reactive::Signal::new(10.0_f32);
        let boom = crate::reactive::Signal::new(false);
        let root = div()
            .children(["a", "b", "c"].into_iter().enumerate().map(move |(i, n)| {
                div().named(n).height(10.0).width(move || {
                    if i == 1 && boom.get() {
                        std::panic::panic_any("a binding panicked");
                    }
                    w.get() + i as f32
                })
            }))
            .into_element();
        let at_start = crate::reactive::graph();
        let held = |g: crate::reactive::Graph| (g.renders - at_start.renders, g.subscriptions - at_start.subscriptions);
        let (mut motion, mut ts) = (Motion::default(), TextSystem::new());
        let names = |f: &Frame| ["a", "b", "c"].map(|n| find(f, n).bounds.width);
        let fresh = {
            let mut t = LayoutTree::new();
            assert_eq!(names(lay(&mut t, &root, &mut motion, &mut ts)), [10.0, 11.0, 12.0]);
            held(crate::reactive::graph())
        };
        let mut tree = LayoutTree::new();
        assert_eq!(names(lay(&mut tree, &root, &mut motion, &mut ts)), [10.0, 11.0, 12.0]);
        w.set(15.0);
        boom.set(true);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            lay(&mut tree, &root, &mut motion, &mut ts);
        }));
        assert!(unwound.is_err(), "the pass panicked");
        boom.set(false);
        w.set(20.0);
        assert_eq!(names(lay(&mut tree, &root, &mut motion, &mut ts)), [20.0, 21.0, 22.0]);
        assert_eq!(
            held(crate::reactive::graph()),
            fresh,
            "trackers and reads as a fresh tree's"
        );
    });
}

/// Run `f` on a thread of its own: its own reactive graph, so what it
/// counts is its own whatever ran on the test's thread before.
fn on_its_own_thread(f: impl FnOnce() + Send + 'static) {
    if let Err(panic) = std::thread::spawn(f).join() {
        std::panic::resume_unwind(panic);
    }
}

/// Lay `root` out on `tree` with `motion` and `ts`, kept across passes as a
/// window keeps them.
fn lay<'t>(tree: &'t mut LayoutTree, root: &Element, motion: &mut Motion, ts: &mut TextSystem) -> &'t Frame {
    tree.layout(root, 400.0, 300.0, &UiState::default(), motion, ts)
}

/// A node with a transition removed in a pass that panics: the motion
/// kept across the panic and the retry holds no state for it after.
#[test]
fn a_pass_that_panics_leaves_motion_nothing_of_the_nodes_it_dropped() {
    on_its_own_thread(|| {
        let boom = crate::reactive::Signal::new(false);
        let root = |moving: bool| {
            let d = div().child(div().named("b").height(10.0).width(move || {
                if boom.get() {
                    std::panic::panic_any("a binding panicked");
                }
                10.0
            }));
            if moving {
                d.child(
                    div()
                        .named("m")
                        .size(10.0)
                        .transition(Properties::BACKGROUND)
                        .background(Color::BLACK),
                )
                .into_element()
            } else {
                d.into_element()
            }
        };
        let (mut motion, mut ts) = (Motion::default(), TextSystem::new());
        let mut tree = LayoutTree::new();
        lay(&mut tree, &root(true), &mut motion, &mut ts);
        assert_eq!(motion.kept().count(), 1, "the moving node has a state");
        boom.set(true);
        let gone = root(false);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            lay(&mut tree, &gone, &mut motion, &mut ts);
        }));
        assert!(unwound.is_err(), "the pass panicked");
        boom.set(false);
        lay(&mut tree, &gone, &mut motion, &mut ts);
        assert_eq!(motion.kept().count(), 0, "the node that went left no state behind");
    });
}

/// Two sibling layers, B opened before A: after a pass that panics, the
/// retry paints them in the order they opened, B under A, not in tree
/// order.
#[test]
fn a_pass_that_panics_keeps_the_order_its_layers_opened_in() {
    on_its_own_thread(|| {
        let boom = crate::reactive::Signal::new(false);
        let layer = |name: &'static str| {
            deferred(
                Positioning::Anchored {
                    side: Side::Bottom,
                    align: SideAlign::Start,
                    offset: 0.0,
                    match_width: false,
                    fit_height: false,
                },
                div().named(name).width(20.0).height(20.0),
            )
        };
        let root = move |a: bool| {
            let holder = |open: bool, name| {
                let d = div().width(40.0).height(20.0);
                if open { d.child(layer(name)) } else { d }
            };
            div()
                .width(move || {
                    if boom.get() {
                        std::panic::panic_any("a binding panicked");
                    }
                    200.0
                })
                .child(holder(a, "a"))
                .child(holder(true, "b"))
                .into_element()
        };
        let (mut motion, mut ts) = (Motion::default(), TextSystem::new());
        let mut tree = LayoutTree::new();
        let layers = |f: &Frame| (find(f, "a").layer, find(f, "b").layer);
        lay(&mut tree, &root(false), &mut motion, &mut ts);
        let both = root(true);
        assert_eq!(
            layers(lay(&mut tree, &both, &mut motion, &mut ts)),
            (2, 1),
            "B opened first"
        );
        boom.set(true);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            lay(&mut tree, &both, &mut motion, &mut ts);
        }));
        assert!(unwound.is_err(), "the pass panicked");
        boom.set(false);
        assert_eq!(
            layers(lay(&mut tree, &both, &mut motion, &mut ts)),
            (2, 1),
            "still B under A"
        );
    });
}

/// A closure that panicked after reading a signal, whose write is then
/// no longer bound (the node keeps another binding): its tracker reads
/// nothing, so a write to that signal asks for no resolve.
#[test]
fn a_binding_that_panicked_then_went_reads_nothing() {
    on_its_own_thread(|| {
        let marks: Marks = Rc::default();
        let w = crate::reactive::Signal::new(10.0_f32);
        let mut before = div().opacity(move || 0.5).width(move || -> f32 {
            if w.get() > 0.0 {
                std::panic::panic_any("a binding panicked");
            }
            0.0
        });
        let mut after = div().opacity(move || 0.5);
        let ops = |d: &mut crate::element::Div| {
            let (style, b) = d.style_and_bindings();
            (style.clone(), Rc::clone(b.and_then(|b| b.ops()).expect("bound")))
        };
        let ((s1, o1), (s2, o2)) = (ops(&mut before), ops(&mut after));
        let mut sb = binding::StyleBinding::new(&marks, 0);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sb.get(&o1, &s1, &[])));
        assert!(unwound.is_err(), "the width's closure panicked");
        sb.get(&o2, &s2, &[]);
        marks.with_mut(Vec::clear);
        w.set(20.0);
        assert!(marks.with(Vec::is_empty), "what the closure read marks nothing");
    });
}

/// A bound setter's closure, or a restyle replayed after it, that
/// panicked runs again at the next resolve, no signal written since: what
/// it half did is not kept.
#[test]
fn a_binding_or_restyle_that_panicked_runs_again_at_the_next_resolve() {
    use std::cell::Cell;
    for restyle in [false, true] {
        let marks: Marks = Rc::default();
        let w = crate::reactive::Signal::new(10.0_f32);
        let boom = Rc::new(Cell::new(false));
        let (in_binding, in_restyle) = (Rc::clone(&boom), Rc::clone(&boom));
        let mut d = div().width(move || {
            if !restyle && in_binding.get() {
                std::panic::panic_any("a binding panicked");
            }
            w.get()
        });
        let (style, bindings) = d.style_and_bindings();
        let bindings = bindings.expect("a node keeps bindings");
        if restyle {
            assert!(bindings.restyle(Rc::new(move |s: Style| {
                if in_restyle.get() {
                    std::panic::panic_any("a restyle panicked");
                }
                s
            })));
        }
        let ops = Rc::clone(bindings.ops().expect("bound"));
        let resolved = || {
            let mut s = style.clone();
            bindings.apply_to(&mut s);
            s
        };
        let mut sb = binding::StyleBinding::new(&marks, 0);
        assert!(sb.get(&ops, style, &[]) == resolved());
        w.set(20.0);
        boom.set(true);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sb.get(&ops, style, &[])));
        assert!(unwound.is_err(), "it panicked");
        boom.set(false);
        assert!(
            sb.get(&ops, style, &[]) == resolved(),
            "the width as it is now (restyle: {restyle})"
        );
    }
}

#[test]
fn flex_row_places_children_side_by_side_with_gap() {
    let f = frame(
        div()
            .display(Display::Flex)
            .gap(8.0)
            .padding(16.0)
            .child(div().named("a").size(40.0))
            .child(div().named("b").size(40.0)),
    );
    let (a, b) = (find(&f, "a").bounds, find(&f, "b").bounds);
    assert_eq!((a.x, a.y, a.width), (16.0, 16.0, 40.0));
    assert_eq!(b.x, 64.0, "40px box + 8px gap after the first");
}

#[test]
fn text_wraps_inside_a_narrow_box() {
    let f = frame(div().child(div().named("box").width(60.0).child(text("several words that wrap"))));
    let b = find(&f, "box").bounds;
    assert!(b.height >= 48.0, "at least two 24px lines: {b}");
}

#[test]
fn a_flex_item_shrinks_to_its_widest_word_and_no_further() {
    let f = frame(
        div().child(
            div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .width(20.0)
                .child(div().named("prefix").child(text("https://")))
                .child(div().named("rest").flex(Flex::grow(1.0))),
        ),
    );
    let b = find(&f, "prefix").bounds;
    assert!(b.width > 20.0, "as wide as the word, overflowing: {b}");
    assert_eq!(b.height, 24.0, "the word on one line: {b}");
}

#[test]
fn a_deferred_layer_opens_below_its_anchor_and_stays_on_screen() {
    let f = frame(
        div().padding(8.0).child(
            div()
                .named("anchor")
                .margin_left(320.0)
                .width(60.0)
                .height(20.0)
                .child(deferred(
                    Positioning::Anchored {
                        side: Side::Bottom,
                        align: SideAlign::Start,
                        offset: 4.0,
                        match_width: false,
                        fit_height: false,
                    },
                    div().named("menu").width(200.0).height(50.0),
                )),
        ),
    );
    let anchor = find(&f, "anchor").bounds;
    let menu = find(&f, "menu");
    assert_eq!(menu.layer, 1);
    assert_eq!(menu.bounds.y, anchor.bottom() + 4.0);
    assert_eq!(
        menu.bounds.right(),
        400.0 - EDGE_MARGIN,
        "pushed back inside the window"
    );
}

#[test]
fn a_scroll_offset_is_set_in_constant_work_however_many_paths_are_kept() {
    let mut state = UiState::default();
    let id = |i: u32| crate::geometry::NodeId::live(i);
    for i in 0..1_000 {
        state.set_scroll(id(i), units2((0.0, 1.0)));
    }
    let before = state.scroll.visited;
    state.set_scroll(id(500), units2((0.0, 20.0)));
    state.set_scroll(id(500), units2((0.0, 30.0)));
    assert_eq!(state.scroll.visited - before, 2, "one entry a write");
    assert_eq!(state.scroll.get(&id(500)), Some(&units2((0.0, 30.0))));
    assert_eq!(state.scroll.ids().count(), 1_000, "one entry a node");
}

/// A layout pass places the scroll writes since the last pass, and
/// only those: one change among 1,000 remembered offsets is one entry.
#[test]
fn a_pass_places_only_the_scrolls_written_since_the_last() {
    let mut state = UiState::default();
    let mut ts = TextSystem::new();
    let el = div()
        .child(
            div()
                .named("list")
                .height(100.0)
                .overflow_y(Overflow::Scroll)
                .children((0..10).map(|_| div().height(40.0))),
        )
        .into_element();
    let mut tree = LayoutTree::new();
    tree.layout(&el, 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    let list = find(tree.frame(), "list").id;
    for i in 0..999 {
        state.set_scroll(crate::geometry::NodeId::live(10_000 + i), units2((0.0, 1.0)));
    }
    state.set_scroll(list, units2((0.0, 10.0)));
    tree.layout(&el, 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    assert_eq!(state.scroll.logged(), 0, "the pass took the log");
    let before = tree.scroll_marked;
    for i in 0..10_000_u16 {
        state.set_scroll(list, units2((0.0, f32::from(i % 300))));
    }
    state.set_scroll(list, units2((0.0, 50.0)));
    assert_eq!(state.scroll.logged(), 1, "one path written, one entry");
    tree.layout(&el, 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    assert_eq!(tree.scroll_marked - before, 1, "one placement for it");
    let offset = find(tree.frame(), "list").scroll.map(|s| s.offset.1);
    assert_eq!(offset, Some(50.0), "and it is placed");
}

/// Driven by the public API alone, a frame at a time, the window's
/// input and layout keep the scroll log bounded: each pass takes it.
#[test]
fn ten_thousand_scrolled_frames_leave_the_scroll_log_bounded() {
    let mut ui = crate::interact::InputState::default();
    let mut ts = TextSystem::new();
    let el = div()
        .child(
            div()
                .named("list")
                .height(100.0)
                .overflow_y(Overflow::Scroll)
                .children((0..10).map(|_| div().height(40.0))),
        )
        .into_element();
    let mut tree = LayoutTree::new();
    tree.layout(&el, 400.0, 300.0, ui.state(), &mut Motion::default(), &mut ts);
    for k in 0..10_000_u32 {
        let step = crate::compositor::WheelStep {
            point: (50.0, 50.0),
            time: u64::from(k % 1000) * 1_000_000_000,
            ..crate::compositor::WheelStep::default()
        };
        let dy = if k % 2 == 0 { 30.0 } else { -30.0 };
        ui.wheel_at(tree.frame(), step, (0.0, dy), None);
        tree.layout(&el, 400.0, 300.0, ui.state(), &mut Motion::default(), &mut ts);
        assert!(ui.state().scroll.logged() == 0, "frame {k}: the pass took the log");
        if k == 0 {
            let offset = find(tree.frame(), "list").scroll.map(|s| s.offset.1);
            assert_eq!(offset, Some(30.0), "the wheel scrolls it");
        }
    }
    let offset = find(tree.frame(), "list").scroll.map(|s| s.offset.1);
    assert_eq!(offset, Some(0.0), "it did scroll, back and forth");
}

#[test]
fn scrolled_children_move_up_and_are_clipped() {
    let mut state = UiState::default();
    let mut ts = TextSystem::new();
    let tree = || {
        div()
            .child(
                div()
                    .named("list")
                    .height(100.0)
                    .overflow_y(Overflow::Scroll)
                    .overflow_x(Overflow::Hidden)
                    .children((0..10).map(|i| div().named(if i == 0 { "first" } else { "item" }).height(40.0))),
            )
            .into_element()
    };
    let before = layout(&tree(), 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    let id = find(&before, "list").id;
    state.scroll.insert(id, units2((0.0, 1000.0)));
    let after = layout(&tree(), 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    let list = find(&after, "list");
    assert_eq!(list.scroll.map(|s| s.offset.1), Some(300.0), "clamped to 400 - 100");
    assert_eq!(find(&after, "first").bounds.y, -300.0);
    assert_eq!(find(&after, "first").clip, Some(list.bounds));
}

#[test]
fn a_scroll_offset_moves_content_by_whole_device_pixels() {
    let mut state = UiState {
        scale: 2.0,
        ..UiState::default()
    };
    let mut ts = TextSystem::new();
    let tree = || {
        div()
            .child(
                div()
                    .named("list")
                    .height(100.0)
                    .overflow_y(Overflow::Scroll)
                    .overflow_x(Overflow::Hidden)
                    .children((0..10).map(|i| div().named(if i == 0 { "first" } else { "item" }).height(40.0))),
            )
            .into_element()
    };
    let before = layout(&tree(), 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    let id = find(&before, "list").id;
    state.scroll.insert(id, units2((0.0, 10.3)));
    let after = layout(&tree(), 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    assert_eq!(
        find(&after, "first").bounds.y,
        -10.0,
        "10.3 is 20.6 device pixels: 20 whole ones"
    );
}

// ── The retained tree against a cold layout (L1, L3, L7) ────────────────

/// A seeded generator (an LCG: tests repeat).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> usize {
        usize::try_from(self.next() % n.max(1)).unwrap()
    }
}

/// An element tree as data, mutated step by step.
#[derive(Clone, Debug)]
struct Spec {
    case: Option<crate::style::TextCase>,
    look: u8,
    width_ignores_content: bool,
    key: Option<u64>,
    text: Option<String>,
    kids: Vec<Spec>,
}

const WORDS: [&str; 8] = ["a", "Box", "ß\u{301}z", "Straße", "that", "wrap", "longer-word", "İ"];

fn words(r: &mut Rng) -> String {
    (0..=r.below(6))
        .map(|_| WORDS[r.below(8)])
        .collect::<Vec<_>>()
        .join(" ")
}

fn spec(r: &mut Rng, depth: usize) -> Spec {
    if depth == 0 || r.below(4) == 0 {
        // A paragraph, now and then holding elements in its lines.
        let inline = if depth > 0 && r.below(3) == 0 { r.below(3) } else { 0 };
        return Spec {
            case: None,
            width_ignores_content: false,
            look: u8::try_from(r.below(8)).unwrap(),
            key: None,
            text: Some(words(r)),
            kids: (0..inline).map(|_| spec(r, depth - 1)).collect(),
        };
    }
    Spec {
        case: None,
        width_ignores_content: false,
        look: u8::try_from(r.below(64)).unwrap(),
        key: (r.below(3) == 0).then(|| r.next() % 5),
        text: None,
        kids: (0..r.below(5)).map(|_| spec(r, depth - 1)).collect(),
    }
}

/// Siblings' keys are unique (a repeated key is the caller's error).
fn element(s: &Spec) -> Element {
    built(s, true, false)
}

fn built(s: &Spec, keyed: bool, emptied: bool) -> Element {
    let mut content = crate::style::ContentStyle::default();
    content.text.case = s.case;
    if let Some(t) = &s.text {
        let mut seen = HashSet::new();
        let p = s.kids.iter().fold(text(t.clone()), |p, k| {
            p.child(built(k, k.key.is_none_or(|key| seen.insert(key)), emptied))
                .span(" and more")
        });
        let d = div().provide_content(content);
        let d = if s.width_ignores_content {
            if emptied { d } else { d.width_ignores_content().child(p) }
        } else {
            d.child(p)
        };
        return match s.look % 4 {
            0 => d.width(50.0),
            1 => d.flex(Flex::grow(1.0)),
            2 => d.padding(4.0),
            _ => d,
        }
        .into_element();
    }
    let mut d = match s.look % 8 {
        0 => div().display(Display::Flex),
        1 => div().display(Display::Flex).flex_direction(FlexDirection::Column),
        2 => div()
            .display(Display::Grid)
            .grid_columns(Tracks::repeat(2, Track::Fr(1.0))),
        3 => div().display(Display::Flex).flex_wrap(true),
        4 => div().display(Display::Block),
        5 => div().position(Position::Absolute).top(4.0).left(8.0),
        6 => div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .height(60.0)
            .overflow_y(Overflow::Scroll)
            .overflow_x(Overflow::Hidden),
        _ => div(),
    };
    d = match (s.look / 8) % 6 {
        0 => d.padding(8.0),
        1 => d.gap(4.0).align_items(Align::Center),
        2 => d.margin_left(Length::Auto),
        3 => d.width(120.0),
        4 => d.justify_content(Justify::Between).height(40.0),
        _ => d.max_width(Length::calc(1.0, -20.0)),
    };
    if s.look >= 60 {
        d = d.display(Display::None);
    }
    if let (Some(k), true) = (s.key, keyed) {
        d = d.key(k);
    }
    if s.width_ignores_content {
        if emptied {
            return d.provide_content(content).into_element();
        }
        d = d.width_ignores_content();
    }
    let mut seen = HashSet::new();
    d.provide_content(content)
        .children(
            s.kids
                .iter()
                .map(|k| built(k, k.key.is_none_or(|key| seen.insert(key)), emptied)),
        )
        .into_element()
}

/// One random change somewhere in `s`.
fn mutate(s: &mut Spec, r: &mut Rng) {
    if !s.kids.is_empty() && r.below(3) != 0 {
        let i = r.below(s.kids.len() as u64);
        return mutate(&mut s.kids[i], r);
    }
    match r.below(8) {
        7 => {
            use crate::style::TextCase;
            s.case = [
                None,
                Some(TextCase::None),
                Some(TextCase::Upper),
                Some(TextCase::Lower),
                Some(TextCase::Capitalize),
            ][r.below(5)];
        }
        0 => s.look = u8::try_from(r.below(64)).unwrap(),
        1 if s.text.is_some() => s.text = Some(words(r)),
        2 => {
            let at = r.below(s.kids.len() as u64 + 1);
            s.kids.insert(at, spec(r, 2));
        }
        3 if !s.kids.is_empty() => {
            let at = r.below(s.kids.len() as u64);
            s.kids.remove(at);
        }
        4 if s.kids.len() > 1 => {
            let last = s.kids.len() - 1;
            s.kids.swap(0, last);
        }
        5 if s.text.is_none() => s.key = (r.below(2) == 0).then(|| r.next() % 5),
        6 => s.width_ignores_content = !s.width_ignores_content,
        _ => s.kids.reverse(),
    }
}

fn intrinsic_widths(element: Element, text: &mut TextSystem) -> [f32; 2] {
    use taffy::{AvailableSpace, Size};

    let mut tree = LayoutTree::new();
    lay(
        &mut tree,
        &div().child(element).into_element(),
        &mut Motion::default(),
        text,
    );
    // The wrapper keeps the fixture's own style away from viewport overrides.
    let mut node = tree.root.take().expect("viewport").children.remove(0);
    [AvailableSpace::MinContent, AvailableSpace::MaxContent].map(|width| {
        node.compute_root(
            Size {
                width,
                height: AvailableSpace::MaxContent,
            },
            text,
            Schedule::default(),
        );
        node.layout().size.width
    })
}

#[test]
fn intrinsic_flags_emptied_twin_detects_a_missing_containment_rule() {
    let root = |marked, full| {
        let header = div().padding_x(5.0);
        let header = if full {
            header.child(text("A wide title that wraps"))
        } else {
            header
        };
        let header = if marked { header.width_ignores_content() } else { header };
        div()
            .display(Display::Flex)
            .child(header)
            .child(div().width(12.0))
            .into_element()
    };
    let mut text = TextSystem::new();
    let expected = intrinsic_widths(root(false, false), &mut text);
    assert_ne!(intrinsic_widths(root(false, true), &mut text), expected);
    assert_eq!(intrinsic_widths(root(true, true), &mut text), expected);
}

fn check_intrinsic_twins(spec: &Spec, text: &mut TextSystem, seed: u64, step: usize) -> bool {
    // The layout tree omits display:none children entirely.
    if spec.text.is_none() && spec.look >= 60 {
        return false;
    }
    let mut marked = spec.width_ignores_content;
    for child in &spec.kids {
        marked |= check_intrinsic_twins(child, text, seed, step);
    }
    if marked {
        // This generator has no ratio or column-wrap ancestor, so widths
        // depend only on inline contributions. The twin has no marks.
        assert_eq!(
            intrinsic_widths(element(spec), text),
            intrinsic_widths(built(spec, true, true), text),
            "emptied twin at seed {seed} step {step}: {spec:#?}",
        );
    }
    marked
}

fn check_intrinsic_ratio_twins(content: Element, text_system: &mut TextSystem, seed: u64, step: usize) {
    // A paragraph asks an atomic inline for width without assigning it a
    // height. A flex column could give the two twins different post-flex
    // heights, which would legitimately transfer into different widths.
    let box_style = div().display(Display::Flex).padding_x(5.0).aspect_ratio(2.0);
    let empty = match step % 3 {
        0 => box_style.height(20.0),
        1 => box_style.min_height(20.0).max_height(20.0),
        _ => box_style,
    };
    let full = empty
        .clone()
        .width_ignores_content()
        .child(div().width(120.0))
        .child(content);
    let paragraph = |child| text(" ").child(child).into_element();
    assert_eq!(
        intrinsic_widths(paragraph(full), text_system),
        intrinsic_widths(paragraph(empty), text_system),
        "ratio emptied twin at seed {seed} step {step}",
    );
}

fn check(seed: u64, schedule: Schedule) {
    let mut r = Rng(seed);
    let mut s = spec(&mut r, 4);
    let mut tree = LayoutTree::with_schedule(schedule);
    let mut ts = TextSystem::new();
    let mut cold_text = TextSystem::new();
    let state = UiState::default();
    for step in 0..40 {
        let el = div().width(pct(100.0)).child(element(&s)).into_element();
        let width = if step % 13 == 12 { 300.0 } else { 400.0 };
        let warm = tree
            .layout(&el, width, 300.0, &state, &mut Motion::default(), &mut ts)
            .clone();
        // As the cold check builds: a node standing for a live one carries
        // its id, one with none a cold id, which the diff shows.
        cold_text.forget_shaped();
        let cold = layout_carrying(
            &el,
            width,
            300.0,
            &state,
            &mut Motion::default(),
            &mut cold_text,
            Some(&tree),
        );
        let d = crate::inspect::diff(&cold.nodes, &warm.nodes);
        assert!(
            d.is_empty() && warm.nodes.len() == cold.nodes.len(),
            "seed {seed} step {step}: the retained tree differs from a cold layout:\n{d}\n{s:#?}"
        );
        check_intrinsic_twins(&s, &mut cold_text, seed, step);
        check_intrinsic_ratio_twins(element(&s), &mut cold_text, seed, step);
        mutate(&mut s, &mut r);
    }
}

#[test]
fn patched_trees_lay_out_as_cold_ones() {
    for seed in 0..60 {
        check(seed, Schedule::default());
    }
}

#[test]
fn text_range_seeded_field_edits_match_cold_layout_and_access() {
    use crate::{MarkMeaning, TextMark, TextRange, TextRef};
    for seed in 0..12 {
        let mut rng = Rng(seed);
        let field = crate::TextField::new("aa target zz\nß 👩‍💻 אבג ffi\nmore words to wrap\nlines below");
        let target = TextRange::at(field.revision(), 3..9);
        let mark = crate::Signal::new(target);
        let reference = TextRef::new();
        let root = crate::text_input(&field)
            .multiline()
            .height(35.0)
            .text_case(if seed % 2 == 0 {
                crate::style::TextCase::Upper
            } else {
                crate::style::TextCase::None
            })
            .text_ref(&reference)
            .marks(move || {
                vec![
                    TextMark::new(9, mark.get())
                        .meaning(MarkMeaning::Spelling)
                        .fill(crate::Color::BLACK),
                ]
            })
            .into_element();
        let (mut tree, mut motion, mut text) = (LayoutTree::new(), Motion::default(), TextSystem::new());
        let (mut cold_motion, mut cold_text) = (Motion::default(), TextSystem::new());
        let state = UiState::default();
        let mut width = 145.0;
        for step in 0..35 {
            if step != 0 {
                match rng.below(8) {
                    0..=3 => {
                        let at = match rng.below(4) {
                            0 => 0,
                            1 => 3,
                            2 => 5,
                            _ => field.with_value(str::len),
                        };
                        field.edit.update(|edit| {
                            edit.place(at, false);
                            edit.insert("x");
                        });
                    }
                    4 => width = [65.0, 110.0, 145.0].get(rng.below(3)).copied().unwrap_or(145.0),
                    5 => field.scroll_to((0.0, if rng.below(2) == 0 { 0.0 } else { 33.0 })),
                    6 => field.edit.update(|edit| {
                        edit.place(3, false);
                        edit.compose(crate::Preedit {
                            text: "字".into(),
                            cursor: None,
                        });
                    }),
                    _ => {
                        if field.edit.with_untracked(|e| e.preedit().is_some()) {
                            field.edit.update(|edit| edit.commit("字"));
                        } else {
                            mark.set(if rng.below(2) == 0 {
                                target
                            } else {
                                TextRange::new(3..9)
                            });
                        }
                    }
                }
            }
            tree.layout(&root, width, 300.0, &state, &mut motion, &mut text);
            cold_text.forget_shaped();
            let cold = layout_carrying(
                &root,
                width,
                300.0,
                &state,
                &mut cold_motion,
                &mut cold_text,
                Some(&tree),
            );
            let warm_marks = tree.frame().nodes.first().and_then(|n| n.text_marks.as_deref());
            let cold_marks = cold.nodes.first().and_then(|n| n.text_marks.as_deref());
            if step == 0 {
                assert!(
                    warm_marks.is_some_and(|m| !m.fragments.is_empty()),
                    "seed {seed}: the starting mark must paint"
                );
            }
            assert_eq!(warm_marks, cold_marks, "seed {seed}, step {step}");
            let node = tree.frame().nodes.first().expect("initial input");
            let Content::Input {
                edit: shown,
                text: style,
                ..
            } = &node.content
            else {
                panic!("field content");
            };
            let range = mark.get();
            let value = field.edit.with_untracked(|edit| edit.range_value(shown, None));
            let actual = reference.rects(range);
            if let Some(bytes) = value
                .map(range, std::panic::Location::caller())
                .and_then(|mapped| value.shown_range(mapped, shown))
            {
                let runs = text.text_runs(&shown.text, style, Some(node.content_box.width));
                assert!(
                    crate::text::range_rects_agree_with_text_runs(&runs, bytes.clone(), &actual),
                    "seed {seed}, step {step}, shown range {bytes:?}: {actual:?}"
                );
            } else {
                assert!(actual.is_empty(), "seed {seed}, step {step}: stale range has geometry");
            }
            let warm_access = crate::access::tree(tree.frame(), None, 1.0, "marks", &mut text);
            let cold_access = crate::access::tree(&cold, None, 1.0, "marks", &mut cold_text);
            assert_eq!(warm_access.nodes, cold_access.nodes, "seed {seed}, step {step}");
        }
    }
}

#[test]
#[ignore = "deterministic D258 workload counters"]
fn text_range_measure() -> Result<(), crate::ScenarioError> {
    use crate::{TextMark, TextRange};
    let line = "a line with mispelled words\n";
    let field = crate::TextField::new(line.repeat(10_000));
    let mut scenario = crate::Scenario::measuring(
        move || {
            crate::text_input(&field)
                .multiline()
                .height(160.0)
                .width(420.0)
                .marks(move || -> Vec<TextMark> {
                    let revision = field.revision();
                    (0..2_000)
                        .map(|i: u64| {
                            let at = usize::try_from(i)
                                .unwrap_or(0)
                                .saturating_mul(5)
                                .saturating_mul(line.len());
                            TextMark::new(i, TextRange::at(revision, at..at.saturating_add(6)))
                                .fill(crate::Color::BLACK)
                        })
                        .collect()
                })
        },
        420,
        160,
        1.0,
    )?;
    scenario.frame("mount")?;
    scenario.click(10.0, 10.0);
    scenario.frame("focus")?;
    crate::text::take_mark_boxes();
    let stable = scenario.frame("steady")?;
    assert_eq!(stable.bindings, 0);
    assert!(stable.setups.is_empty());
    assert_eq!(crate::text::take_mark_boxes(), 0);
    println!("TEXT-RANGE-MEASURE steady: setups 0 unmounts 0 bindings 0 mark_boxes 0");
    scenario.wait(std::time::Duration::from_millis(600));
    let blink = scenario.frame("blink")?;
    assert_eq!(blink.bindings, 0);
    assert!(blink.setups.is_empty());
    assert_eq!(crate::text::take_mark_boxes(), 0);
    println!("TEXT-RANGE-MEASURE blink: setups 0 unmounts 0 bindings 0 mark_boxes 0");
    field.edit.update(|edit| {
        edit.place(edit.text().len(), false);
        edit.insert("x");
    });
    crate::paint::take_mark_fills();
    let edit = scenario.frame("edit outside marks")?;
    assert_eq!(edit.bindings, 1);
    assert!(edit.setups.is_empty());
    assert!(
        edit.shaped <= 1,
        "only the touched piece may shape, got {}",
        edit.shaped
    );
    let boxes = crate::text::take_mark_boxes();
    let fills = crate::paint::take_mark_fills();
    assert!(
        (1..=100).contains(&fills),
        "only the paint cull region may record marks, got {fills}"
    );
    println!(
        "TEXT-RANGE-MEASURE edit: setups 0 unmounts 0 bindings 1 mark_boxes {boxes} mark_fills {fills} shaped {}",
        edit.shaped
    );
    Ok(())
}

#[test]
fn patched_trees_lay_out_alike_in_parallel_and_in_reverse() {
    for seed in 0..30 {
        check(
            seed,
            Schedule {
                parallel: true,
                reverse: false,
            },
        );
        check(
            seed,
            Schedule {
                parallel: false,
                reverse: true,
            },
        );
    }
}

#[test]
fn an_unchanged_tree_runs_no_layout() {
    let mut tree = LayoutTree::new();
    let mut ts = TextSystem::new();
    let el = div()
        .display(Display::Flex)
        .child(div().child(text("hello")))
        .child(div().width(10.0))
        .into_element();
    let state = UiState::default();
    tree.layout(&el, 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    tree.layout(&el, 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    assert_eq!(tree.stats(), Stats::default());
}

/// A table-like tree big enough to be laid out in parallel jobs.
fn rows(n: usize, tall: usize) -> Element {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(900.0)
        .children((0..n).map(|i| {
            div()
                .display(Display::Grid)
                .grid_columns(Tracks::repeat(4, Track::Fr(1.0)))
                .gap(4.0)
                .children((0..4).map(|c| {
                    let words = if i == tall {
                        "a much longer cell that wraps over lines"
                    } else {
                        WORDS[(i + c) % 8]
                    };
                    let p = text(format!("{words} {i}.{c}"));
                    // A cell holding an element in its line.
                    let p = if c == 3 {
                        p.child(div().width(12.0).height(30.0).child(text("x"))).span(" y")
                    } else {
                        p
                    };
                    div().padding(4.0).child(p)
                }))
        }))
        .into_element()
}

fn exact(f: &Frame) -> Vec<(u32, u32, u32, u32)> {
    f.nodes
        .iter()
        .map(|n| {
            (
                n.bounds.x.to_bits(),
                n.bounds.y.to_bits(),
                n.bounds.width.to_bits(),
                n.bounds.height.to_bits(),
            )
        })
        .collect()
}

#[test]
fn parallel_serial_and_reversed_layouts_are_bit_identical() {
    let state = UiState::default();
    let mut ts = TextSystem::new();
    let schedules = [
        Schedule {
            parallel: false,
            reverse: false,
        },
        Schedule {
            parallel: true,
            reverse: false,
        },
        Schedule {
            parallel: false,
            reverse: true,
        },
        Schedule {
            parallel: true,
            reverse: true,
        },
    ];
    let mut trees: Vec<LayoutTree> = schedules.iter().map(|s| LayoutTree::with_schedule(*s)).collect();
    let mut jobs = 0;
    for (step, tall) in [usize::MAX, 17, 300, usize::MAX].into_iter().enumerate() {
        let el = rows(400, tall);
        let frames: Vec<Vec<_>> = trees
            .iter_mut()
            .map(|t| exact(t.layout(&el, 1000.0, 800.0, &state, &mut Motion::default(), &mut ts)))
            .collect();
        jobs += trees[1].stats().jobs;
        let cold = exact(&layout(&el, 1000.0, 800.0, &state, &mut Motion::default(), &mut ts));
        for (f, s) in frames.iter().zip(&schedules) {
            assert!(*f == cold, "step {step}: {s:?} differs from a cold layout");
        }
    }
    // The parallel schedule did run jobs on the pool.
    assert!(jobs > 0 || engine::pool().current_num_threads() < 2);
}

/// A cold layout of a tree the pool would take runs on its own thread:
/// no job reaches a pool thread's text system, a live cache.
#[cfg(debug_assertions)]
#[test]
fn a_cold_layout_hands_the_pool_no_jobs() {
    let state = UiState::default();
    let mut ts = TextSystem::new();
    let el = rows(400, usize::MAX);
    let mut live = LayoutTree::with_schedule(Schedule {
        parallel: true,
        reverse: false,
    });
    live.layout(&el, 1000.0, 800.0, &state, &mut Motion::default(), &mut ts);
    if engine::pool().current_num_threads() < 2 {
        return;
    }
    assert!(live.stats().jobs > 0, "the tree is one the pool takes");
    let before = engine::handed();
    let cold =
        crate::engine::in_cold_frame(|| exact(&layout(&el, 1000.0, 800.0, &state, &mut Motion::default(), &mut ts)));
    assert_eq!(engine::handed(), before, "the cold layout handed the pool no job");
    assert!(cold == exact(live.frame()), "and lays out the same");
}

// ── Atomic inlines in a paragraph ───────────────────────────────────────

/// A paragraph's first baseline and its one line's height, alone.
fn strut() -> (f32, f32) {
    let mut ts = TextSystem::new();
    let t = crate::style::ResolvedText::root(Color::BLACK);
    let m = ts.metrics("ab", &t, None);
    (m.first_baseline.expect("a line"), m.height)
}

fn near(a: f32, b: f32, what: &str) {
    assert!((a - b).abs() < 1.0, "{what}: {a} is not {b}");
}

#[test]
fn a_box_with_a_baseline_sits_on_it_hangs_below_and_grows_the_line() {
    let (ascent, line) = strut();
    // A 60px box whose own first line is at its top: its baseline is
    // the strut's, so it starts at the line's top and hangs 60 - ascent
    // below the baseline, past the strut's descent.
    let f = frame(
        div().width(300.0).child(
            text("ab ")
                .named("p")
                .child(div().named("box").width(30.0).height(60.0).child(text("x")))
                .span(" cd"),
        ),
    );
    let (p, b) = (find(&f, "p").bounds, find(&f, "box").bounds);
    assert!(line < 60.0);
    near(p.height, 60.0, "the line holds the box above and below its baseline");
    near(b.y - p.y, 0.0, "its baseline on the line's, at the strut's ascent");
    assert_eq!(b.height, 60.0);
    let ab = TextSystem::new()
        .measure("ab ", &crate::style::ResolvedText::root(Color::BLACK), None)
        .0;
    near(b.x - p.x, ab, "after the text before it");
    assert!(ascent > 0.0);
}

#[test]
fn a_line_holding_only_a_box_takes_the_strut_and_the_box() {
    let (ascent, line) = strut();
    let descent = line - ascent;
    let only = |h: f32| {
        let f = frame(
            div()
                .width(300.0)
                .child(text("").named("p").child(div().named("box").width(20.0).height(h))),
        );
        (find(&f, "p").bounds, find(&f, "box").bounds)
    };
    // No line box in it: its bottom edge on the baseline.
    let (p, b) = only(10.0);
    near(p.height, ascent.max(10.0) + descent, "a short box: the strut");
    near(b.y - p.y + b.height, ascent, "its bottom on the baseline");
    let (p, b) = only(40.0);
    near(
        p.height,
        40.0 + descent,
        "a tall box above the baseline, the strut's descent below",
    );
    near(b.y - p.y, 0.0, "at the line's top");
}

#[test]
fn a_box_wraps_with_the_words_around_it() {
    let para = |w: f32| {
        let f = frame(
            div().child(
                div().width(w).child(
                    text("several words before ")
                        .named("p")
                        .child(div().named("box").width(40.0).height(10.0)),
                ),
            ),
        );
        (find(&f, "p").bounds, find(&f, "box").bounds)
    };
    let (wide, at_wide) = para(390.0);
    let (narrow, at_narrow) = para(150.0);
    assert!(
        at_wide.x - wide.x > 100.0,
        "on the first line after the words: {at_wide}"
    );
    assert!(
        narrow.height > wide.height,
        "two lines when narrow: {narrow} {at_narrow} vs {wide} {at_wide}"
    );
    assert!(at_narrow.y > at_wide.y, "moved down a line: {at_narrow} vs {at_wide}");
}

#[test]
fn an_inline_box_sizes_to_fit_and_is_a_node_below_its_paragraph() {
    let f = frame(
        div().width(300.0).child(
            text("see ")
                .named("p")
                .child(div().named("chip").padding(4.0).child(text("host")))
                .span(" here"),
        ),
    );
    let (p, chip) = (find(&f, "p"), find(&f, "chip"));
    let host = TextSystem::new()
        .measure("host", &crate::style::ResolvedText::root(Color::BLACK), None)
        .0;
    near(chip.bounds.width, host + 8.0, "shrunk to fit its content, not the line");
    let pi = f.nodes.iter().position(|n| n.name == Some("p")).unwrap();
    assert_eq!(chip.parent, Some(pi), "the chip is the paragraph's child");
    let Content::Text { content, boxes, .. } = &p.content else {
        panic!("a paragraph")
    };
    assert_eq!(boxes.len(), 1);
    assert_eq!(crate::text::readable(content), "see  here");
}

#[test]
fn a_changed_inline_box_lays_out_as_a_cold_tree() {
    let mut tree = LayoutTree::new();
    let mut ts = TextSystem::new();
    let state = UiState::default();
    for w in [20.0, 80.0, 200.0, 20.0] {
        let el = div()
            .width(240.0)
            .child(
                text("some words around ")
                    .child(div().named("box").width(w).height(w / 2.0).child(text("in")))
                    .span(" a box"),
            )
            .into_element();
        let warm = exact(tree.layout(&el, 400.0, 300.0, &state, &mut Motion::default(), &mut ts));
        let cold = exact(&layout(&el, 400.0, 300.0, &state, &mut Motion::default(), &mut ts));
        assert!(
            warm == cold,
            "a {w}px box: the retained tree differs from a cold layout"
        );
    }
}

/// The text of the frame node showing `content`.
fn shown<'a>(f: &'a Frame, content: &str) -> &'a ResolvedText {
    f.nodes
        .iter()
        .find_map(|n| match &n.content {
            Content::Text { content: c, text, .. } if &**c == content => Some(text),
            _ => None,
        })
        .expect("a node shows it")
}

/// A paragraph of many spans replaced at its key by plain text lets go
/// of the buffer its runs were resolved into, and of the runs it showed.
#[test]
fn a_paragraph_that_loses_its_spans_lets_go_of_their_buffer() {
    let mut tree = LayoutTree::new();
    let mut ts = TextSystem::new();
    let state = UiState::default();
    let p = |el: Text| div().child(el.key(key_of("p")).named("p")).into_element();
    let spans = (0..20_000).fold(text(""), |t, _| t.span(span("x").font_weight(700)));
    tree.layout(&p(spans), 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    let ex = |tree: &LayoutTree| {
        tree.extras
            .iter()
            .flatten()
            .find(|e| e.name == Some("p"))
            .map(|e| (e.runs.capacity(), e.span_content.capacity()))
            .expect("the paragraph")
    };
    let (runs, content) = ex(&tree);
    assert!(
        runs * std::mem::size_of::<Run>() > 64 * 1024,
        "its buffer is large: {runs} runs"
    );
    assert!(content >= 20_000, "one content style a span: {content}");
    tree.layout(&p(text("plain")), 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    assert_eq!(ex(&tree), (0, 0), "plain text keeps no buffer for runs");
}

/// A bound paragraph replaced at its key by plain text drops its
/// binding: the signal it read resolves nothing, and the text it gave
/// is held nowhere.
#[test]
fn a_bound_paragraph_made_plain_drops_its_binding() {
    let mut tree = LayoutTree::new();
    let mut ts = TextSystem::new();
    let state = UiState::default();
    let read = crate::reactive::Signal::new(1_u32);
    let p = |el: Text| div().child(el.key(key_of("p"))).into_element();
    let bound = p(crate::element::text_bound(move || format!("bound {}", read.get())));
    let f = tree.layout(&bound, 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    let old = f
        .nodes
        .iter()
        .find_map(|n| match &n.content {
            Content::Text { content, .. } if &**content == "bound 1" => Some(Arc::clone(content)),
            _ => None,
        })
        .expect("the bound text");
    tree.layout(&p(text("plain")), 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    assert_eq!(Arc::strong_count(&old), 1, "the old text is held nowhere else");
    read.set(2);
    assert!(
        tree.marks.with(Vec::is_empty),
        "a write to the old signal marks no node"
    );
}

/// A parent's underline reaches a child in its flow, not an atomic
/// inline nor an absolutely positioned box (css-text-decor-3 §2.1),
/// laid out and when the underline comes on later, repainted.
#[test]
fn decorations_stop_at_atomic_inlines_and_out_of_flow_boxes() {
    let el = |underline: bool| {
        div()
            .underline(underline)
            .child(text("normal"))
            .child(text("inline").inline(true))
            .child(text("absolute").position(Position::Absolute))
            .into_element()
    };
    let check = |f: &Frame| {
        assert!(shown(f, "normal").decorations.underline(), "a child in flow draws it");
        assert!(!shown(f, "inline").decorations.underline(), "an atomic inline does not");
        assert!(
            !shown(f, "absolute").decorations.underline(),
            "an out-of-flow box does not"
        );
    };
    check(&frame(el(true)));
    let mut tree = LayoutTree::new();
    let mut ts = TextSystem::new();
    let state = UiState::default();
    tree.layout(&el(false), 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    check(tree.layout(&el(true), 400.0, 300.0, &state, &mut Motion::default(), &mut ts));
}

/// A span's vertical padding only grows its background (CSS pads an
/// inline box so, its line box keeping its height): what the
/// paragraph is measured by leaves it out.
#[test]
fn a_runs_vertical_padding_is_not_measured() {
    let run = Run {
        range: 0..1,
        text: ResolvedText::root(Color::BLACK),
        background: Some(Color::BLACK),
        radius: 2.0,
        padding: Edges {
            top: 3.0,
            right: 4.0,
            bottom: 5.0,
            left: 6.0,
        },
    };
    let m = Leaf::measuring_run(&run);
    assert_eq!(
        m.padding,
        Edges {
            top: 0.0,
            right: 4.0,
            bottom: 0.0,
            left: 6.0,
        },
        "the sides take space in the line, the top and bottom none"
    );
}

/// A paragraph that alternates between 20,000 and 9,000 spans keeps the
/// room of the larger: its scratch is not cut on the small update and
/// grown again on the large one.
#[test]
fn a_paragraph_alternating_sizes_keeps_its_scratch() {
    let mut tree = LayoutTree::new();
    let mut ts = TextSystem::new();
    let state = UiState::default();
    let p = |n: usize| {
        let spans = (0..n).fold(text(""), |t, _| t.span(span("x").font_weight(700)));
        div().child(spans.key(key_of("p")).named("p")).into_element()
    };
    let room = |tree: &LayoutTree| {
        tree.extras
            .iter()
            .flatten()
            .find(|e| e.name == Some("p"))
            .map(|e| e.runs.capacity())
            .expect("the paragraph")
    };
    let (big, small) = (p(20_000), p(9_000));
    tree.layout(&big, 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    let peak = room(&tree);
    for step in 0..3 {
        tree.layout(&small, 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
        assert_eq!(room(&tree), peak, "step {step}: the small update keeps the room");
        tree.layout(&big, 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
        assert_eq!(room(&tree), peak, "step {step}: the large one needs no more");
    }
}

/// A layout pass that handed the pool no jobs leaves the pool's text
/// systems alone (what they hold is another pass's to clear), and one
/// that did clears what they shaped before it returns: no flag shared
/// between passes on different threads decides either. The pool is the
/// process's, shared with tests running beside this one: an attempt
/// another test's pass disturbed is tried again.
#[test]
fn each_pass_clears_the_pool_after_its_own_jobs() {
    use super::engine::Worker;
    let attempt = || {
        // Another pass's jobs, still running: they shaped text.
        engine::pool().broadcast(|_| {
            TextSystem::with_worker(|t| {
                t.measure("words another pass shaped", &ResolvedText::root(Color::BLACK), None);
            });
        });
        let shaped = leaf::idle_footprint();
        // A pass on another thread that handed the pool nothing ends.
        std::thread::spawn(leaf::end_pass).join().expect("a pass ends");
        let kept = leaf::idle_footprint();
        // A pass that handed it jobs clears after them.
        let mut tree = LayoutTree::with_schedule(Schedule {
            parallel: true,
            reverse: false,
        });
        let mut ts = TextSystem::new();
        tree.layout(
            &rows(400, 17),
            1000.0,
            800.0,
            &UiState::default(),
            &mut Motion::default(),
            &mut ts,
        );
        let cleared = tree.stats().jobs == 0 || leaf::idle_footprint() == 0;
        (shaped, kept, cleared)
    };
    let tries: Vec<_> = (0..8).map(|_| attempt()).collect();
    assert!(
        tries
            .iter()
            .any(|&(shaped, kept, cleared)| shaped > 0 && kept >= shaped && cleared),
        "(shaped, kept by a pass that handed nothing, cleared by one that did): {tries:?}"
    );
}

/// A cursor-only span adds no node, even when a binding changes which
/// range sets the cursor.
#[test]
fn gui_span_cursor_only_ranges_add_no_nodes() {
    let mut tree = LayoutTree::new();
    let mut ts = TextSystem::new();
    let state = UiState::default();
    let on = crate::reactive::Signal::new(false);
    let el = div()
        .child(
            text("go ")
                .span(span("a").cursor(move || if on.get() { None } else { Some(Cursor::Pointer) }))
                .span(span("b").cursor(move || if on.get() { Some(Cursor::Pointer) } else { None }))
                .span("link"),
        )
        .into_element();
    let targets = |f: &Frame| -> Vec<(usize, usize)> {
        assert_eq!(f.nodes.len(), 2);
        f.behaviour
            .iter()
            .flat_map(|b| b.spans.iter())
            .map(|t| (t.range.start, t.range.end))
            .collect()
    };
    let f = tree.layout(&el, 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    assert_eq!(targets(f), [(3, 4)], "the first span sets the cursor");
    on.set(true);
    let f = tree.layout(&el, 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
    assert_eq!(targets(f), [(4, 5)], "then the second");
}

/// A button its paragraph's clamp hides is neither focusable nor a
/// target of assistive technology; shown, it is both.
#[test]
fn a_hidden_inline_is_no_focus_and_no_action_target() {
    let focus = FocusHandle::new();
    let el = |width: f32| {
        div()
            .child(
                text("words before ")
                    .child(
                        div()
                            .inline(true)
                            .padding_x(4.0)
                            .track_focus(focus)
                            .on_click(|_| {})
                            .child(text("the button")),
                    )
                    .line_clamp(1)
                    .width(width),
            )
            .into_element()
    };
    for (width, shown) in [(400.0, true), (100.0, false)] {
        let f = frame(el(width));
        let i = (0..f.nodes.len())
            .find(|&i| f.behaviour(i).is_some_and(|b| b.handlers.click.is_some()))
            .expect("the button");
        assert_eq!(f.nodes[i].look.invisible, !shown, "{width}px: hidden or shown");
        let id = crate::access::id_of(f.nodes[i].id);
        assert_eq!(
            crate::access::target(&f, id).is_some(),
            shown,
            "{width}px: a screen reader's action reaches it only shown"
        );
        assert_eq!(
            crate::focus::node_of(&f, focus.id()).is_some(),
            shown,
            "{width}px: it holds focus only shown"
        );
    }
}

/// The trees L0 counts child asks over: what a parent asks its children,
/// by kind (`Stats::asked`, `Stats::ran`).
mod asks {
    use super::*;
    use taffy::{AvailableSpace, Size};

    /// A row of text leaves, each sized by its content.
    fn text_row() -> Element {
        div()
            .display(Display::Flex)
            .gap(4.0)
            .children((0..8).map(|i| text(format!("{} {i}", WORDS[i % 8]))))
            .into_element()
    }

    /// Flex in flex: rows of cells that grow and wrap.
    fn nested_flex() -> Element {
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(4.0)
            .children((0..4).map(|r| {
                div().display(Display::Flex).gap(4.0).children((0..4).map(move |c| {
                    div()
                        .display(Display::Flex)
                        .flex_grow(1.0)
                        .padding(4.0)
                        .child(text(format!("{} {r}.{c} words", WORDS[(r + c) % 8])))
                }))
            }))
            .into_element()
    }

    /// A grid of cards, each a column of a title and a body.
    fn card_grid() -> Element {
        div()
            .display(Display::Grid)
            .grid_columns(Tracks::repeat(3, Track::Fr(1.0)))
            .gap(8.0)
            .children((0..6).map(|i| {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .padding(8.0)
                    .child(text(format!("Card {i}")))
                    .child(text("a body that wraps over a few lines of the card"))
            }))
            .into_element()
    }

    /// The window of a virtual list: a scroll box of fixed-height rows,
    /// each a flex row of an icon, a label and a trailing note.
    fn list_window() -> Element {
        div()
            .overflow_y(Overflow::Scroll)
            .height(120.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .children((0..12).map(|i| {
                div()
                    .display(Display::Flex)
                    .gap(4.0)
                    .height(24.0)
                    .child(div().width(16.0).height(16.0))
                    .child(text(format!("row {i} label")).flex_grow(1.0))
                    .child(text("note"))
            }))
            .into_element()
    }

    /// A row too narrow for its text: the leaves wrap at their min-content.
    fn wrapping_row() -> Element {
        div()
            .display(Display::Flex)
            .width(150.0)
            .gap(4.0)
            .children((0..4).map(|i| text(format!("{} several words that wrap {i}", WORDS[i % 8]))))
            .into_element()
    }

    fn trees() -> [(&'static str, Element); 5] {
        [
            ("text row", text_row()),
            ("nested flex", nested_flex()),
            ("card grid", card_grid()),
            ("list window", list_window()),
            ("wrapping row", wrapping_row()),
        ]
    }

    fn laid(el: &Element) -> (Stats, Vec<(u32, u32, u32, u32)>) {
        let mut tree = LayoutTree::new();
        let mut ts = TextSystem::new();
        tree.layout(el, 400.0, 300.0, &UiState::default(), &mut Motion::default(), &mut ts);
        (tree.stats(), exact(tree.frame()))
    }

    fn kinds(a: Asks) -> [u64; 4] {
        [a.min_content, a.max_content, a.definite, a.placement]
    }

    /// What a parent asks its children, and the leaf measures that
    /// answered, for each tree: a flex row measures a text leaf once for
    /// its base size and its automatic minimum together. Before, the
    /// measures were 24, 48, 12, 72 and 12 (the asks are the same: the
    /// second finds its answer kept). The root's own question is asked too
    /// (L2: one population for asked and ran).
    #[test]
    fn a_flex_row_measures_a_text_leaf_once_for_its_base_size_and_its_minimum() {
        // [asked, ran] as [min, max, definite, placement], then measures.
        let want: [(&str, [u64; 4], [u64; 4], u64); 5] = [
            ("text row", [8, 8, 0, 9], [8, 8, 0, 9], 16),
            ("nested flex", [116, 132, 0, 37], [32, 68, 0, 37], 32),
            ("card grid", [54, 30, 0, 19], [18, 6, 0, 19], 12),
            ("list window", [132, 24, 0, 49], [96, 0, 0, 49], 48),
            ("wrapping row", [4, 4, 0, 5], [4, 4, 0, 5], 8),
        ];
        for ((name, el), (n, asked, ran, measures)) in trees().into_iter().zip(want) {
            let (s, _) = laid(&el);
            assert_eq!(name, n);
            assert_eq!(
                (kinds(s.asked), kinds(s.ran), s.measures),
                (asked, ran, measures),
                "{name}: asked, ran, measures"
            );
        }
    }

    /// The boxes of every tree, to the bit, as they were before a leaf
    /// measured its minimum with its base size.
    #[test]
    fn the_boxes_are_the_same_to_the_bit() {
        let want: [(&str, u64); 5] = [
            ("text row", 17_048_616_598_677_835_447),
            ("nested flex", 7_265_697_887_972_996_053),
            ("card grid", 16_836_433_504_534_575_509),
            ("list window", 13_040_370_934_046_842_613),
            ("wrapping row", 7_065_004_713_279_509_305),
        ];
        let got = trees().map(|(name, el)| {
            let (_, rects) = laid(&el);
            let hash = rects
                .iter()
                .flat_map(|r| [r.0, r.1, r.2, r.3])
                .fold(0xcbf2_9ce4_8422_2325_u64, |h, v| {
                    (h ^ u64::from(v)).wrapping_mul(0x0100_0000_01b3)
                });
            (name, hash)
        });
        assert_eq!(got, want);
    }

    /// Every run of an algorithm is an ask, the root's own aside: the
    /// requests a paragraph puts to the elements in its lines are counted
    /// as a parent's are.
    #[test]
    fn a_paragraphs_requests_to_its_inline_children_are_asks() {
        let el = div()
            .display(Display::Flex)
            .child(
                text("some words ")
                    .child(div().width(12.0).height(30.0).child(text("x")))
                    .span(" and more"),
            )
            .into_element();
        let (s, _) = laid(&el);
        assert!(s.asked.total() > 0, "the paragraph's child was asked");
        assert!(s.ran.total() <= s.asked.total() + 1, "{s:?}");
        for (name, el) in trees() {
            let (s, _) = laid(&el);
            assert!(s.ran.total() <= s.asked.total() + 1, "{name}: {s:?}");
        }
    }

    fn plain() -> ResolvedText {
        ResolvedText::root(Color::BLACK)
    }

    fn text_leaf(content: &str, t: ResolvedText, runs: Vec<Run>) -> Leaf {
        Leaf::Text {
            width_rounds_up: false,
            content: content.into(),
            text: t,
            runs: runs.into(),
            objects: Vec::new(),
        }
    }

    fn input_leaf(content: &str, multiline: bool) -> Leaf {
        Leaf::Input {
            content: content.into(),
            text: plain(),
            multiline,
        }
    }

    #[test]
    fn intrinsic_flags_round_only_shaped_answers_in_both_paths() {
        use super::engine::Measure;
        use crate::style::FontFamily;
        use taffy::prelude::{TaffyMaxContent, TaffyMinContent};

        let mut rng = Rng(261);
        let mut text = TextSystem::new();
        let max = Size::MAX_CONTENT;
        let min = Size::MIN_CONTENT;
        let mut pair_caught_missing_ceil = false;
        let mut inline_caught_missing_ceil = false;
        for _ in 0..64 {
            let settings = ResolvedText {
                family: [FontFamily::INTER, FontFamily::GEIST_MONO][rng.below(2)],
                tracking: [0.0, 0.013, -0.019][rng.below(3)],
                nowrap: true,
                ..plain()
            };
            let content = words(&mut rng);
            let unmarked = text_leaf(&content, settings, Vec::new());
            let mut marked = unmarked.clone();
            if let Leaf::Text { width_rounds_up, .. } = &mut marked {
                *width_rounds_up = true;
            }
            let rounds = |unmarked: super::engine::Measured, marked: super::engine::Measured| {
                marked.size.width == unmarked.size.width.ceil()
                    && marked.size.height == unmarked.size.height
                    && marked.baselines == unmarked.baselines
            };
            let (a, _) = unmarked.measure_pair(&mut text, Size::NONE, max, min);
            let (b, _) = marked.measure_pair(&mut text, Size::NONE, max, min);
            for (a, b) in a.into_iter().zip(b) {
                assert!(rounds(a, b), "paired measurement of {content}: {a:?} -> {b:?}");
                pair_caught_missing_ceil |= !rounds(a, a);
            }
            for space in [
                min,
                max,
                Size {
                    width: AvailableSpace::Definite(800.5),
                    ..max
                },
            ] {
                let a = unmarked.measure(&mut text, Size::NONE, space);
                let b = marked.measure(&mut text, Size::NONE, space);
                assert!(rounds(a, b), "inline measurement of {content}: {a:?} -> {b:?}");
                inline_caught_missing_ceil |= !rounds(a, a);
                let known = Size {
                    width: Some(800.5),
                    height: None,
                };
                assert_eq!(
                    marked.measure(&mut text, known, space).size,
                    unmarked.measure(&mut text, known, space).size,
                );
            }
        }
        assert!(pair_caught_missing_ceil);
        assert!(inline_caught_missing_ceil);

        let mut wrapped = text_leaf("Several words on separate lines", plain(), Vec::new());
        let space = Size {
            width: AvailableSpace::Definite(55.25),
            ..max
        };
        let before = wrapped.measure(&mut text, Size::NONE, space);
        if let Leaf::Text { width_rounds_up, .. } = &mut wrapped {
            *width_rounds_up = true;
        }
        assert_eq!(before.size.width, 55.25);
        assert_eq!(wrapped.measure(&mut text, Size::NONE, space).size, before.size);
        let (pair, _) = wrapped.measure_pair(&mut text, Size::NONE, max, min);
        assert_eq!(pair[1].size, wrapped.measure(&mut text, Size::NONE, min).size);
    }

    /// What `measure_pair` answers, each with its own text system, and what
    /// two `measure` calls answer: sizes and baselines, to the bit.
    fn same_pair(name: &str, leaf: &Leaf) {
        use super::engine::Measure;
        for known in [
            Size {
                width: None,
                height: None,
            },
            Size {
                width: None,
                height: Some(21.0),
            },
        ] {
            for cross in [
                AvailableSpace::MaxContent,
                AvailableSpace::MinContent,
                AvailableSpace::Definite(50.0),
            ] {
                let max = Size {
                    width: AvailableSpace::MaxContent,
                    height: cross,
                };
                let min = Size {
                    width: AvailableSpace::MinContent,
                    height: cross,
                };
                let ([a, b], passes) = leaf.measure_pair(&mut TextSystem::new(), known, max, min);
                let (c, d) = (
                    leaf.measure(&mut TextSystem::new(), known, max),
                    leaf.measure(&mut TextSystem::new(), known, min),
                );
                assert_eq!(
                    format!("{a:?}{b:?}"),
                    format!("{c:?}{d:?}"),
                    "{name} {known:?} {cross:?}"
                );
                let bits = |m: super::engine::Measured| (m.size.width.to_bits(), m.size.height.to_bits());
                assert_eq!((bits(a), bits(b)), (bits(c), bits(d)), "{name}: size bits");
                let shares = matches!(leaf, Leaf::Text { .. });
                assert_eq!(passes, if shares { 1 } else { 2 }, "{name}: passes");
            }
        }
    }

    #[test]
    fn a_pair_measure_is_two_measures_to_the_bit() {
        const LONG: &str = "Several words that wrap, and one unbrokenAndVeryLongWordIndeed, then more words after it";
        let bold = ResolvedText {
            weight: 700,
            size: 22.0,
            ..plain()
        };
        let styled = vec![
            Run {
                range: 8..14,
                text: bold,
                background: Some(Color::BLACK),
                radius: 2.0,
                padding: Edges {
                    top: 3.0,
                    right: 4.0,
                    bottom: 5.0,
                    left: 6.0,
                },
            },
            Run {
                range: 20..25,
                text: ResolvedText {
                    italic: true,
                    ..plain()
                },
                background: None,
                radius: 0.0,
                padding: Edges::default(),
            },
        ];
        let leaves = [
            ("plain", text_leaf(LONG, plain(), vec![])),
            ("one word", text_leaf("word", plain(), vec![])),
            ("empty", text_leaf("", plain(), vec![])),
            ("styled runs", text_leaf(LONG, plain(), styled)),
            (
                "font fallback",
                text_leaf("日本語のテキスト mixed 😀 emoji and العربية", plain(), vec![]),
            ),
            (
                "nowrap",
                text_leaf(
                    LONG,
                    ResolvedText {
                        nowrap: true,
                        ..plain()
                    },
                    vec![],
                ),
            ),
            (
                "truncate",
                text_leaf(
                    LONG,
                    ResolvedText {
                        truncate: true,
                        nowrap: true,
                        ..plain()
                    },
                    vec![],
                ),
            ),
            (
                "line clamp",
                text_leaf(
                    LONG,
                    ResolvedText {
                        line_clamp: Some(2),
                        ..plain()
                    },
                    vec![],
                ),
            ),
            (
                "centered",
                text_leaf(
                    LONG,
                    ResolvedText {
                        align: TextAlign::Center,
                        ..plain()
                    },
                    vec![],
                ),
            ),
            ("input", input_leaf("typed text in a field", false)),
            (
                "textarea",
                input_leaf("typed text in a field that wraps over lines", true),
            ),
            ("empty textarea", input_leaf("", true)),
        ];
        for (name, leaf) in &leaves {
            same_pair(name, leaf);
        }
    }

    /// Text and width change between two layouts of one retained tree: the
    /// boxes are a fresh tree's, to the bit.
    #[test]
    fn a_retained_row_laid_again_after_its_text_and_width_change_is_a_fresh_one() {
        let row = |words: &str, width: f32| {
            div()
                .display(Display::Flex)
                .width(width)
                .gap(4.0)
                .children((0..3).map(|i| text(format!("{words} {i}"))))
                .into_element()
        };
        let mut tree = LayoutTree::new();
        let mut ts = TextSystem::new();
        let state = UiState::default();
        for (words, width) in [
            ("a few words", 400.0),
            ("a few more words that wrap", 400.0),
            ("a few more words that wrap", 120.0),
            ("short", 120.0),
            ("short", 300.0),
        ] {
            let el = row(words, width);
            tree.layout(&el, 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
            let (_, fresh) = laid(&el);
            assert_eq!(exact(tree.frame()), fresh, "{words:?} at {width}");
        }
    }

    /// A leaf that was a block's child (only placed, in its inherent sizing
    /// mode) becomes a flex row's: the row's first probe finds the sizing
    /// mode changed and clears what the leaf cached, but not what its pair
    /// measure kept, so the leaf is measured once for both probes, not twice
    /// (12 measures, not 8, without it).
    #[test]
    fn a_pair_measure_kept_survives_a_change_of_sizing_mode() {
        let el = |row: bool| {
            div()
                .display(if row { Display::Flex } else { Display::Block })
                .width(400.0)
                .children((0..4).map(|i| text(format!("word {i} and more"))))
                .into_element()
        };
        let mut tree = LayoutTree::new();
        let mut ts = TextSystem::new();
        let state = UiState::default();
        tree.layout(&el(false), 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
        tree.layout(&el(true), 400.0, 300.0, &state, &mut Motion::default(), &mut ts);
        let (stats, moved) = (tree.stats(), exact(tree.frame()));
        let (fresh_stats, fresh) = laid(&el(true));
        assert_eq!(moved, fresh, "the boxes of a fresh tree");
        // Four leaves: one pair measure each for the two probes, and one
        // for the final layout, at most as many as a fresh tree's.
        assert!(
            stats.measures <= fresh_stats.measures,
            "{} measures, a fresh tree's {}",
            stats.measures,
            fresh_stats.measures
        );
        assert_eq!(stats.measures, 4 * 2, "{stats:?}");
    }
}

// K4e: node identity (ADR-0026, "Node identity").

/// The id of each node named in `names`.
fn ids_named<const N: usize>(f: &Frame, names: [&str; N]) -> [NodeId; N] {
    names.map(|n| find(f, n).id)
}

const OUTER: [&str; 3] = ["a", "b", "c"];
const INNER: [&str; 3] = ["a.in", "b.in", "c.in"];

/// Keyed boxes in `order`, each with a child: box `k` is keyed `k`.
fn keyed_boxes(order: [usize; 3]) -> Element {
    div()
        .children(order.map(|k| {
            div()
                .key(k as u64)
                .named(OUTER[k])
                .height(10.0)
                .child(div().named(INNER[k]).size(4.0))
        }))
        .into_element()
}

/// A keyed move keeps each moved node, and every node below it, its id,
/// and with it its accessibility id and compositor key.
#[test]
fn a_keyed_move_keeps_each_node_and_what_is_below_it_its_id() {
    let (mut tree, mut motion, mut ts) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    let f = lay(&mut tree, &keyed_boxes([0, 1, 2]), &mut motion, &mut ts);
    let before = (ids_named(f, OUTER), ids_named(f, INNER));
    assert!(before.0.iter().chain(&before.1).all(|id| id.is_some()));
    let f = lay(&mut tree, &keyed_boxes([2, 0, 1]), &mut motion, &mut ts);
    let after = (ids_named(f, OUTER), ids_named(f, INNER));
    assert_eq!(after, before, "the same nodes");
    assert!(
        f.index_of(before.0[2]) < f.index_of(before.0[0]),
        "moved: c is first now"
    );
    assert_eq!(
        after.0.map(crate::access::id_of),
        before.0.map(crate::access::id_of),
        "the same accessibility ids"
    );
    assert_eq!(
        after.0.map(crate::compositor::NodeKey::of),
        before.0.map(crate::compositor::NodeKey::of),
        "the same compositor keys"
    );
}

/// A keyed move in a window keeps focus on the moved node (focusable by
/// its node, `focusable`) and its motion: the animation it plays runs on
/// from when it started, not from the move.
#[test]
fn a_keyed_move_keeps_focus_and_motion_on_the_moved_node() {
    use crate::events::{Modifiers, NamedKey};
    let swapped = crate::reactive::Signal::new(false);
    let mut s = crate::app::Scenario::measuring(
        move || {
            let row = |k: u64, name: &'static str| {
                div()
                    .key(k)
                    .named(name)
                    .focusable()
                    .width(100.0)
                    .height(30.0)
                    .animation(Animation::pulse())
            };
            let rows = crate::component::each(
                move || if swapped.get() { vec![2, 1] } else { vec![1, 2] },
                |k| *k,
                move |r| row(r.key(), if r.key() == 1 { "a" } else { "b" }),
            );
            div().width(400.0).height(100.0).child(rows).into_element()
        },
        400,
        100,
        1.0,
    )
    .expect("a scenario");
    s.play_motion();
    s.settle().expect("a frame");
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle().expect("a frame");
    let focused = |s: &mut crate::app::Scenario| {
        let id = s.read(crate::focus::focused).expect("focused");
        crate::focus::node_of(s.last(), id)
            .and_then(|i| s.last().nodes.get(i))
            .map(|n| (n.name, n.id))
    };
    let curves = |s: &crate::app::Scenario| find(s.last(), "a").moving.as_ref().map(|m| (*m.curves).clone());
    let a = find(s.last(), "a").id;
    assert_eq!(focused(&mut s), Some((Some("a"), a)), "Tab focused a");
    let playing = curves(&s);
    assert!(playing.is_some(), "a plays");
    s.wait(std::time::Duration::from_millis(300));
    s.act("swap", || swapped.set(true));
    s.settle().expect("a frame");
    assert!(
        find(s.last(), "a").bounds.y > find(s.last(), "b").bounds.y,
        "moved below b"
    );
    assert_eq!(find(s.last(), "a").id, a, "the same node");
    assert_eq!(focused(&mut s), Some((Some("a"), a)), "focus stays on it");
    assert_eq!(curves(&s), playing, "its animation runs on from where it started");
}

/// Where focus lies is taken once as focus moves, not each pass: frames
/// with focus at rest keep the one they took (bench: +9 allocations a
/// steady frame when every pass took it anew).
#[test]
fn focus_at_rest_is_checked_with_nothing_allocated() {
    let handle = FocusHandle::new();
    let root = div()
        .child(
            div()
                .named("outer")
                .child(div().named("f").track_focus(handle).size(20.0)),
        )
        .into_element();
    let (mut tree, mut motion, mut ts) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    let f = lay(&mut tree, &root, &mut motion, &mut ts);
    let i = f.nodes.iter().position(|n| n.name == Some("f")).expect("f");
    let state = UiState {
        focused: Some(handle.id()),
        focus_at: FocusAt::of(f, i),
        ..UiState::default()
    };
    let chain = &state.focus_at.as_ref().expect("taken").chain;
    assert_eq!(chain.first(), Some(&find(f, "f").id));
    assert!(chain.contains(&find(f, "outer").id), "its ancestors too");
    let (settled, allocations) = crate::heap::allocations(|| tree.focus_settled(&state));
    assert!(settled, "focus is where it was taken");
    assert_eq!(allocations, 0, "asked each pass: nothing allocated");
    let elsewhere = UiState {
        focus_at: FocusAt::of(tree.frame(), 0),
        ..state.clone()
    };
    assert!(!tree.focus_settled(&elsewhere), "taken elsewhere: not settled");
}

/// A node removed lets its id go: no node is named by it again, and one
/// built at its place has a new one.
#[test]
fn a_removed_node_lets_its_id_go_and_its_place_gets_a_new_one() {
    let (mut tree, mut motion, mut ts) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    let built = |with: bool| {
        let d = div().child(div().named("kept").size(4.0));
        if with { d.child(div().named("x").size(4.0)) } else { d }.into_element()
    };
    let x = find(lay(&mut tree, &built(true), &mut motion, &mut ts), "x").id;
    let held = tree.ids_held();
    lay(&mut tree, &built(false), &mut motion, &mut ts);
    assert!(!tree.holds_id(x), "let go");
    assert_eq!(tree.ids_held(), held - 1, "and no other");
    let again = find(lay(&mut tree, &built(true), &mut motion, &mut ts), "x").id;
    assert_ne!(again, x, "a new id: a stale one never names it");
    assert_eq!(again.slot(), x.slot(), "its slot reused");
    assert_eq!(again.generation(), x.generation() + 1, "a generation on");
}

/// A node hidden (`display: none`) is not unmounted: shown again, it and
/// what is below it have the ids they had.
#[test]
fn a_hidden_node_shown_again_keeps_its_id() {
    let (mut tree, mut motion, mut ts) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    let built = |shown: bool| {
        div()
            .child(
                div()
                    .named("a")
                    .size(10.0)
                    .display(if shown { Display::Block } else { Display::None })
                    .child(div().named("a.in").size(4.0)),
            )
            .child(div().named("b").size(4.0))
            .into_element()
    };
    let before = ids_named(lay(&mut tree, &built(true), &mut motion, &mut ts), ["a", "a.in", "b"]);
    let f = lay(&mut tree, &built(false), &mut motion, &mut ts);
    assert!(f.nodes.iter().all(|n| n.name != Some("a")), "hidden");
    assert!(
        tree.holds_id(before[0]) && tree.holds_id(before[1]),
        "its ids held while hidden"
    );
    let f = lay(&mut tree, &built(true), &mut motion, &mut ts);
    assert_eq!(ids_named(f, ["a", "a.in", "b"]), before);
}

/// A pass that panics leaves the tree as a new one, but its nodes built
/// again on the retry are the nodes they were: the same ids, none leaked.
#[test]
fn a_pass_that_panics_keeps_the_ids_of_the_nodes_built_again() {
    on_its_own_thread(|| {
        let boom = crate::reactive::Signal::new(false);
        let root = div()
            .children(OUTER.into_iter().enumerate().map(move |(i, n)| {
                div().named(n).height(10.0).width(move || {
                    if i == 1 && boom.get() {
                        std::panic::panic_any("a binding panicked");
                    }
                    10.0
                })
            }))
            .into_element();
        let (mut tree, mut motion, mut ts) = (LayoutTree::new(), Motion::default(), TextSystem::new());
        let before = ids_named(lay(&mut tree, &root, &mut motion, &mut ts), OUTER);
        let held = tree.ids_held();
        boom.set(true);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            lay(&mut tree, &root, &mut motion, &mut ts);
        }));
        assert!(unwound.is_err(), "the pass panicked");
        boom.set(false);
        assert_eq!(ids_named(lay(&mut tree, &root, &mut motion, &mut ts), OUTER), before);
        assert_eq!(tree.ids_held(), held, "no id leaked");
    });
}

/// The cold build carrying the window's tree gives each node standing
/// for a live one the live one's id; a node with none has a cold id.
#[test]
fn a_cold_build_gives_each_node_the_id_of_the_live_one_it_stands_for() {
    let (mut live, mut motion, mut ts) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    let ids = ids_named(lay(&mut live, &keyed_boxes([0, 1, 2]), &mut motion, &mut ts), OUTER);
    let cold = layout_carrying(
        &keyed_boxes([1, 2, 0]),
        400.0,
        300.0,
        &UiState::default(),
        &mut Motion::default(),
        &mut ts,
        Some(&live),
    );
    assert_eq!(ids_named(&cold, OUTER), ids, "adopted");
    assert!(
        cold.nodes
            .iter()
            .all(|n| n.id.domain() == crate::geometry::Domain::Live)
    );
    let fresh = layout_carrying(
        &keyed_boxes([1, 2, 0]),
        400.0,
        300.0,
        &UiState::default(),
        &mut Motion::default(),
        &mut ts,
        None,
    );
    assert!(
        fresh
            .nodes
            .iter()
            .all(|n| n.id.domain() == crate::geometry::Domain::Cold)
    );
}

/// Two nodes at one path (siblings keyed alike): each its own id.
#[test]
fn two_nodes_at_one_path_have_ids_of_their_own() {
    let (mut tree, mut motion, mut ts) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    let root = div()
        .child(div().key(1).named("x").size(4.0))
        .child(div().key(1).named("y").size(4.0))
        .into_element();
    for _ in 0..2 {
        let [x, y] = ids_named(lay(&mut tree, &root, &mut motion, &mut ts), ["x", "y"]);
        assert_ne!(x, y);
    }
    assert!(tree.duplicates() > 0, "counted");
}

/// A slot freed is reused a generation on; one whose generation would
/// overflow is retired, never reused.
#[test]
fn an_id_slot_at_its_last_generation_is_retired() {
    use crate::geometry::{Domain, Ids};
    let mut ids = Ids::new(Domain::Live);
    let a = ids.mint();
    ids.free(a);
    let b = ids.mint();
    assert_eq!((b.slot(), b.generation()), (a.slot(), a.generation() + 1));
    assert!(!ids.holds(a) && ids.holds(b));
    ids.free(a);
    assert!(ids.holds(b), "a stale id frees nothing");
    ids.set_generation(b.slot(), u32::MAX);
    let last = NodeId::from_published((u64::from(b.slot()) << 32) | u64::from(u32::MAX)).expect("an id");
    assert!(ids.holds(last));
    ids.free(last);
    assert_eq!(ids.retired(), 1);
    assert!(!ids.holds(last));
    let next = ids.mint();
    assert_ne!(next.slot(), last.slot(), "never reused");
    assert_eq!(ids.held(), 1);
}

/// K4e r1: past the 2^30 slots of a domain no slot is made (a slot's bits
/// would wrap to name slot 0's node): the allocator stops the process, in
/// release as in debug.
#[test]
fn no_slot_is_made_past_the_domains_last() {
    use crate::geometry::fresh_slot;
    assert_eq!(fresh_slot(0), Some(0));
    assert_eq!(fresh_slot((1 << 30) - 1), Some((1 << 30) - 1));
    assert_eq!(fresh_slot(1 << 30), None, "slot 2^30 would alias slot 0");
    assert_eq!(fresh_slot(usize::MAX), None);
}

// K4e r1 (reviews, Codex and Opus): an id is taken again only by a node
// that stands for the one it named, by the one correspondence rule
// (`Evidence::stands_for`); what decides its freeing is its own holder.

/// One pass of `tree`: the id of the node named "x", if shown.
fn x_id(t: &mut LayoutTree, m: &mut Motion, ts: &mut TextSystem, el: Element) -> Option<NodeId> {
    t.layout(&el, 200.0, 100.0, &UiState::default(), m, ts)
        .nodes
        .iter()
        .find(|n| n.name == Some("x"))
        .map(|n| n.id)
}

fn display_if(on: bool) -> Display {
    if on { Display::Block } else { Display::None }
}

/// `el` as the root of instance `scope`'s output (`component::marked`).
fn made_by(scope: crate::reactive::Scope, mut el: Element) -> Element {
    if let Some(c) = el.common_mut() {
        c.handlers.instance = Some(scope.id().owner_id());
    }
    el
}

fn tree3() -> (LayoutTree, Motion, TextSystem) {
    (LayoutTree::new(), Motion::default(), TextSystem::new())
}

/// Codex 1: a text built at the key a hidden div parked is another node.
#[test]
fn a_replacement_at_a_parked_key_takes_a_new_id() {
    let (mut t, mut m, mut ts) = tree3();
    let el = |on| {
        div()
            .child(div().key(99).display(display_if(on)).named("x"))
            .into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, el(true)).expect("shown");
    x_id(&mut t, &mut m, &mut ts, el(false));
    assert!(t.holds_id(first), "parked while hidden");
    let other = x_id(
        &mut t,
        &mut m,
        &mut ts,
        div().child(text("replacement").key(99).named("x")).into_element(),
    );
    assert_ne!(other, Some(first));
    assert!(!t.holds_id(first), "the hidden one went with it");
}

/// Codex 1: an accessibility action naming the hidden div that went does
/// not reach the text built at its key.
#[test]
fn a_stale_access_action_reaches_no_replacement_of_a_parked_node() {
    let (mut t, mut m, mut ts) = tree3();
    let el = |on| {
        div()
            .child(div().key(99).size(20.0).display(display_if(on)).named("x"))
            .into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, el(true)).expect("shown");
    x_id(&mut t, &mut m, &mut ts, el(false));
    x_id(
        &mut t,
        &mut m,
        &mut ts,
        div().child(text("replacement").key(99).named("x")).into_element(),
    );
    assert_eq!(crate::access::target(t.frame(), crate::access::id_of(first)), None);
}

/// Codex 1, Opus I1: another instance's node built where one hid (a
/// child, a window root) is another node.
#[test]
fn another_instance_where_one_hid_is_another_node() {
    let (a, b) = (crate::reactive::Scope::new(), crate::reactive::Scope::new());
    // A hidden child.
    let (mut t, mut m, mut ts) = tree3();
    let child = |s, on| {
        div()
            .child(made_by(
                s,
                div()
                    .key(99)
                    .size(10.0)
                    .display(display_if(on))
                    .named("x")
                    .into_element(),
            ))
            .into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, child(a, true)).expect("shown");
    x_id(&mut t, &mut m, &mut ts, child(a, false));
    assert_ne!(x_id(&mut t, &mut m, &mut ts, child(b, true)), Some(first), "a child");
    assert!(!t.holds_id(first));
    // A hidden root.
    let (mut t, mut m, mut ts) = tree3();
    let root = |s, on| made_by(s, div().size(10.0).display(display_if(on)).named("x").into_element());
    let first = x_id(&mut t, &mut m, &mut ts, root(a, true)).expect("shown");
    x_id(&mut t, &mut m, &mut ts, root(a, false));
    assert_ne!(x_id(&mut t, &mut m, &mut ts, root(b, true)), Some(first), "a root");
    assert!(!t.holds_id(first));
}

/// Opus I1: a scroller hidden and replaced by another instance's at its
/// key gives the new one none of its offset.
#[test]
fn a_hidden_scrollers_offset_does_not_reach_its_replacement() {
    let (a, b) = (crate::reactive::Scope::new(), crate::reactive::Scope::new());
    let (mut t, mut m, mut ts) = tree3();
    let list = |s, on| {
        let l = div()
            .key(99)
            .named("x")
            .height(50.0)
            .overflow_y(Overflow::Scroll)
            .display(display_if(on))
            .child(div().named("row").height(400.0));
        div().child(made_by(s, l.into_element())).into_element()
    };
    let mut state = UiState::default();
    let f = t.layout(&list(a, true), 200.0, 100.0, &state, &mut m, &mut ts);
    let first = find(f, "x").id;
    state.set_scroll(first, units2((0.0, 30.0)));
    let f = t.layout(&list(a, true), 200.0, 100.0, &state, &mut m, &mut ts);
    assert_eq!(find(f, "row").bounds.y, -30.0, "A scrolled");
    t.layout(&list(a, false), 200.0, 100.0, &state, &mut m, &mut ts);
    let f = t.layout(&list(b, true), 200.0, 100.0, &state, &mut m, &mut ts);
    assert_ne!(find(f, "x").id, first);
    assert_eq!(find(f, "row").bounds.y, 0.0, "B's row at its top");
}

/// Codex 2: after a pass that panicked, the text built at the key of the
/// div whose binding panicked is another node.
#[test]
fn a_replacement_after_a_panic_takes_a_new_id() {
    on_its_own_thread(|| {
        let (mut t, mut m, mut ts) = tree3();
        let el = |boom: bool| {
            div()
                .child(div().key(99).named("x").width(move || {
                    if boom {
                        std::panic::panic_any("binding");
                    }
                    3.0
                }))
                .into_element()
        };
        let first = x_id(&mut t, &mut m, &mut ts, el(false)).expect("shown");
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            x_id(&mut t, &mut m, &mut ts, el(true));
        }));
        assert!(unwound.is_err());
        let other = x_id(
            &mut t,
            &mut m,
            &mut ts,
            div().child(text("replacement").key(99).named("x")).into_element(),
        );
        assert_ne!(other, Some(first));
        assert!(!t.holds_id(first));
    });
}

/// Opus P1: a hidden subtree keeps its ids through a pass that panicked
/// and the retry.
#[test]
fn a_hidden_subtree_keeps_its_ids_through_a_panic() {
    on_its_own_thread(|| {
        let boom = crate::reactive::Signal::new(false);
        let (mut t, mut m, mut ts) = tree3();
        let el = |on: bool| {
            div()
                .child(div().named("b").height(10.0).width(move || {
                    if boom.get() {
                        std::panic::panic_any("binding");
                    }
                    10.0
                }))
                .child(
                    div()
                        .named("h")
                        .display(display_if(on))
                        .child(div().named("x").size(4.0).child(div().named("y").size(2.0))),
                )
                .into_element()
        };
        let f = lay(&mut t, &el(true), &mut m, &mut ts);
        let before = ids_named(f, ["h", "x", "y"]);
        lay(&mut t, &el(false), &mut m, &mut ts);
        boom.set(true);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            lay(&mut t, &el(false), &mut m, &mut ts);
        }));
        assert!(unwound.is_err());
        boom.set(false);
        lay(&mut t, &el(false), &mut m, &mut ts);
        assert!(before.iter().all(|&id| t.holds_id(id)), "held while hidden");
        assert_eq!(
            ids_named(lay(&mut t, &el(true), &mut m, &mut ts), ["h", "x", "y"]),
            before
        );
    });
}

/// Codex 3: an animated node replaced (no exit) lets its id go, and a node
/// built there later does not take it back.
#[test]
fn an_animated_node_replaced_lets_its_id_go() {
    let (mut t, mut m, mut ts) = tree3();
    let el = || {
        div()
            .child(div().animation(Animation::pulse()).key(99).named("x"))
            .into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, el()).expect("shown");
    x_id(
        &mut t,
        &mut m,
        &mut ts,
        div().child(text("replacement").key(99).named("x")).into_element(),
    );
    assert!(!t.holds_id(first), "the replaced div without an exit is let go");
    assert_ne!(
        x_id(&mut t, &mut m, &mut ts, el()),
        Some(first),
        "and its id never comes back"
    );
}

/// Codex 4: hiding a parent keeps the ids a child of it had parked.
#[test]
fn hiding_a_parent_keeps_what_its_hidden_child_parked() {
    let (mut t, mut m, mut ts) = tree3();
    let el = |a, b| {
        div()
            .child(
                div()
                    .display(display_if(a))
                    .child(div().display(display_if(b)).named("x")),
            )
            .into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, el(true, true)).expect("shown");
    x_id(&mut t, &mut m, &mut ts, el(true, false));
    assert!(t.holds_id(first));
    x_id(&mut t, &mut m, &mut ts, el(false, false));
    assert!(t.holds_id(first), "held with its parent");
    assert_eq!(x_id(&mut t, &mut m, &mut ts, el(true, true)), Some(first));
}

/// Codex 4, the control: a hidden child whose parent went lets its id go.
#[test]
fn a_hidden_child_whose_parent_went_lets_its_id_go() {
    let (mut t, mut m, mut ts) = tree3();
    let el = |on| {
        div()
            .child(div().child(div().display(display_if(on)).named("x")))
            .into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, el(true)).expect("shown");
    x_id(&mut t, &mut m, &mut ts, el(false));
    x_id(&mut t, &mut m, &mut ts, div().into_element());
    assert!(!t.holds_id(first));
    // And one whose hidden parent went, nested.
    let (mut t, mut m, mut ts) = tree3();
    let el = |a, b| {
        div()
            .child(
                div()
                    .display(display_if(a))
                    .child(div().display(display_if(b)).named("x")),
            )
            .into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, el(true, true)).expect("shown");
    x_id(&mut t, &mut m, &mut ts, el(true, false));
    x_id(&mut t, &mut m, &mut ts, el(false, false));
    x_id(&mut t, &mut m, &mut ts, div().into_element());
    assert!(!t.holds_id(first), "nested");
}

/// Codex 5: the window's root and a layer's root keep their ids hidden.
#[test]
fn a_root_hidden_and_shown_keeps_its_id() {
    let (mut t, mut m, mut ts) = tree3();
    let el = |on| div().display(display_if(on)).named("x").into_element();
    let first = x_id(&mut t, &mut m, &mut ts, el(true)).expect("shown");
    x_id(&mut t, &mut m, &mut ts, el(false));
    x_id(&mut t, &mut m, &mut ts, el(false));
    assert_eq!(x_id(&mut t, &mut m, &mut ts, el(true)), Some(first), "the window's");
    let (mut t, mut m, mut ts) = tree3();
    let el = |on| {
        div()
            .child(deferred(
                crate::element::Positioning::At { x: 0.0, y: 0.0 },
                div().named("x").size(5.0).display(display_if(on)),
            ))
            .into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, el(true)).expect("shown");
    x_id(&mut t, &mut m, &mut ts, el(false));
    x_id(&mut t, &mut m, &mut ts, el(false));
    assert_eq!(x_id(&mut t, &mut m, &mut ts, el(true)), Some(first), "a layer's");
    // A layer no longer declared lets its hidden root's id go.
    x_id(&mut t, &mut m, &mut ts, el(false));
    x_id(&mut t, &mut m, &mut ts, div().into_element());
    assert!(!t.holds_id(first), "gone with its layer");
}

/// Codex 1 (components): another component at the key of one whose
/// output hid is another node.
#[test]
fn another_component_where_ones_output_hid_is_another_node() {
    let stage = crate::reactive::Signal::new(0);
    let root = crate::reactive::Scope::detached().run(|| {
        crate::component::Root::new(move || {
            div()
                .child(crate::component::dynamic_view(
                    move || stage.get() < 2,
                    move |&first| {
                        crate::once::component(move || {
                            div()
                                .named("x")
                                .size(4.0)
                                .display(move || display_if(!first || stage.get() == 0))
                        })
                        .key(99_u64)
                    },
                ))
                .into_element()
        })
    });
    let (mut t, mut m, mut ts) = tree3();
    let first = x_id(&mut t, &mut m, &mut ts, root.resolve()).expect("shown");
    stage.set(1);
    assert_eq!(x_id(&mut t, &mut m, &mut ts, root.resolve()), None);
    stage.set(2);
    assert_ne!(x_id(&mut t, &mut m, &mut ts, root.resolve()), Some(first));
}

/// One pass of `t` judged by referee `r` (D039): its verdict.
#[cfg(debug_assertions)]
fn judged(
    r: &mut super::referee::Referee,
    t: &mut LayoutTree,
    m: &mut Motion,
    ts: &mut TextSystem,
    el: &Element,
) -> Result<(), String> {
    let f = t.layout(el, 200.0, 100.0, &UiState::default(), m, ts);
    r.check(el, f)
}

/// Codex PLAUSIBLE, Opus P2: the identity referee sees an identity the
/// live tree gave wrongly. With the live tree's correspondence check
/// skipped (a test's fault), a text built at a hidden div's key takes the
/// div's id; the referee, from the declarations alone, refutes it.
#[cfg(debug_assertions)]
#[test]
fn the_referee_sees_an_id_given_to_a_node_that_does_not_stand_for_it() {
    let el = |on| {
        div()
            .child(div().key(99).size(4.0).display(display_if(on)).named("x"))
            .into_element()
    };
    let replaced = div().child(text("replacement").key(99).named("x")).into_element();
    for faulty in [true, false] {
        let (mut t, mut m, mut ts) = tree3();
        let mut r = super::referee::Referee::default();
        judged(&mut r, &mut t, &mut m, &mut ts, &el(true)).expect("shown");
        judged(&mut r, &mut t, &mut m, &mut ts, &el(false)).expect("hidden");
        t.faults.skip_correspondence = faulty;
        let verdict = judged(&mut r, &mut t, &mut m, &mut ts, &replaced);
        assert_eq!(verdict.is_err(), faulty, "faulty {faulty}: {verdict:?}");
    }
}

// K4e r2 (reviews, Codex and Opus): identity is inherited down the tree. A
// node takes a waiting id only when, besides standing for the node that
// held it, its parent is that node's parent (the same id; a layer's root,
// the same declaring node).

/// The ids of the nodes named `names` in `f`, `None` for one not shown.
fn named_ids<const N: usize>(f: &Frame, names: [&str; N]) -> [Option<NodeId>; N] {
    names.map(|n| f.nodes.iter().find(|x| x.name == Some(n)).map(|x| x.id))
}

/// Declared keys followed between two frames, apart from any id map: each
/// node named in both keeps its id, and no two named nodes share one.
fn follows(before: &[Option<NodeId>], after: &[Option<NodeId>]) {
    for (k, (b, a)) in before.iter().zip(after).enumerate() {
        if b.is_some() && a.is_some() {
            assert_eq!(a, b, "named node {k} keeps its id");
        }
    }
    let shown: Vec<NodeId> = after.iter().flatten().copied().collect();
    let distinct: std::collections::HashSet<NodeId> = shown.iter().copied().collect();
    assert_eq!(distinct.len(), shown.len(), "no two named nodes share an id: {after:?}");
}

/// A component's output at key 99 of a div: `which` picks one of two
/// components, each rendering `out(stage)`.
fn keyed_component(
    stage: crate::reactive::Signal<u32>,
    out: impl Fn(crate::Signal<u32>) -> Element + Copy + 'static,
) -> crate::component::Root {
    crate::reactive::Scope::detached().run(|| {
        // This direct layout harness has no pipeline to settle pending exits.
        crate::component::publish_exits_play(false);
        crate::component::Root::new(move || {
            div()
                .child(crate::component::dynamic_view(
                    move || stage.get() < 2,
                    move |_| crate::once::component(move || out(stage)).key(99_u64),
                ))
                .into_element()
        })
    })
}

/// Codex (kept) `parked_child_of_replaced_component`, Opus I1a and the
/// nested variant: a child (and a grandchild) the old instance hid takes
/// no id below the new instance's root, and an access action naming it
/// reaches nothing.
#[test]
fn a_new_instances_children_take_none_of_what_its_predecessor_hid() {
    let stage = crate::reactive::Signal::new(0_u32);
    let root = keyed_component(stage, |s| {
        div()
            .named("parent")
            .child(
                div()
                    .key(7)
                    .size(5.0)
                    .named("x")
                    .display(move || display_if(s.get() != 1)),
            )
            .child(
                div().key(8).size(5.0).child(
                    div()
                        .key(9)
                        .size(3.0)
                        .named("y")
                        .display(move || display_if(s.get() != 1)),
                ),
            )
            .into_element()
    });
    let (mut t, mut m, mut ts) = tree3();
    let [parent, x, y] = named_ids(lay(&mut t, &root.resolve(), &mut m, &mut ts), ["parent", "x", "y"]);
    let (x, y) = (x.expect("x"), y.expect("y"));
    stage.set(1);
    lay(&mut t, &root.resolve(), &mut m, &mut ts);
    assert!(t.holds_id(x) && t.holds_id(y), "parked while hidden");
    stage.set(2);
    let [parent2, x2, y2] = named_ids(lay(&mut t, &root.resolve(), &mut m, &mut ts), ["parent", "x", "y"]);
    assert_ne!(parent2, parent, "the new instance's root is new");
    assert!(x2.is_some() && y2.is_some(), "the new instance shows its own");
    assert_ne!(x2, Some(x), "a child");
    assert_ne!(y2, Some(y), "a grandchild");
    assert_eq!(crate::access::target(t.frame(), crate::access::id_of(x)), None);
    assert_eq!(crate::access::target(t.frame(), crate::access::id_of(y)), None);
    assert!(!t.holds_id(x) && !t.holds_id(y), "let go with the old instance");
}

/// Fresh Codex `replaced_owner`: a component replaced at its key gives
/// its text's id to the new one's text in no mode: hidden just before
/// (0), in a layer (1), or shown (2, the control).
#[test]
fn a_replaced_components_descendants_take_new_ids() {
    for mode in 0..3_u32 {
        let stage = crate::reactive::Signal::new(0_u32);
        let content = move |s: crate::Signal<u32>| {
            let x = text("x").named("x").display(move || display_if(s.get() != 1));
            if mode == 1 {
                div()
                    .child(deferred(crate::element::Positioning::At { x: 0.0, y: 0.0 }, x))
                    .into_element()
            } else {
                div().child(x).into_element()
            }
        };
        let root = keyed_component(stage, content);
        let (mut t, mut m, mut ts) = tree3();
        let first = x_id(&mut t, &mut m, &mut ts, root.resolve()).expect("shown");
        if mode == 0 {
            stage.set(1);
            x_id(&mut t, &mut m, &mut ts, root.resolve());
        }
        stage.set(2);
        let after = x_id(&mut t, &mut m, &mut ts, root.resolve());
        assert!(after.is_some(), "mode {mode}: shown");
        assert_ne!(after, Some(first), "mode {mode}");
    }
}

/// Opus I1c: a scroller below a component's root, hidden, then the
/// component replaced at its key: the new scroller has another id and
/// none of the offset.
#[test]
fn a_hidden_scroller_below_a_replaced_root_gives_none_of_its_offset() {
    let stage = crate::reactive::Signal::new(0_u32);
    let root = keyed_component(stage, |s| {
        div()
            .child(
                div()
                    .key(7)
                    .named("x")
                    .height(50.0)
                    .overflow_y(Overflow::Scroll)
                    .display(move || display_if(s.get() != 1))
                    .child(div().named("row").height(400.0)),
            )
            .into_element()
    });
    let (mut t, mut m, mut ts) = tree3();
    let mut state = UiState::default();
    let f = t.layout(&root.resolve(), 200.0, 100.0, &state, &mut m, &mut ts);
    let first = find(f, "x").id;
    state.set_scroll(first, units2((0.0, 30.0)));
    let f = t.layout(&root.resolve(), 200.0, 100.0, &state, &mut m, &mut ts);
    assert_eq!(find(f, "row").bounds.y, -30.0, "A scrolled");
    stage.set(1);
    t.layout(&root.resolve(), 200.0, 100.0, &state, &mut m, &mut ts);
    stage.set(2);
    let f = t.layout(&root.resolve(), 200.0, 100.0, &state, &mut m, &mut ts);
    assert_ne!(find(f, "x").id, first);
    assert_eq!(find(f, "row").bounds.y, 0.0, "B's row at its top");
}

/// Fresh Codex 1 `reorder_keyed_layers`: keyed layers reordered keep
/// their ids, each its own.
#[test]
fn keyed_layers_keep_their_ids_as_they_reorder() {
    let (mut t, mut m, mut ts) = tree3();
    let el = |flip: bool| {
        let at = crate::element::Positioning::At { x: 0.0, y: 0.0 };
        let a = deferred(at, text("a").key(1).named("a"));
        let b = deferred(at, text("b").key(2).named("b"));
        if flip {
            div().child(b).child(a)
        } else {
            div().child(a).child(b)
        }
        .into_element()
    };
    let before = named_ids(lay(&mut t, &el(false), &mut m, &mut ts), ["a", "b"]);
    let after = named_ids(lay(&mut t, &el(true), &mut m, &mut ts), ["a", "b"]);
    follows(&before, &after);
}

/// Fresh Codex 1 `cold_keyed_layers`: with the cold check on, a frame that
/// swapped two keyed layers' ids does not pass: the ids follow the keys.
#[test]
fn keyed_layers_reordered_pass_the_cold_check_with_their_own_ids() {
    let flip = crate::reactive::Signal::new(false);
    let mut s = crate::Scenario::measuring(
        move || {
            div()
                .child(crate::component::each(
                    move || if flip.get() { vec![2_u64, 1] } else { vec![1, 2] },
                    |key| *key,
                    |row| {
                        let key = row.key();
                        let name = if key == 1 { "a" } else { "b" };
                        crate::element::deferred_at(
                            move || crate::element::Positioning::At {
                                x: if row.index() == 0 { 0.0 } else { 20.0 },
                                y: 0.0,
                            },
                            text(name).key(key).named(name),
                        )
                    },
                ))
                .into_element()
        },
        200,
        100,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.frame("before").expect("a frame");
    let before = named_ids(s.last(), ["a", "b"]);
    let positions = [find(s.last(), "a").bounds.x, find(s.last(), "b").bounds.x];
    assert!(positions[0] < positions[1]);
    flip.set(true);
    s.frame("after").expect("a frame");
    follows(&before, &named_ids(s.last(), ["a", "b"]));
    assert_eq!([find(s.last(), "b").bounds.x, find(s.last(), "a").bounds.x], positions);
}

/// Fresh Codex 3 `show_ancestor_while_inner_stays_hidden`: an ancestor
/// shown while a node below it stays hidden keeps that node's subtree.
#[test]
fn showing_an_ancestor_while_its_child_stays_hidden_keeps_the_childs_subtree() {
    let (mut t, mut m, mut ts) = tree3();
    let el = |a, b| {
        div()
            .child(
                div()
                    .display(display_if(a))
                    .child(div().display(display_if(b)).child(text("x").named("x"))),
            )
            .into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, el(true, true)).expect("shown");
    x_id(&mut t, &mut m, &mut ts, el(false, false));
    x_id(&mut t, &mut m, &mut ts, el(true, false));
    assert!(t.holds_id(first), "held below the hidden child");
    assert_eq!(x_id(&mut t, &mut m, &mut ts, el(true, true)), Some(first));
}

/// Fresh Codex 3 `panic_retry_hidden_ancestor`: after a pass that
/// panicked, the retry hiding the ancestor keeps its subtree's ids.
#[test]
fn a_retry_with_an_ancestor_hidden_keeps_its_subtree() {
    on_its_own_thread(|| {
        let (mut t, mut m, mut ts) = tree3();
        let el = |on: bool, boom: bool| {
            div()
                .child(
                    div()
                        .display(display_if(on))
                        .width(move || {
                            if boom {
                                std::panic::panic_any("binding");
                            }
                            4.0
                        })
                        .child(text("x").named("x")),
                )
                .into_element()
        };
        let first = x_id(&mut t, &mut m, &mut ts, el(true, false)).expect("shown");
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            x_id(&mut t, &mut m, &mut ts, el(true, true));
        }));
        assert!(unwound.is_err());
        x_id(&mut t, &mut m, &mut ts, el(false, false));
        assert_eq!(x_id(&mut t, &mut m, &mut ts, el(true, false)), Some(first));
    });
}

/// Fresh Codex 4 `layer_in_hidden_ancestor`, kept Codex 5
/// `layer_under_temporarily_hidden_anchor`: a layer declared below a node
/// hidden and shown again (an ancestor of its declaring node, or that
/// node itself) keeps its id; one no longer declared lets it go.
#[test]
fn a_layer_declared_below_a_hidden_node_keeps_its_id() {
    let at = crate::element::Positioning::At { x: 0.0, y: 0.0 };
    // Its declaring node's ancestor hidden.
    let (mut t, mut m, mut ts) = tree3();
    let el = |on| {
        div()
            .child(
                div()
                    .display(display_if(on))
                    .child(div().child(deferred(at, text("x").named("x")))),
            )
            .into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, el(true)).expect("shown");
    assert_eq!(x_id(&mut t, &mut m, &mut ts, el(false)), None);
    assert!(t.holds_id(first), "held with its declaration");
    assert_eq!(x_id(&mut t, &mut m, &mut ts, el(true)), Some(first), "an ancestor");
    // Its declaring node hidden.
    let (mut t, mut m, mut ts) = tree3();
    let layer = deferred(at, div().size(4.0).named("x")).into_element();
    let el = |on| {
        div()
            .child(div().display(display_if(on)).child(layer.clone()))
            .into_element()
    };
    let first = x_id(&mut t, &mut m, &mut ts, el(true)).expect("shown");
    assert_eq!(x_id(&mut t, &mut m, &mut ts, el(false)), None);
    assert_eq!(
        x_id(&mut t, &mut m, &mut ts, el(true)),
        Some(first),
        "its declaring node"
    );
    // The hidden declaration gone: the layer's id goes with it.
    x_id(&mut t, &mut m, &mut ts, el(false));
    x_id(&mut t, &mut m, &mut ts, div().into_element());
    assert!(!t.holds_id(first), "gone with its declaration");
}

/// K4e r3, broken variant (b): the identity referee sees a layer take the
/// id of one of its declaring node's in-flow children. With held layers
/// matched among the node's children too (a test's fault, D039's alias), a
/// child hidden, then wrapped in a layer, takes the in-flow node's id when
/// shown; the referee, from the declarations alone, refutes it.
#[cfg(debug_assertions)]
#[test]
fn the_referee_sees_a_layer_take_an_in_flow_childs_id() {
    let at = crate::element::Positioning::At { x: 0.0, y: 0.0 };
    let el = |layer: bool, hide: bool| {
        let x = text("x").named("x").display(display_if(!hide));
        let kid = if layer {
            deferred(at, x).into_element()
        } else {
            x.into_element()
        };
        div().child(div().child(kid)).into_element()
    };
    for faulty in [true, false] {
        let (mut t, mut m, mut ts) = tree3();
        let mut r = super::referee::Referee::default();
        t.faults.merge_layer_lists = faulty;
        judged(&mut r, &mut t, &mut m, &mut ts, &el(false, false)).expect("in flow");
        let first = find(t.frame(), "x").id;
        judged(&mut r, &mut t, &mut m, &mut ts, &el(false, true)).expect("hidden");
        judged(&mut r, &mut t, &mut m, &mut ts, &el(true, true)).expect("wrapped, hidden");
        let verdict = judged(&mut r, &mut t, &mut m, &mut ts, &el(true, false));
        let took = t.frame().nodes.iter().find(|n| n.name == Some("x")).map(|n| n.id);
        assert_eq!(took == Some(first), faulty, "the fault takes it, the rule does not");
        assert_eq!(verdict.is_err(), faulty, "faulty {faulty}: {verdict:?}");
    }
}

/// K4e r3, broken variant (d): with an offstage child released instead of
/// retained (a test's fault), a child hidden and shown again comes back a
/// new node; the referee, declared all along, refutes it (A, kept).
#[cfg(debug_assertions)]
#[test]
fn the_referee_sees_a_hidden_child_dropped() {
    let el = |hide: bool| {
        div()
            .child(div().named("x").size(4.0).display(display_if(!hide)))
            .into_element()
    };
    for faulty in [true, false] {
        let (mut t, mut m, mut ts) = tree3();
        let mut r = super::referee::Referee::default();
        t.faults.drop_offstage = faulty;
        judged(&mut r, &mut t, &mut m, &mut ts, &el(false)).expect("shown");
        let first = find(t.frame(), "x").id;
        judged(&mut r, &mut t, &mut m, &mut ts, &el(true)).expect("hidden");
        let verdict = judged(&mut r, &mut t, &mut m, &mut ts, &el(false));
        assert_eq!(
            find(t.frame(), "x").id != first,
            faulty,
            "the fault drops it, the rule keeps it"
        );
        assert_eq!(verdict.is_err(), faulty, "faulty {faulty}: {verdict:?}");
    }
}

/// K4e r4, broken variant (f): with the window root matched by what it
/// stands for alone, its segment ignored (a test's fault), a root whose
/// key changed keeps its id and its children theirs; the referee, from the
/// declarations alone, refutes it (C, removed is new).
#[cfg(debug_assertions)]
#[test]
fn the_referee_sees_a_root_keep_its_id_across_a_key() {
    let el = |key: u64| div().key(key).named("root").child(div().named("item")).into_element();
    for faulty in [true, false] {
        let (mut t, mut m, mut ts) = tree3();
        let mut r = super::referee::Referee::default();
        t.faults.root_ignores_segment = faulty;
        judged(&mut r, &mut t, &mut m, &mut ts, &el(1)).expect("first");
        let first = find(t.frame(), "item").id;
        let verdict = judged(&mut r, &mut t, &mut m, &mut ts, &el(2));
        assert_eq!(find(t.frame(), "item").id == first, faulty, "the fault keeps it");
        assert_eq!(verdict.is_err(), faulty, "faulty {faulty}: {verdict:?}");
    }
}

/// K4e r4, broken variant (g): with the layers of a declarer that is not
/// placed left waiting, neither queued nor renewed (a test's fault), a
/// keyed child of the layer removed and declared again while its declarer
/// is hidden is the node it was when shown; the referee refutes it (C).
#[cfg(debug_assertions)]
#[test]
fn the_referee_sees_a_waiting_layer_keep_a_removed_child() {
    let el = |hidden: bool, present: bool| {
        let mut layer = div();
        if present {
            layer = layer.child(div().key(42).named("item"));
        }
        div()
            .child(
                div()
                    .display(display_if(!hidden))
                    .child(deferred(crate::element::Positioning::Fill, layer)),
            )
            .into_element()
    };
    for faulty in [true, false] {
        let (mut t, mut m, mut ts) = tree3();
        let mut r = super::referee::Referee::default();
        t.faults.unplaced_layers_wait = faulty;
        judged(&mut r, &mut t, &mut m, &mut ts, &el(false, true)).expect("shown");
        let first = find(t.frame(), "item").id;
        judged(&mut r, &mut t, &mut m, &mut ts, &el(true, false)).expect("hidden, removed");
        judged(&mut r, &mut t, &mut m, &mut ts, &el(true, true)).expect("hidden, declared again");
        let verdict = judged(&mut r, &mut t, &mut m, &mut ts, &el(false, true));
        assert_eq!(find(t.frame(), "item").id == first, faulty, "the fault keeps it");
        assert_eq!(verdict.is_err(), faulty, "faulty {faulty}: {verdict:?}");
    }
}

/// K4e r4, broken variant (h): with each keyed node written into the
/// frame at segment `Index(0)` (a test's fault), the frame names nodes no
/// declaration names; only the referee's D (every frame node pairs with a
/// declaration) sees it, as the ids themselves are right.
#[cfg(debug_assertions)]
#[test]
fn the_referee_sees_a_frame_node_no_declaration_names() {
    let el = div()
        .child(div().key(7).named("a").size(4.0))
        .child(div().key(8).named("b").size(4.0))
        .into_element();
    for faulty in [true, false] {
        let (mut t, mut m, mut ts) = tree3();
        let mut r = super::referee::Referee::default();
        t.faults.misplaced_segment = faulty;
        let verdict = judged(&mut r, &mut t, &mut m, &mut ts, &el);
        assert_eq!(verdict.is_err(), faulty, "faulty {faulty}: {verdict:?}");
        if faulty {
            assert!(verdict.is_err_and(|e| e.starts_with("D:")), "check D refutes it");
        }
    }
}

/// Fresh Codex 5 `wide_hidden`: parking N hidden siblings costs what it
/// parks, not N² (counted, not timed).
#[test]
fn parking_hidden_siblings_costs_linear() {
    let steps = |n: u64| {
        let (mut t, mut m, mut ts) = tree3();
        let mut el = div();
        for k in 0..n {
            el = el.child(div().key(k).display(Display::None));
        }
        lay(&mut t, &el.into_element(), &mut m, &mut ts);
        t.identity_steps
    };
    let (one, two, four) = (steps(1000), steps(2000), steps(4000));
    assert!(
        two <= one.saturating_mul(2).saturating_add(64) && four <= two.saturating_mul(2).saturating_add(64),
        "linear: {one}, {two}, {four}"
    );
}

// ── K4e r3, step 0: two bugs the identity generator found (seeds 3, 14,
// 21, 22), neither of them identity ──────────────────────────────────────

/// Seeds 3, 14 and 22: a parent walked (its element unchanged) hands on a
/// layer it declares after a hidden child, pass after pass.
#[test]
fn a_layer_declared_after_a_hidden_sibling_stays_open() {
    let at = crate::element::Positioning::At { x: 0.0, y: 0.0 };
    for shown_before in [false, true] {
        let (mut t, mut m, mut ts) = tree3();
        let mut kids = Vec::new();
        if shown_before {
            kids.push(div().size(3.0).into_element());
        }
        kids.push(div().size(3.0).display(Display::None).into_element());
        kids.push(deferred(at, div().size(4.0).named("x")).into_element());
        let el = div().child(div().children(kids)).into_element();
        let first = x_id(&mut t, &mut m, &mut ts, el.clone()).expect("open");
        for pass in 0..3 {
            assert_eq!(
                x_id(&mut t, &mut m, &mut ts, el.clone()),
                Some(first),
                "pass {pass}, a shown sibling before: {shown_before}"
            );
        }
    }
}

/// Seed 21: a layer whose root is hidden takes no layer number, so the
/// layer after it is placed as the frame's layer it is, and its derived
/// path and "is below" run through the node that declared it.
#[test]
fn a_hidden_layer_root_takes_no_layer_number() {
    let at = crate::element::Positioning::At { x: 0.0, y: 0.0 };
    let (mut t, mut m, mut ts) = tree3();
    let el = div()
        .child(
            div()
                .key(9)
                .named("owner")
                .size(5.0)
                .child(deferred(at, div().key(1).size(4.0).display(Display::None)))
                .child(deferred(at, div().key(2).size(4.0).named("x"))),
        )
        .into_element();
    for pass in 0..2 {
        let f = lay(&mut t, &el, &mut m, &mut ts);
        let i = f.nodes.iter().position(|n| n.name == Some("x")).expect("shown");
        let owner = f.nodes.iter().position(|n| n.name == Some("owner")).expect("owner");
        assert_eq!(f.layers.len(), 1, "pass {pass}: one layer shown");
        assert_eq!(f.nodes[i].layer, 1, "pass {pass}: the first layer shown");
        assert_eq!(f.layers[0].root, i, "pass {pass}");
        assert!(f.is_below(i, owner), "pass {pass}: below the node that declared it");
        assert_eq!(
            f.path_of(i),
            NodePath::new([PathSeg::Index(0), PathSeg::Key(9), PathSeg::Key(2)].into()),
            "pass {pass}"
        );
    }
}
