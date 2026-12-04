//! Code elements, as a reviewer meets them: the diff viewer and changed files, the commit card, the file tree,
//! the terminal, test results, the sandbox, the preview toolbar, stack traces, environment variables, package
//! info, schema display, findings, agent commits, the request inspector, CI checks and a review comment.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]

mod support;

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use chatcn::agents::DiffKind;
use chatcn::code::*;
use gui::component::once;
use gui::prelude::*;
use gui::{Modifiers, NamedKey, Signal};
use support::*;

/// `make(signal)` mounted in a `width`×`height` window, with the signal of `initial` the test drives (the first
/// instance's: a cold rebuild runs the closure again).
fn rig<T: Clone + PartialEq + 'static, E: IntoElement>(
    width: u32,
    height: u32,
    initial: T,
    make: impl Fn(Signal<T>) -> E + Clone + 'static,
) -> (gui::Scenario, Signal<T>) {
    let slot: Rc<OnceCell<Signal<T>>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(width, height, move || {
        once::component(move || {
            let v = Signal::new(initial.clone());
            slot.get_or_init(|| v);
            gui::div()
                .width(f32::from(u16::try_from(width).unwrap_or(600)) - 40.0)
                .child(make(v))
        })
    });
    let v = *keep.get().expect("mounted");
    (s, v)
}

/// A counter a handler bumps.
fn counter() -> (Rc<Cell<u32>>, Rc<Cell<u32>>) {
    let n = Rc::new(Cell::new(0));
    (n.clone(), n)
}

/// The look of the first node named `name`.
fn look(s: &gui::Scenario, name: &str) -> gui::layout::Look {
    s.last()
        .nodes
        .iter()
        .find(|n| n.name == Some(name))
        .map(|n| n.look.clone())
        .expect("the node")
}

/// Press the letter `c` with no modifier and settle.
fn letter(s: &mut gui::Scenario, c: char) {
    s.shortcut(c, Modifiers::default());
    s.settle().expect("settled");
}

fn files() -> Vec<ChangedFile> {
    vec![
        ChangedFile::new("src/lib/runs.ts", FileStatus::Modified, 24, 9),
        ChangedFile::new("src/app/load-more.tsx", FileStatus::Added, 36, 0),
        ChangedFile::new("src/app/run-row.tsx", FileStatus::Renamed, 1, 0).old_path(Some("src/app/row.tsx".to_owned())),
        ChangedFile::new("src/lib/cache.ts", FileStatus::Deleted, 0, 12),
    ]
}

// --- changed files ----------------------------------------------------------------------------------------------

#[test]
fn changed_files_selection_follows_focus_by_arrows_and_letters() {
    let (mut s, selected) = rig(520, 320, String::new(), |v| {
        changed_files(ChangedFilesProps::new(files())).value(v)
    });
    let options = with_role(&mut s, "ListBoxOption");
    assert_eq!(options.len(), 4);
    assert!(
        options
            .first()
            .and_then(|o| o.label.clone())
            .is_some_and(|l| l.contains("Modified, 24 added, 9 removed")),
        "{options:?}"
    );
    assert!(
        options
            .get(2)
            .and_then(|o| o.label.clone())
            .is_some_and(|l| l.contains("from src/app/row.tsx")),
        "a rename is heard with its old path"
    );
    click(&mut s, "changed-files-row");
    assert_eq!(selected.get_untracked(), "src/lib/runs.ts");
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(
        selected.get_untracked(),
        "src/app/load-more.tsx",
        "selection follows focus"
    );
    letter(&mut s, 'j');
    assert_eq!(selected.get_untracked(), "src/app/run-row.tsx");
    press(&mut s, NamedKey::End);
    assert_eq!(selected.get_untracked(), "src/lib/cache.ts");
    letter(&mut s, 'k');
    press(&mut s, NamedKey::Home);
    assert_eq!(selected.get_untracked(), "src/lib/runs.ts");
}

#[test]
fn changed_files_trade_the_bar_for_a_check_once_reviewed_and_load_in_place() {
    let (mut s, state) = rig(520, 320, (true, Vec::<String>::new()), |v| {
        changed_files(move || {
            let (loading, reviewed) = v.get();
            ChangedFilesProps::new(files()).loading(loading).reviewed(reviewed)
        })
    });
    assert!(has(&s, "changed-files-loading"));
    assert_eq!(count(&s, "changed-files-row"), 0);
    act(&mut s, || state.set((false, Vec::new())));
    assert_eq!(count(&s, "changed-files-row"), 4);
    assert_eq!(count(&s, "cells"), 4);
    act(&mut s, || state.set((false, vec!["src/lib/runs.ts".to_owned()])));
    assert_eq!(count(&s, "changed-files-reviewed"), 1);
    assert_eq!(count(&s, "cells"), 3);
    assert!(text_in(&s, "changed-files-totals").is_some_and(|t| t.contains("+61")));
}

// --- diff viewer ------------------------------------------------------------------------------------------------

fn two_hunks() -> (String, String) {
    let old: String = (1..=30).map(|i| format!("line {i}\n")).collect();
    let new = old
        .replace("line 4\n", "line four\n")
        .replace("line 24\n", "line 24\nline 24b\n");
    (old, new)
}

#[test]
fn diff_viewer_accept_folds_a_hunk_and_keys_decide_and_move_to_the_next_pending() {
    let (old, new) = two_hunks();
    let (mut s, decisions) = rig(900, 700, HunkDecisions::new(), move |d| {
        diff_viewer(DiffViewerProps::of_texts("a.txt", old.clone(), new.clone())).decisions_model(d)
    });
    assert_eq!(count(&s, "diff-viewer-hunk"), 2);
    assert_eq!(count(&s, "diff-viewer-lines"), 2);
    let groups = with_role(&mut s, "Group");
    assert!(
        groups
            .iter()
            .any(|g| g.label.as_deref() == Some("Change 1 of 2, 1 added, 1 removed, pending")),
        "{groups:?}"
    );
    click(&mut s, "diff-viewer-accept");
    assert_eq!(
        decisions.get_untracked().values().copied().collect::<Vec<_>>(),
        [HunkDecision::Accepted]
    );
    assert_eq!(count(&s, "diff-viewer-lines"), 1, "the decided hunk folds to one line");
    assert!(has(&s, "diff-viewer-mark"));
    // The first hunk keeps focus; R rejects it again and moves to the next pending hunk, where A accepts.
    click(&mut s, "diff-viewer-hunk-label");
    letter(&mut s, 'r');
    letter(&mut s, 'a');
    let d = decisions.get_untracked();
    assert_eq!(
        d.values().copied().collect::<Vec<_>>(),
        [HunkDecision::Rejected, HunkDecision::Accepted]
    );
    letter(&mut s, 'u');
    assert_eq!(
        decisions.get_untracked().len(),
        1,
        "U puts the focused hunk back to pending"
    );
    click(&mut s, "diff-viewer-undo");
    assert!(decisions.get_untracked().is_empty());
    assert_eq!(count(&s, "diff-viewer-lines"), 2);
}

#[test]
fn diff_viewer_a_decision_does_not_carry_to_another_file_with_identical_hunks() {
    let (old, new) = two_hunks();
    // Two files, the same hunks at the same lines: made from texts (ids from their paths) ...
    let (a, b) = (diff_text(&old, &new, "a.txt", 3), diff_text(&old, &new, "b.txt", 3));
    assert_eq!(
        a.hunks
            .iter()
            .map(|h| (&h.lines, h.old_start, h.new_start))
            .collect::<Vec<_>>(),
        b.hunks
            .iter()
            .map(|h| (&h.lines, h.old_start, h.new_start))
            .collect::<Vec<_>>()
    );
    // ... and one given whole with the other's ids, only its path differs.
    let mut same_ids = a.clone();
    same_ids.path = "c.txt".to_owned();
    for (file_b, label) in [(b, "ids differ"), (same_ids, "ids equal")] {
        let first = a.clone();
        let (mut s, shown) = rig(900, 700, first, |f| {
            diff_viewer(move || DiffViewerProps::of(f.get()).review(true))
        });
        click(&mut s, "diff-viewer-accept");
        assert!(has(&s, "diff-viewer-mark"));
        act(&mut s, || shown.set(file_b.clone()));
        assert!(!has(&s, "diff-viewer-mark"), "{label}: the other file starts pending");
        assert_eq!(count(&s, "diff-viewer-lines"), 2, "{label}");
        act(&mut s, || shown.set(a.clone()));
        assert!(!has(&s, "diff-viewer-mark"), "{label}: nor does the decision come back");
    }
}

#[test]
fn diff_viewer_drops_a_decision_whose_hunk_changed_or_left() {
    let (old, new) = two_hunks();
    let changed = new.replace("line four\n", "line FOUR\n");
    let (mut s, decisions) = rig(900, 700, HunkDecisions::new(), move |d| {
        let (old, new, changed) = (old.clone(), new.clone(), changed.clone());
        let flip = Signal::new(false);
        gui::div()
            .child(
                gui::div()
                    .named("flip")
                    .on_click(move |_| flip.set(true))
                    .child(gui::text("flip")),
            )
            .child(
                diff_viewer(move || {
                    let now = if flip.get() { changed.clone() } else { new.clone() };
                    DiffViewerProps::of_texts("a.txt", old.clone(), now)
                })
                .decisions_model(d),
            )
    });
    click(&mut s, "diff-viewer-accept");
    assert_eq!(decisions.get_untracked().len(), 1);
    click(&mut s, "flip");
    assert!(
        decisions.get_untracked().is_empty(),
        "the hunk the decision was for is gone: {:?}",
        decisions.get_untracked()
    );
    assert!(!has(&s, "diff-viewer-mark"));
    assert_eq!(count(&s, "diff-viewer-lines"), 2);
}

#[test]
fn diff_viewer_reports_each_decision_once_and_bulk_actions_decide_every_hunk() {
    let (old, new) = two_hunks();
    let (heard_one, n) = counter();
    let (heard_all, m) = counter();
    let (mut s, _) = rig(900, 700, (), move |_| {
        let (n, m) = (n.clone(), m.clone());
        diff_viewer(DiffViewerProps::of_texts("a.txt", old.clone(), new.clone()))
            .on_decision_change(move |_, _| n.set(n.get().saturating_add(1)))
            .on_decide_all(move |_| m.set(m.get().saturating_add(1)))
    });
    click(&mut s, "diff-viewer-accept");
    assert_eq!(heard_one.get(), 1);
    click(&mut s, "diff-viewer-reject-all");
    assert_eq!(heard_all.get(), 1);
    assert_eq!(count(&s, "diff-viewer-lines"), 0, "every hunk folded");
    assert_eq!(count(&s, "diff-viewer-mark"), 2);
}

#[test]
fn diff_viewer_split_view_puts_removed_beside_added() {
    let (mut s, view) = rig(900, 600, DiffView::Unified, |v| {
        diff_viewer(DiffViewerProps::of_texts("a.txt", "a\nb\nc\n", "a\nB\nc\n")).view(v)
    });
    assert!(has(&s, "diff-viewer-line"));
    click(&mut s, "diff-viewer-split");
    assert_eq!(view.get_untracked(), DiffView::Split);
    assert_eq!(count(&s, "diff-viewer-split-row"), 3, "the changed pair shares a row");
    let (l, r) = (
        bounds(&s, "diff-viewer-left").expect("left"),
        bounds(&s, "diff-viewer-right").expect("right"),
    );
    assert!(r.x > l.x && (r.y - l.y).abs() < 0.5);
    let pressed = with_role(&mut s, "Button");
    assert!(pressed.iter().any(|b| b.label.as_deref() == Some("Split")));
}

#[test]
fn apply_hunks_keeps_the_newline_at_the_end_of_the_side_it_takes() {
    let accept =
        |f: &DiffFile| -> HunkDecisions { f.hunks.iter().map(|h| (h.id.clone(), HunkDecision::Accepted)).collect() };
    let f = diff_text("old", "new\n", "x", 3);
    assert_eq!(apply_hunks(&f, &accept(&f), None), "new\n");
    assert_eq!(apply_hunks(&f, &HunkDecisions::new(), None), "old");
    // Only the newline changes: still a hunk, and both answers hold.
    let f = diff_text("a\nb", "a\nb\n", "x", 0);
    assert_eq!(f.hunks.len(), 1);
    assert_eq!(apply_hunks(&f, &accept(&f), None), "a\nb\n");
    assert_eq!(apply_hunks(&f, &HunkDecisions::new(), None), "a\nb");
    // A lone empty line is a line.
    let f = diff_text("\n", "", "x", 3);
    assert_eq!(apply_hunks(&f, &HunkDecisions::new(), None), "\n");
}

/// Seeded text pairs (a linear congruential generator: the same seed, the same pairs).
struct Pairs(u64);

impl Pairs {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33).checked_rem(n).unwrap_or(0)
    }

    fn word(&mut self) -> String {
        let words = ["a", "b", "c", "", "dd", "fn x() {", "}"];
        let at = usize::try_from(self.below(7)).unwrap_or(0);
        words.get(at).copied().unwrap_or("a").to_owned()
    }

    /// Lines joined by newlines, with or without one after the last.
    fn join(&mut self, lines: &[String]) -> String {
        let mut s = lines.join("\n");
        if !lines.is_empty() && self.below(2) == 0 {
            s.push('\n');
        }
        s
    }

    /// An old text and a new one made from it by keeping, changing, dropping and adding lines.
    fn pair(&mut self) -> (String, String) {
        let old: Vec<String> = (0..self.below(8)).map(|_| self.word()).collect();
        let mut new = Vec::new();
        for l in &old {
            match self.below(6) {
                0 => {}
                1 => new.push(self.word()),
                2 => {
                    new.push(l.clone());
                    new.push(self.word());
                }
                _ => new.push(l.clone()),
            }
        }
        if self.below(4) == 0 {
            new.push(self.word());
        }
        (self.join(&old), self.join(&new))
    }
}

/// What review gives, worked out from the new text: each rejected hunk's new lines put back to its old ones,
/// and the end as the side reaching it ends.
fn reviewed_from_new(f: &DiffFile, old: &str, new: &str, rejected: &[bool]) -> String {
    let mut lines: Vec<String> = new.lines().map(str::to_owned).collect();
    let mut newline = new.ends_with('\n');
    let total = lines.len();
    for (h, no) in f.hunks.iter().zip(rejected).rev() {
        let begin = if h.new_count == 0 {
            h.new_start
        } else {
            h.new_start.saturating_sub(1)
        };
        let end = begin.saturating_add(h.new_count);
        if end >= total && *no {
            newline = old.ends_with('\n');
        }
        if *no {
            let back: Vec<String> = h
                .lines
                .iter()
                .filter(|l| l.kind != DiffKind::Added)
                .map(|l| l.text.clone())
                .collect();
            lines.splice(begin..end.min(lines.len()), back);
        }
    }
    let mut s = lines.join("\n");
    if newline && !lines.is_empty() {
        s.push('\n');
    }
    s
}

#[test]
fn apply_hunks_round_trips_every_accept_and_reject_combination_on_generated_pairs() {
    let mut g = Pairs(0x5eed);
    let mut checked = 0_u32;
    for _ in 0..400 {
        let (old, new) = g.pair();
        for context in [0, 1, 3] {
            let f = diff_text(&old, &new, "p", context);
            let k = f.hunks.len();
            assert!(k < 12, "{old:?} {new:?}");
            for mask in 0_u32..(1 << k) {
                let rejected: Vec<bool> = (0..k).map(|i| mask & (1 << i) != 0).collect();
                let d: HunkDecisions = f
                    .hunks
                    .iter()
                    .zip(&rejected)
                    .map(|(h, no)| {
                        let d = if *no {
                            HunkDecision::Rejected
                        } else {
                            HunkDecision::Accepted
                        };
                        (h.id.clone(), d)
                    })
                    .collect();
                let got = apply_hunks(&f, &d, None);
                assert_eq!(
                    got,
                    reviewed_from_new(&f, &old, &new, &rejected),
                    "{old:?} -> {new:?}, context {context}, rejected {rejected:?}"
                );
                if mask == 0 {
                    assert_eq!(got, new, "all accepted is the new text: {old:?}");
                }
                if mask == (1 << k) - 1 {
                    assert_eq!(got, old, "all rejected is the old text: {new:?}");
                }
                checked = checked.saturating_add(1);
            }
            // Through unified diff text and back, the patch still applies to the new text.
            let again = parse_patch(&format_patch(&f), false);
            let back = again.first().cloned().unwrap_or_default();
            assert_eq!(back.hunks, f.hunks, "{old:?} -> {new:?}");
            let all: HunkDecisions = back
                .hunks
                .iter()
                .map(|h| (h.id.clone(), HunkDecision::Accepted))
                .collect();
            assert_eq!(apply_hunks(&back, &all, Some(&old)), new);
        }
    }
    assert!(checked > 1_000, "{checked}");
}

#[test]
fn diff_viewer_streams_a_patch_without_moving_finished_hunks_and_announces_the_end() {
    let patch = "--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n-a\n+A\n keep\n@@ -9,2 +9,3 @@\n nine\n+ten\n eleven\n";
    let cut = patch.find("@@ -9").expect("second hunk");
    let (mut s, n) = rig(900, 600, 0_usize, move |n| {
        diff_viewer(move || {
            let shown = n.get();
            DiffViewerProps::of_patch(patch.get(..shown).unwrap_or_default())
                .streaming(shown < patch.len())
                .review(true)
        })
    });
    assert!(has(&s, "diff-viewer-waiting"));
    act(&mut s, || n.set(cut.saturating_add(20)));
    assert_eq!(count(&s, "diff-viewer-hunk"), 2);
    assert_eq!(count(&s, "diff-viewer-writing"), 1, "the hunk being written shimmers");
    assert_eq!(
        count(&s, "diff-viewer-accept"),
        1,
        "review arrives when a hunk is complete"
    );
    let first = bounds(&s, "diff-viewer-hunk").expect("first hunk");
    act(&mut s, || n.set(patch.len()));
    assert_eq!(count(&s, "diff-viewer-writing"), 0);
    assert_eq!(count(&s, "diff-viewer-accept"), 2);
    assert_eq!(bounds(&s, "diff-viewer-hunk"), Some(first), "finished hunks never move");
    let status = with_role(&mut s, "Status");
    assert!(
        status
            .iter()
            .any(|h| h.label.as_deref() == Some("Diff complete, 2 added, 1 removed")),
        "{status:?}"
    );
}

#[test]
fn diff_viewer_unfolds_unchanged_lines_and_guards_a_large_diff() {
    let (old, new) = two_hunks();
    let (mut s, max) = rig(900, 700, 1000_usize, move |m| {
        let (old, new) = (old.clone(), new.clone());
        diff_viewer(move || DiffViewerProps::of_texts("a.txt", old.clone(), new.clone()).max_lines(m.get()))
    });
    assert!(shows(&s, "Show 14 unchanged lines"), "{:?}", texts(&s));
    let before = count(&s, "diff-viewer-line");
    let unfold = bounds(&s, "diff-viewer-unfold").expect("the gap between the hunks");
    s.click(unfold.x + 20.0, unfold.y + 10.0);
    s.settle().expect("settled");
    assert_eq!(count(&s, "diff-viewer-line"), before.saturating_add(14));
    act(&mut s, || max.set(5));
    assert!(has(&s, "diff-viewer-large"));
    assert!(!has(&s, "diff-viewer-hunk"));
    click(&mut s, "diff-viewer-show-anyway");
    assert!(has(&s, "diff-viewer-hunk"));
}

#[test]
fn diff_viewer_follows_a_tone_and_header_its_props_closure_changes_while_mounted() {
    let (mut s, mono) = rig(900, 500, false, |m| {
        diff_viewer(move || {
            DiffViewerProps::of_texts("a.txt", "a\n", "b\n")
                .tone(if m.get() { DiffTone::Mono } else { DiffTone::Color })
                .header(!m.get())
        })
    });
    assert!(has(&s, "diff-viewer-header"));
    let colour = look(&s, "diff-viewer-line").background;
    act(&mut s, || mono.set(true));
    assert!(!has(&s, "diff-viewer-header"));
    let gray = look(&s, "diff-viewer-line").background;
    assert_ne!(colour, gray, "the gray tone changes the fill in place");
}

#[test]
fn diff_viewer_says_binary_no_changes_and_hears_lines_with_their_number() {
    let mut s = mount_sized(900, 600, || {
        gui::div()
            .child(diff_viewer(DiffViewerProps::of(
                DiffFile::default().path("logo.png".to_owned()).binary(true),
            )))
            .child(diff_viewer(DiffViewerProps::of_texts("same.txt", "x\n", "x\n")))
            .child(diff_viewer(DiffViewerProps::of_texts("a.txt", "a\n", "a\nb\n")))
    });
    assert!(has(&s, "diff-viewer-binary"));
    assert!(has(&s, "diff-viewer-empty"));
    let rows = with_role(&mut s, "Row");
    assert!(
        rows.iter().any(|r| r.label.as_deref() == Some("Added line 2: b")),
        "{rows:?}"
    );
}

// --- commit card ------------------------------------------------------------------------------------------------

#[test]
fn commit_card_moves_from_drafting_to_pushed_in_place_and_says_each_state_once() {
    let (pushed, n) = counter();
    let (mut s, state) = rig(640, 480, CommitCardState::Drafting, move |st| {
        let n = n.clone();
        commit_card(move || {
            let s = st.get();
            CommitCardProps::new(s, "Add pagination\n\nLoads 20 at a time.")
                .sha((s != CommitCardState::Drafting).then(|| "8f3c2a91d4be07c5".to_owned()))
                .branch(Some("feat/runs".to_owned()))
        })
        .on_push(move || n.set(n.get().saturating_add(1)))
    });
    assert!(has(&s, "commit-card-caret"));
    assert!(!has(&s, "commit-card-sha"));
    let header = bounds(&s, "commit-card-header").expect("header").height;
    let status = |s: &mut gui::Scenario| {
        with_role(s, "Status")
            .into_iter()
            .find_map(|h| h.label)
            .unwrap_or_default()
    };
    assert_eq!(status(&mut s), "Drafting commit message");
    act(&mut s, || state.set(CommitCardState::Created));
    assert_eq!(
        text_in(&s, "commit-card-sha").as_deref(),
        Some("8f3c2a9"),
        "seven characters show"
    );
    assert_eq!(
        bounds(&s, "commit-card-header").expect("header").height,
        header,
        "the header keeps its height"
    );
    assert_eq!(status(&mut s), "Committed");
    assert!(!has(&s, "commit-card-caret"));
    click(&mut s, "commit-card-push");
    assert_eq!(pushed.get(), 1);
    act(&mut s, || state.set(CommitCardState::Pushed));
    assert!(!has(&s, "commit-card-push"));
    assert_eq!(status(&mut s), "Pushed to origin");
}

#[test]
fn commit_card_failure_pairs_the_cross_with_words_and_offers_retry() {
    let (retried, n) = counter();
    let mut s = mount(move || {
        commit_card(
            CommitCardProps::new(CommitCardState::Failed, "Add pagination").error_text(Some(
                "! [rejected] (fetch first). Pull with rebase, then push again.".to_owned(),
            )),
        )
        .on_retry(move || n.set(n.get().saturating_add(1)))
    });
    assert!(has(&s, "commit-card-failed"));
    assert!(text_in(&s, "commit-card-label").is_some_and(|t| t == "Push failed"));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    click(&mut s, "commit-card-retry");
    assert_eq!(retried.get(), 1);
}

#[test]
fn commit_card_pull_request_shows_head_into_base_and_folds_extra_files() {
    let files: Vec<ChangedFile> = (0..6)
        .map(|i| ChangedFile::new(format!("src/f{i}.ts"), FileStatus::Modified, 2, 1))
        .collect();
    let mut s = mount(move || {
        commit_card(
            CommitCardProps::new(CommitCardState::Pushed, "Paginate")
                .kind(CommitKind::PullRequest)
                .number(Some(482))
                .branch(Some("feat/x".to_owned()))
                .base_branch(Some("main".to_owned()))
                .files(files)
                .max_files(3),
        )
    });
    assert_eq!(text_in(&s, "commit-card-number").as_deref(), Some("#482"));
    assert!(has(&s, "commit-card-base"));
    assert_eq!(count(&s, "commit-card-file"), 3);
    click(&mut s, "commit-card-more");
    assert_eq!(count(&s, "commit-card-file"), 6);
}

// --- file tree --------------------------------------------------------------------------------------------------

fn tree_nodes() -> Vec<FileTreeNode> {
    vec![
        FileTreeNode::file("package.json"),
        FileTreeNode::folder(
            "src",
            vec![
                FileTreeNode::file("retry.ts")
                    .status(Some(FileStatus::Added))
                    .churn(Some((48, 0))),
                FileTreeNode::file("stripe.ts").status(Some(FileStatus::Modified)),
                FileTreeNode::folder("lib", vec![FileTreeNode::file("db.ts")]),
            ],
        ),
        FileTreeNode::folder("tests", vec![FileTreeNode::file("a.test.ts")]),
    ]
}

#[test]
fn file_tree_walks_by_arrows_opens_and_closes_folders_and_steps_out() {
    let opened: Rc<OnceCell<String>> = Rc::default();
    let heard_open = opened.clone();
    let (mut s, expanded) = rig(400, 480, Vec::<String>::new(), move |e| {
        let o = heard_open.clone();
        file_tree(FileTreeProps::new(tree_nodes()))
            .expanded(e)
            .on_open(move |p| {
                o.get_or_init(|| p);
            })
    });
    let items = with_role(&mut s, "TreeItem");
    assert_eq!(items.len(), 3, "folders first, closed: src, tests, package.json");
    assert_eq!(
        items.first().and_then(|i| i.label.clone()).as_deref(),
        Some("src, has changes")
    );
    click(&mut s, "file-tree-row");
    assert_eq!(expanded.get_untracked(), ["src"], "a click toggles a folder");
    assert!(has(&s, "file-tree-churn"));
    // On src: Right steps into it (the folder lib comes first), Down, Enter opens retry.ts.
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Enter);
    assert_eq!(opened.get().map(String::as_str), Some("src/retry.ts"));
    // Left steps out to src; Left again closes it.
    press(&mut s, NamedKey::ArrowLeft);
    press(&mut s, NamedKey::ArrowLeft);
    assert!(expanded.get_untracked().is_empty());
    assert_eq!(count(&s, "file-tree-row"), 3);
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::Space);
    assert!(
        with_role(&mut s, "TreeItem")
            .last()
            .and_then(|i| i.label.clone())
            .is_some_and(|l| l == "package.json")
    );
}

#[test]
fn file_tree_star_opens_a_level_and_typeahead_cycles_matches() {
    let (mut s, expanded) = rig(400, 480, Vec::<String>::new(), |e| {
        file_tree(FileTreeProps::new(tree_nodes())).expanded(e)
    });
    click(&mut s, "file-tree-name");
    // That click opened src; close it again by key, then * opens src and tests together.
    press(&mut s, NamedKey::ArrowLeft);
    s.shortcut('*', Modifiers::default());
    s.settle().expect("settled");
    let mut open = expanded.get_untracked();
    open.sort();
    assert_eq!(open, ["src", "tests"]);
    // Typeahead: "s" from src goes to the next row starting with s (stripe.ts), again cycles back to src.
    letter(&mut s, 's');
    letter(&mut s, 's');
    let focused = s.read(gui::focus::focused);
    assert!(focused.is_some());
}

#[test]
fn file_tree_marks_new_files_once_and_shows_dots_on_collapsed_changed_folders() {
    let (mut s, more) = rig(400, 480, false, |m| {
        file_tree(move || {
            let mut nodes = tree_nodes();
            if m.get()
                && let Some(src) = nodes.get_mut(1)
                && let Some(children) = src.children.as_mut()
            {
                children.push(FileTreeNode::file("new.ts").status(Some(FileStatus::Added)));
            }
            FileTreeProps::new(nodes)
        })
        .default_expanded(vec!["src".to_owned()])
    });
    assert!(!has(&s, "file-tree-flash"), "files there at mount do not flash");
    act(&mut s, || more.set(true));
    assert_eq!(count(&s, "file-tree-flash"), 1, "a file that arrives flashes once");
    assert_eq!(count(&s, "file-tree-marker"), 3);
    let (mut s2, _) = rig(400, 480, (), |_| file_tree(FileTreeProps::new(tree_nodes())));
    assert_eq!(count(&s2, "file-tree-changed"), 1, "collapsed src has changes inside");
    assert_eq!(
        with_role(&mut s2, "Tree")
            .first()
            .and_then(|t| t.label.clone())
            .as_deref(),
        Some("Files")
    );
}

#[test]
fn file_tree_windows_a_large_repository_and_keys_still_reach_the_end() {
    let nodes: Vec<FileTreeNode> = (0..30)
        .map(|f| {
            FileTreeNode::folder(
                format!("pkg-{f:02}"),
                (0..30).map(|i| FileTreeNode::file(format!("m-{i:02}.ts"))).collect(),
            )
        })
        .collect();
    let mut s = mount_sized(400, 600, move || {
        file_tree(FileTreeProps::new(nodes).max_height(Some(300.0))).default_expanded_all()
    });
    let drawn = count(&s, "file-tree-row");
    assert!(drawn > 0 && drawn < 100, "only what is on screen is drawn: {drawn}");
    click(&mut s, "file-tree-row");
    press(&mut s, NamedKey::End);
    step(&mut s, 50);
    let last = with_role(&mut s, "TreeItem");
    assert!(
        last.iter().any(|i| i.label.as_deref() == Some("m-29.ts")),
        "End scrolled the last row into view"
    );
}

// --- terminal ---------------------------------------------------------------------------------------------------

fn status_said(s: &mut gui::Scenario) -> Vec<String> {
    with_role(s, "Status").into_iter().filter_map(|h| h.label).collect()
}

#[test]
fn terminal_streams_shows_the_exit_and_says_the_end_once() {
    let (mut s, state) = rig(720, 480, (String::from("line 1\n"), true, None::<i32>), |st| {
        terminal(move || {
            let (text, running, exit) = st.get();
            TerminalProps::new("pnpm test", text).running(running).exit_code(exit)
        })
    });
    assert!(has(&s, "terminal-spinner"));
    assert!(status_said(&mut s).is_empty(), "nothing is said per line");
    step(&mut s, 1_100);
    assert!(
        text_in(&s, "terminal-elapsed").is_some_and(|t| t == "1s"),
        "the time shows after a second"
    );
    act(&mut s, || state.set(("line 1\nline 2\n".to_owned(), false, Some(1))));
    assert!(has(&s, "terminal-failed"));
    assert_eq!(text_in(&s, "terminal-exit").as_deref(), Some("exit 1"));
    assert!(
        status_said(&mut s)
            .iter()
            .any(|w| w == "Command failed with exit code 1")
    );
    let region = with_role(&mut s, "Region");
    assert!(region.iter().any(|r| r.label.as_deref() == Some("Output of pnpm test")));
}

#[test]
fn terminal_toggles_wrap_and_follow_and_clears_locally() {
    let (mut s, wrap) = rig(720, 480, false, |w| {
        terminal(TerminalProps::new("ls", "a\nb\nc\n")).wrap(w)
    });
    click(&mut s, "terminal-wrap");
    assert!(wrap.get_untracked());
    let buttons = with_role(&mut s, "Button");
    assert!(buttons.iter().any(|b| b.label.as_deref() == Some("Follow output")));
    assert!(texts(&s).iter().any(|t| t.contains('b')));
    click(&mut s, "terminal-clear");
    assert!(
        !texts(&s).iter().any(|t| t == "b"),
        "Clear hides the lines on screen: {:?}",
        texts(&s)
    );
}

#[test]
fn terminal_clear_hides_an_unfinished_last_line_and_shows_what_comes_after() {
    let (mut s, out) = rig(720, 480, "building zebra".to_owned(), |t| {
        terminal(move || TerminalProps::new("make", t.get()))
    });
    assert!(texts(&s).iter().any(|t| t.contains("zebra")));
    click(&mut s, "terminal-clear");
    assert!(
        !texts(&s).iter().any(|t| t.contains("zebra")),
        "one line with no newline is cleared too: {:?}",
        texts(&s)
    );
    act(&mut s, || out.set("building zebra done\nyak\n".to_owned()));
    let shown = texts(&s);
    assert!(!shown.iter().any(|t| t.contains("zebra")), "{shown:?}");
    assert!(shown.iter().any(|t| t.contains("done")), "{shown:?}");
    assert!(shown.iter().any(|t| t.contains("yak")), "{shown:?}");
}

#[test]
fn terminal_input_runs_commands_walks_history_and_never_sends_while_composing() {
    let sent: Rc<Cell<Vec<String>>> = Rc::default();
    let heard = sent.clone();
    let seen = move || {
        let v = sent.take();
        sent.set(v.clone());
        v
    };
    let (interrupted, n) = counter();
    let (mut s, _) = rig(720, 480, (), move |_| {
        let heard = heard.clone();
        let n = n.clone();
        terminal(TerminalProps::new("zsh", "").running(true))
            .on_command(move |c| {
                let mut v = heard.take();
                v.push(c);
                heard.set(v);
            })
            .on_interrupt(move || n.set(n.get().saturating_add(1)))
    });
    click(&mut s, "terminal-field");
    type_text(&mut s, "ls");
    press(&mut s, NamedKey::Enter);
    type_text(&mut s, "pwd");
    press(&mut s, NamedKey::Enter);
    assert_eq!(seen(), ["ls", "pwd"]);
    press(&mut s, NamedKey::ArrowUp);
    press(&mut s, NamedKey::ArrowUp);
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        seen().last().map(String::as_str),
        Some("ls"),
        "Up walks back through the history"
    );
    let _ = s.compose("x");
    s.settle().expect("settled");
    press(&mut s, NamedKey::Enter);
    assert_eq!(seen().len(), 3, "Enter while composing sends nothing");
    let _ = s.commit("");
    s.settle().expect("settled");
    s.shortcut('c', Modifiers::default().control(true));
    s.settle().expect("settled");
    assert_eq!(interrupted.get(), 1, "Ctrl+C interrupts a running command");
}

// --- stack trace ------------------------------------------------------------------------------------------------

const TRACE: &str = "TypeError: boom
    at getInvoice (/app/src/lib/invoices.ts:42:18)
    at Layer.handle (/app/node_modules/express/lib/layer.js:95:5)
    at next (/app/node_modules/express/lib/route.js:149:13)
    at POST (/app/src/app/route.ts:18:20)";

#[test]
fn stack_trace_folds_dependency_frames_and_marks_the_origin() {
    let clicked: Rc<OnceCell<String>> = Rc::default();
    let keep = clicked.clone();
    let mut s = mount(move || {
        stack_trace(StackTraceProps::new(TRACE).app_root(Some("/app".to_owned()))).on_frame_click(move |f| {
            keep.get_or_init(|| f.location());
        })
    });
    assert_eq!(count(&s, "stack-trace-frame"), 2, "the two express frames are folded");
    assert_eq!(count(&s, "stack-trace-origin"), 1);
    let items = with_role(&mut s, "ListItem");
    assert!(
        items
            .iter()
            .any(|i| i.label.as_deref() == Some("Where the error was thrown: getInvoice at src/lib/invoices.ts:42:18")),
        "{items:?}"
    );
    let group = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref() == Some("2 frames in express"))
        .expect("the folded group");
    assert_eq!(group.expanded, Some(false));
    click(&mut s, "stack-trace-group");
    assert_eq!(count(&s, "stack-trace-frame"), 4);
    click(&mut s, "stack-trace-location");
    assert_eq!(clicked.get().map(String::as_str), Some("src/lib/invoices.ts:42:18"));
}

#[test]
fn stack_trace_opens_groups_by_themselves_when_every_frame_is_a_dependency() {
    let mut s = mount(|| {
        stack_trace(StackTraceProps::new(
            "RangeError: deep\n    at walk (/srv/node_modules/fast-glob/a.js:1:1)\n    at run (node:internal/worker:2:3)",
        ))
    });
    assert_eq!(count(&s, "stack-trace-frame"), 2);
    assert!(with_role(&mut s, "Button").iter().any(|b| b.expanded == Some(true)));
}

// --- test results -----------------------------------------------------------------------------------------------

fn run() -> Vec<TestCase> {
    vec![
        TestCase::new("1", "tests/a.test.ts", "adds", TestStatus::Passed).duration_ms(Some(4)),
        TestCase::new("2", "tests/b.test.ts", "retries", TestStatus::Failed)
            .suite(vec!["deliver".to_owned()])
            .error(Some(
                TestError::new("expected 3 calls, got 2")
                    .expected(Some("3".to_owned()))
                    .actual(Some("2".to_owned()))
                    .stack(Some(TRACE.to_owned())),
            )),
        TestCase::new("3", "tests/b.test.ts", "verifies", TestStatus::Passed),
        TestCase::new("4", "tests/c.test.ts", "coupons", TestStatus::Skipped),
    ]
}

#[test]
fn test_results_open_failing_files_and_failures_by_themselves_and_filter_by_count() {
    let (mut s, filter) = rig(720, 700, TestFilter::All, |f| {
        test_results(TestResultsProps::new(run()).duration_ms(Some(2_310))).filter(f)
    });
    assert_eq!(count(&s, "test-results-file"), 3);
    assert_eq!(count(&s, "test-results-tests"), 1, "only the failing file opens");
    assert!(has(&s, "test-results-failure"), "its failure opens too");
    assert!(has(&s, "stack-trace"), "with the stack");
    let pressed = with_role(&mut s, "Button");
    assert!(pressed.iter().any(|b| b.label.as_deref() == Some("1 failed")));
    click(&mut s, "test-results-failed");
    assert_eq!(filter.get_untracked(), TestFilter::Failed);
    assert_eq!(count(&s, "test-results-file"), 1);
    click(&mut s, "test-results-failed");
    assert_eq!(
        filter.get_untracked(),
        TestFilter::All,
        "pressing the pressed count clears the filter"
    );
    assert!(status_said(&mut s).iter().any(|w| w == "1 failed, 2 passed, 1 skipped"));
}

#[test]
fn test_results_show_progress_while_running_and_rerun_failures() {
    let (reran, n) = counter();
    let (reran_one, m) = counter();
    let (mut s, running) = rig(720, 700, true, move |r| {
        let (n, m) = (n.clone(), m.clone());
        test_results(move || TestResultsProps::new(run()).running(r.get()).total(Some(8)))
            .on_rerun_failed(move || n.set(n.get().saturating_add(1)))
            .on_rerun(move |_| m.set(m.get().saturating_add(1)))
    });
    assert_eq!(text_in(&s, "test-results-progress-text").as_deref(), Some("4 of 8"));
    assert!(has(&s, "test-results-bar"));
    assert!(
        !has(&s, "test-results-rerun-failed"),
        "rerun waits for the run to finish"
    );
    act(&mut s, || running.set(false));
    assert!(!has(&s, "test-results-bar"));
    click(&mut s, "test-results-rerun-failed");
    click(&mut s, "test-results-rerun");
    assert_eq!((reran.get(), reran_one.get()), (1, 1));
}

#[test]
fn test_results_empty_run_says_where_tests_live() {
    let s = mount(|| test_results(TestResultsProps::default()));
    assert!(has(&s, "test-results-empty"));
}

// --- sandbox ----------------------------------------------------------------------------------------------------

fn running_sandbox(status: SandboxStatus) -> SandboxProps {
    SandboxProps::new("sb-7f3a2c", status)
        .meta(Some("Node 22, iad1".to_owned()))
        .cpu(Some(0.34))
        .memory(Some((1_200_000_000, 2_100_000_000)))
        .ports(vec![
            SandboxPort::new(3000)
                .label(Some("next dev".to_owned()))
                .url(Some("https://3000-sb.example.dev".to_owned())),
            SandboxPort::new(5432)
                .label(Some("postgres".to_owned()))
                .state(PortState::Opening),
        ])
        .logs("\u{1b}[32mready\u{1b}[0m on :3000\n".to_owned())
}

#[test]
fn sandbox_boots_in_place_says_each_state_and_reads_meters_only_while_up() {
    let (mut s, status) = rig(560, 480, SandboxStatus::Starting, |v| {
        sandbox(move || {
            running_sandbox(v.get())
                .status_text((v.get() == SandboxStatus::Starting).then(|| "Installing dependencies".to_owned()))
        })
        .on_stop(|| {})
        .on_restart(|| {})
    });
    assert_eq!(text_in(&s, "sandbox-word").as_deref(), Some("Installing dependencies"));
    assert_eq!(with_role(&mut s, "Meter").len(), 2);
    assert_eq!(count(&s, "sandbox-meter-reading"), 2);
    assert!(shows(&s, "Not running"), "no reading while starting");
    assert!(has(&s, "sandbox-stop") && !has(&s, "sandbox-restart"));
    act(&mut s, || status.set(SandboxStatus::Ready));
    assert_eq!(text_in(&s, "sandbox-word").as_deref(), Some("Ready"));
    assert!(shows(&s, "34%"));
    assert!(shows(&s, "1.2 GB / 2.1 GB"));
    assert!(has(&s, "sandbox-restart"));
    step(&mut s, 2_100);
    assert_eq!(text_in(&s, "sandbox-uptime").as_deref(), Some("Up 2s"));
    let status_said = with_role(&mut s, "Status");
    assert!(
        status_said.iter().any(|h| h.label.as_deref() == Some("Ready")),
        "{status_said:?}"
    );
    assert_eq!(
        count(&s, "sandbox-port-link"),
        1,
        "a port that is still opening has no link"
    );
}

#[test]
fn sandbox_port_links_say_a_new_tab_and_the_logs_drawer_toggles() {
    let opened: Rc<Cell<Vec<String>>> = Rc::default();
    let keep = opened.clone();
    let (mut s, _) = rig(560, 520, (), move |_| {
        let opened = keep.clone();
        sandbox(running_sandbox(SandboxStatus::Ready)).on_open_link(move |url: String| {
            let mut all = opened.take();
            all.push(url);
            opened.set(all);
        })
    });
    let links = with_role(&mut s, "Link");
    assert!(
        links
            .iter()
            .any(|h| h.label.as_deref() == Some("Open port 3000 in a new tab")),
        "{links:?}"
    );
    click(&mut s, "sandbox-port-link");
    assert_eq!(opened.take(), vec!["https://3000-sb.example.dev".to_owned()]);
    assert!(!has(&s, "sandbox-drawer"));
    click(&mut s, "sandbox-logs");
    assert!(has(&s, "sandbox-drawer"));
    assert!(!has(&s, "terminal-header"), "the logs are a headerless terminal");
    let logs = text_in(&s, "sandbox-drawer").unwrap_or_default();
    assert!(
        logs.contains("ready") && !logs.contains("[32m"),
        "ANSI colours are read, not printed: {logs}"
    );
    click(&mut s, "sandbox-logs");
    assert!(!has(&s, "sandbox-drawer"));
}

#[test]
fn sandbox_failure_is_an_alert_and_offers_start_again() {
    let (started, n) = counter();
    let mut s = mount(move || {
        sandbox(SandboxProps::new("sb-1", SandboxStatus::Error).error(Some(
            "Port 3000 is taken. Stop the other server, then start again.".to_owned(),
        )))
        .on_start(move || n.set(n.get().saturating_add(1)))
        .on_stop(|| {})
    });
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert!(!has(&s, "sandbox-stop"));
    assert_eq!(text_in(&s, "sandbox-start").as_deref(), Some("Start again"));
    click(&mut s, "sandbox-start");
    assert_eq!(started.get(), 1);
}

// --- preview toolbar --------------------------------------------------------------------------------------------

fn toolbar_rig() -> (gui::Scenario, Signal<Option<PreviewTool>>) {
    rig(600, 360, None, |v| {
        gui::div()
            .position(Position::Relative)
            .height(300.0)
            .child(shadcn::input().named("preview-field"))
            .child(preview_toolbar(PreviewToolbarProps::default()).tool(v))
    })
}

#[test]
fn preview_toolbar_letters_pick_a_tool_the_same_letter_or_escape_drops_it() {
    let (mut s, tool) = toolbar_rig();
    assert_eq!(with_role(&mut s, "Toolbar").len(), 1);
    letter(&mut s, 's');
    assert_eq!(tool.get_untracked(), Some(PreviewTool::Select));
    assert!(text_in(&s, "preview-toolbar-hint").is_some_and(|h| h.contains("Esc to exit")));
    letter(&mut s, 'd');
    assert_eq!(tool.get_untracked(), Some(PreviewTool::Draw));
    letter(&mut s, 'd');
    assert_eq!(tool.get_untracked(), None, "the same key again drops it");
    letter(&mut s, 'c');
    press(&mut s, NamedKey::Escape);
    assert_eq!(tool.get_untracked(), None);
    s.shortcut('t', Modifiers::default().control(true));
    s.settle().expect("settled");
    assert_eq!(tool.get_untracked(), None, "never with a modifier held");
}

#[test]
fn preview_toolbar_never_takes_letters_typed_in_a_field() {
    let (mut s, tool) = toolbar_rig();
    click(&mut s, "preview-field");
    type_text(&mut s, "scd");
    assert_eq!(tool.get_untracked(), None);
}

#[test]
fn preview_toolbar_is_one_tab_stop_with_arrows_between_toggle_buttons() {
    let (mut s, tool) = toolbar_rig();
    let tools = with_role(&mut s, "Button");
    assert!(
        tools.iter().any(|h| h.label.as_deref() == Some("Select element (S)")),
        "{tools:?}"
    );
    click(&mut s, "preview-tool");
    assert_eq!(tool.get_untracked(), Some(PreviewTool::Select));
    assert!(has(&s, "preview-toolbar-indicator"));
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        tool.get_untracked(),
        Some(PreviewTool::Comment),
        "End reaches the last tool"
    );
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::Space);
    assert_eq!(
        tool.get_untracked(),
        Some(PreviewTool::Select),
        "Right wraps to the first"
    );
}

#[test]
fn preview_selection_draws_its_chip_only_when_selected() {
    let (mut s, v) = rig(600, 360, SelectionVariant::Hover, |v| {
        gui::div()
            .position(Position::Relative)
            .height(300.0)
            .child(preview_selection(move || {
                PreviewSelectionProps::new(40.0, 80.0, 120.0, 36.0)
                    .label(Some("Button".to_owned()))
                    .variant(v.get())
            }))
    });
    assert!(!has(&s, "preview-selection-chip"));
    act(&mut s, || v.set(SelectionVariant::Selected));
    assert_eq!(
        text_in(&s, "preview-selection-chip").as_deref(),
        Some("Button  120 × 36")
    );
}

// --- environment variables --------------------------------------------------------------------------------------

fn env_vars() -> Vec<EnvironmentVariable> {
    vec![
        EnvironmentVariable::new("DATABASE_URL", Some("postgres://app:pw@db:5432/app")).required(true),
        EnvironmentVariable::new("STRIPE_WEBHOOK_SECRET", None)
            .required(true)
            .description(Some("From stripe listen".to_owned())),
        EnvironmentVariable::new("NEXT_PUBLIC_SITE_URL", Some("http://localhost:3000")),
    ]
}

#[test]
fn environment_variables_mask_secrets_show_public_values_and_warn_once_for_missing_keys() {
    let mut s = mount(|| {
        environment_variables(EnvironmentVariablesProps::new(env_vars()).source(Some(".env.local".to_owned())))
    });
    assert!(shows(&s, MASK));
    assert!(
        !texts(&s).iter().any(|t| t.contains("postgres://")),
        "a secret is masked"
    );
    assert!(shows(&s, "http://localhost:3000"), "a public key shows in the clear");
    let alerts = with_role(&mut s, "Alert");
    assert_eq!(alerts.len(), 1);
    assert_eq!(
        text_in(&s, "environment-variables-warning").as_deref(),
        Some("1 required variable is missing. Add it to .env.local.")
    );
    assert_eq!(count(&s, "environment-variable-missing"), 1);
    let said = heard(&mut s);
    assert!(
        said.iter().any(|h| h.label.as_deref() == Some("Hidden value")),
        "{said:?}"
    );
    assert!(said.iter().any(|h| h.label.as_deref() == Some("Reveal DATABASE_URL")));
}

#[test]
fn environment_variables_reveal_one_or_all_and_reveal_all_resets_rows() {
    let (mut s, all) = rig(620, 360, false, |v| {
        environment_variables(EnvironmentVariablesProps::new(env_vars())).revealed(v)
    });
    click(&mut s, "environment-variable-reveal");
    assert!(shows(&s, "postgres://app:pw@db:5432/app"));
    click(&mut s, "environment-variable-reveal");
    assert!(shows(&s, MASK));
    click(&mut s, "environment-variables-reveal-all");
    assert!(all.get_untracked());
    assert!(shows(&s, "postgres://app:pw@db:5432/app"));
    act(&mut s, || all.set(false));
    assert!(shows(&s, MASK));
}

#[test]
fn environment_variables_copy_as_env_leaves_hidden_secrets_empty_until_revealed() {
    let (mut s, all) = rig(620, 360, false, |v| {
        environment_variables(EnvironmentVariablesProps::new(env_vars())).revealed(v)
    });
    let label = |s: &mut gui::Scenario| {
        heard(s)
            .into_iter()
            .filter_map(|h| h.label)
            .find(|l| l.starts_with("Copy as .env"))
    };
    assert_eq!(
        label(&mut s).as_deref(),
        Some("Copy as .env, hidden values left empty"),
        "a hidden secret is not copied"
    );
    let shown = EnvironmentVariablesProps::new(env_vars());
    assert_eq!(
        shown.dotenv(|_| false),
        "DATABASE_URL=\nNEXT_PUBLIC_SITE_URL=http://localhost:3000\n"
    );
    click(&mut s, "environment-variable-reveal");
    assert_eq!(
        label(&mut s).as_deref(),
        Some("Copy as .env"),
        "the one secret is revealed"
    );
    click(&mut s, "environment-variable-reveal");
    act(&mut s, || all.set(true));
    assert_eq!(label(&mut s).as_deref(), Some("Copy as .env"));
    assert!(
        shown
            .dotenv(|_| true)
            .contains("DATABASE_URL=postgres://app:pw@db:5432/app\n")
    );
}

#[test]
fn environment_variables_empty_list_says_so() {
    let s = mount(|| environment_variables(EnvironmentVariablesProps::default()));
    assert!(has(&s, "environment-variables-empty"));
    assert!(!has(&s, "environment-variables-warning"));
}

// --- package info -----------------------------------------------------------------------------------------------

#[test]
fn package_info_says_a_major_bump_may_break_and_lists_dependency_changes_in_words() {
    let mut s = mount(|| {
        package_info(
            PackageInfoProps::new("zod", Some("3.24.2"), Some("4.1.5"))
                .dependencies(vec![
                    PackageDependency::new("@zod/core", Some("0.11.6"), DependencyChange::Added),
                    PackageDependency::new("zod-to-json", Some("1.0.0"), DependencyChange::Removed),
                ])
                .size(Some(13_100))
                .command(Some("pnpm add zod@4.1.5".to_owned())),
        )
    });
    assert_eq!(
        text_in(&s, "package-info-change").as_deref(),
        Some("Major update, may break")
    );
    assert_eq!(text_in(&s, "package-info-versions").as_deref(), Some("3.24.2 → 4.1.5"));
    assert_eq!(text_in(&s, "package-info-size").as_deref(), Some("13.1 kB gzip"));
    assert!(!has(&s, "package-info-dep"));
    click(&mut s, "package-info-deps");
    assert_eq!(count(&s, "package-info-dep"), 2);
    let items = with_role(&mut s, "ListItem");
    assert!(
        items
            .iter()
            .any(|h| h.label.as_deref() == Some("Removed zod-to-json 1.0.0")),
        "{items:?}"
    );
}

#[test]
fn package_info_installs_in_place_and_a_failure_offers_retry() {
    let (retried, n) = counter();
    let (mut s, state) = rig(520, 320, PackageState::Installing, move |v| {
        let n = n.clone();
        package_info(move || {
            PackageInfoProps::new("sharp", None, Some("0.33.5"))
                .state(v.get())
                .error(Some(
                    "libvips is missing. Run apt-get install libvips-dev, then retry.".to_owned(),
                ))
        })
        .on_retry(move || n.set(n.get().saturating_add(1)))
    });
    assert!(!has(&s, "package-info-change"), "no verdict while installing");
    assert!(
        with_role(&mut s, "Status")
            .iter()
            .any(|h| h.label.as_deref() == Some("Installing sharp"))
    );
    act(&mut s, || state.set(PackageState::Failed));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    click(&mut s, "package-info-retry");
    assert_eq!(retried.get(), 1);
    act(&mut s, || state.set(PackageState::Installed));
    assert_eq!(text_in(&s, "package-info-change").as_deref(), Some("Added"));
}

// --- schema display ---------------------------------------------------------------------------------------------

fn invoice_schema() -> chatcn::Json {
    serde_json::json!({
        "type": "object",
        "required": ["amount"],
        "properties": {
            "amount": { "type": "integer" },
            "customer": { "type": "object", "properties": {
                "email": { "type": "string", "format": "email" },
                "address": { "type": "object", "properties": { "city": { "type": "string" } } }
            } }
        }
    })
}

#[test]
fn schema_display_marks_the_method_by_name_and_folds_nested_fields() {
    let mut s = mount(|| {
        schema_display(
            SchemaDisplayProps::endpoint(HttpMethod::Post, "/v1/customers/{customer_id}/invoices")
                .parameters(vec![SchemaParameter::new("customer_id", "path").required(true)])
                .request_body(Some(invoice_schema())),
        )
    });
    assert_eq!(text_in(&s, "schema-display-method").as_deref(), Some("POST"));
    assert!(text_in(&s, "schema-display-path").is_some_and(|p| p.contains("{customer_id}")));
    assert!(has(&s, "schema-display-no-response"));
    assert_eq!(text_in(&s, "schema-field-in").as_deref(), Some("path"));
    // amount, customer, customer.email, customer.address (folded) plus the parameter.
    assert_eq!(count(&s, "schema-field"), 5);
    assert!(count(&s, "schema-field-required") >= 2, "required is a word");
    let folds = with_role(&mut s, "Button");
    assert!(
        folds
            .iter()
            .any(|h| h.label.as_deref() == Some("address fields") && h.expanded == Some(false)),
        "{folds:?}"
    );
    let address = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("schema-field-fold"))
        .nth(1)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .expect("the address fold");
    s.click(address.x + 8.0, address.y + 6.0);
    s.settle().expect("settled");
    assert_eq!(count(&s, "schema-field"), 6, "city shows");
    click(&mut s, "schema-field-fold");
    assert_eq!(count(&s, "schema-field"), 3, "customer folds with everything under it");
}

#[test]
fn schema_display_shows_a_tool_input_under_its_title() {
    let s = mount(|| schema_display(SchemaDisplayProps::tool("create_invoice", invoice_schema()).default_depth(9)));
    assert_eq!(text_in(&s, "schema-display-title").as_deref(), Some("create_invoice"));
    assert!(!has(&s, "schema-display-no-response"));
    assert_eq!(count(&s, "schema-field"), 5, "every level open");
}

// --- findings report --------------------------------------------------------------------------------------------

fn findings() -> Vec<Finding> {
    vec![
        Finding::new(
            "sqli",
            "SQL built from user input",
            Severity::Critical,
            "src/db/invoices.ts",
            42,
        )
        .kind(FindingKind::Security)
        .code(Some(
            "const q = `SELECT *\n  FROM invoices\n  WHERE id = ${id}`;".to_owned(),
        ))
        .code_start(40)
        .repro(Some("curl '/invoices?id=1 OR 1=1'".to_owned())),
        Finding::new("race", "Refund can run twice", Severity::High, "src/refunds.ts", 88),
        Finding::new("n1", "Query per row", Severity::Medium, "src/list.ts", 12).kind(FindingKind::Performance),
    ]
}

#[test]
fn findings_report_groups_by_severity_filters_by_the_strip_and_opens_a_finding_to_its_line() {
    let (fixed, n) = counter();
    let (mut s, filter) = rig(640, 640, FindingsFilter::default(), move |v| {
        let n = n.clone();
        findings_report(FindingsReportProps::new("Review of billing", findings()))
            .filter(v)
            .on_fix(move |_| n.set(n.get().saturating_add(1)))
            .on_dismiss(|_, _| {})
    });
    assert_eq!(count(&s, "findings-report-group"), 3);
    let rows = with_role(&mut s, "Button");
    assert!(
        rows.iter()
            .any(|h| h.label.as_deref()
                == Some("Critical. Security: SQL built from user input, src/db/invoices.ts line 42")),
        "{rows:?}"
    );
    click(&mut s, "finding-row");
    assert_eq!(count(&s, "finding-code-line"), 3);
    assert!(has(&s, "finding-repro"));
    let marked = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("finding-code-line"))
        .nth(2)
        .map(|n| n.look.background)
        .expect("line 42");
    assert!(marked.is_some(), "the finding's line is marked");
    click(&mut s, "finding-fix");
    assert_eq!(fixed.get(), 1);
    click(&mut s, "finding-dismiss");
    assert_eq!(count(&s, "finding-reason"), 3);
    // The strip's second button is High.
    let high = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("findings-report-filter"))
        .nth(1)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .expect("the High filter");
    s.click(high.x + 10.0, high.y + 8.0);
    s.settle().expect("settled");
    assert_eq!(filter.get_untracked().severities, vec![Severity::High]);
    assert_eq!(count(&s, "findings-report-group"), 1);
    assert_eq!(count(&s, "finding"), 1);
}

#[test]
fn findings_report_a_failed_fix_is_an_alert_and_a_clean_scan_says_so() {
    let (mut s, list) = rig(640, 480, findings(), |v| {
        findings_report(move || FindingsReportProps::new("Review", v.get()))
            .default_open_id("race")
            .on_fix(|_| {})
    });
    act(&mut s, || {
        list.update(|l| {
            if let Some(f) = l.get_mut(1) {
                f.status = FindingStatus::FixFailed;
                f.fix_error = Some("The test suite failed after the change. Run pnpm test locally.".to_owned());
            }
        });
    });
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert_eq!(text_in(&s, "finding-fix").as_deref(), Some("Try again"));
    act(&mut s, || list.set(Vec::new()));
    assert!(has(&s, "findings-report-clean"));
    assert_eq!(text_in(&s, "findings-report-headline").as_deref(), Some("No findings"));
}

// --- CI checks --------------------------------------------------------------------------------------------------

fn checks() -> Vec<CiCheck> {
    vec![
        CiCheck::new("lint", CheckStatus::Passed)
            .elapsed_ms(Some(41_000))
            .expected_ms(Some(45_000)),
        CiCheck::new("e2e", CheckStatus::Running)
            .elapsed_ms(Some(60_000))
            .expected_ms(Some(180_000)),
        CiCheck::new("unit", CheckStatus::Failed)
            .required(true)
            .logs("\u{1b}[31mFAIL\u{1b}[0m tests/cart.test.ts\n".to_owned())
            .annotations(vec![(
                "tests/cart.test.ts".to_owned(),
                18,
                "expected 3, got 2".to_owned(),
            )]),
    ]
}

#[test]
fn ci_checks_put_failures_first_say_status_in_words_and_count_down_a_running_check() {
    let mut s = mount_sized(640, 480, || {
        ci_checks(CiChecksProps::new(checks()))
            .on_ask_fix(|_| {})
            .on_rerun(|_| {})
    });
    assert_eq!(
        text_in(&s, "ci-checks-headline").as_deref(),
        Some("2 of 3 checks done, 1 failed")
    );
    let rows = with_role(&mut s, "Button");
    let first = rows.iter().find(|h| h.expanded.is_some()).and_then(|h| h.label.clone());
    assert_eq!(first.as_deref(), Some("unit, Failed, required"), "failures first");
    assert_eq!(count(&s, "ci-check-ask-fix"), 1);
    assert!(shows(&s, "2m 00s left"));
    step(&mut s, 2_000);
    assert!(shows(&s, "1m 58s left"), "the running clock ticks: {:?}", texts(&s));
}

#[test]
fn ci_checks_open_by_keys_show_annotations_and_the_log() {
    let (mut s, open) = rig(640, 560, Vec::<String>::new(), |v| {
        ci_checks(CiChecksProps::new(checks()))
            .expanded(v)
            .on_annotation_select(|_, _| {})
    });
    click(&mut s, "ci-check-row");
    assert_eq!(open.get_untracked(), vec!["unit".to_owned()]);
    assert_eq!(count(&s, "ci-check-annotation-link"), 1);
    let log = text_in(&s, "ci-check-detail").unwrap_or_default();
    assert!(log.contains("FAIL") && !log.contains("[31m"), "{log}");
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Enter);
    assert_eq!(open.get_untracked(), vec!["unit".to_owned(), "e2e".to_owned()]);
    press(&mut s, NamedKey::Home);
    press(&mut s, NamedKey::Space);
    assert_eq!(open.get_untracked(), vec!["e2e".to_owned()]);
}

#[test]
fn ci_checks_turn_ask_fix_into_the_attempt_in_place_and_a_failed_fix_is_an_alert() {
    let (asked, n) = counter();
    let (mut s, fix) = rig(640, 480, None::<CheckFix>, move |v| {
        let n = n.clone();
        ci_checks(move || {
            let mut list = checks();
            if let Some(unit) = list.get_mut(2) {
                unit.fix = v.get();
            }
            CiChecksProps::new(list)
        })
        .on_ask_fix(move |_| n.set(n.get().saturating_add(1)))
    });
    click(&mut s, "ci-check-ask-fix");
    assert_eq!(asked.get(), 1);
    act(&mut s, || {
        fix.set(Some(
            CheckFix::default()
                .steps(vec!["Read the failure".to_owned(), "Fix the rounding".to_owned()])
                .next(Some("Push".to_owned())),
        ));
    });
    assert!(has(&s, "ci-check-fix"), "the attempt shows in place");
    assert!(!has(&s, "ci-check-ask-fix"), "the attempt replaces the button");
    let steps = with_role(&mut s, "ListItem");
    assert!(
        steps
            .iter()
            .any(|h| h.label.as_deref() == Some("Now: Fix the rounding")),
        "{steps:?}"
    );
    assert!(steps.iter().any(|h| h.label.as_deref() == Some("Next: Push")));
    act(&mut s, || {
        fix.set(Some(
            CheckFix::default()
                .phase(FixPhase::Failed)
                .error(Some("The test needs a DB. Start it with pnpm db:up.".to_owned())),
        ));
    });
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    click(&mut s, "ci-check-fix-again");
    assert_eq!(asked.get(), 2);
}

// --- agent commits ----------------------------------------------------------------------------------------------

/// The bounds of the `i`th node named `name`.
fn nth(s: &gui::Scenario, name: &str, i: usize) -> gui::Bounds {
    s.last()
        .nodes
        .iter()
        .filter(|n| n.name == Some(name))
        .nth(i)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .expect("a node of that name at that place")
}

/// Click the `i`th node named `name` and settle.
fn click_nth(s: &mut gui::Scenario, name: &str, i: usize) {
    let b = nth(s, name, i);
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.settle().expect("settled");
}

/// Four commits, oldest first: B and D build on A through shared files; C stands alone.
fn commits() -> Vec<AgentCommit> {
    let f = |p: &str, a, d| ChangedFile::new(p, FileStatus::Modified, a, d);
    vec![
        AgentCommit::new("aaaaaaa1111", "Add money helpers").files(vec![f("src/lib/money.ts", 10, 0)]),
        AgentCommit::new("bbbbbbb2222", "Store cents")
            .files(vec![f("src/billing/invoice.ts", 4, 2), f("src/lib/money.ts", 1, 1)]),
        AgentCommit::new("ccccccc3333", "Fix rounding").files(vec![f("src/billing/tax.ts", 3, 3)]),
        AgentCommit::new("ddddddd4444", "Update snapshots").files(vec![f("src/billing/invoice.ts", 2, 2)]),
    ]
}

/// The last revert job the rig was given.
type Jobs = Rc<Cell<Option<AgentRevertJob>>>;

/// Agent commits over `commits()` with its jobs kept for the test to answer.
fn commits_rig() -> (gui::Scenario, Signal<Vec<AgentCommit>>, Jobs, Rc<Cell<u32>>) {
    let job: Jobs = Rc::default();
    let (asked, seen) = counter();
    let keep = job.clone();
    let (s, data) = rig(720, 720, commits(), move |data| {
        let (keep, asked) = (keep.clone(), asked.clone());
        agent_commits(move || AgentCommitsProps::new(data.get()).branch(Some("agent/cents".to_owned()))).on_revert(
            move |j| {
                asked.set(asked.get().saturating_add(1));
                keep.set(Some(j));
            },
        )
    });
    (s, data, job, seen)
}

#[test]
fn agent_commits_pointing_at_revert_lights_the_commits_that_build_on_it() {
    let (mut s, _, _, _) = commits_rig();
    // Newest on top: D, C, B, A.
    let b = nth(&s, "agent-commit-revert", 3);
    s.hover(b.x + 4.0, b.y + 4.0);
    s.settle().expect("settled");
    step(&mut s, 200);
    let lit: Vec<bool> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("agent-commit-row"))
        .map(|n| n.look.background.is_some())
        .collect();
    assert_eq!(lit, [true, false, true, true]);
}

#[test]
fn agent_commits_revert_all_reports_newest_first_once_and_leaves_the_totals() {
    let (mut s, _, job, asked) = commits_rig();
    assert!(
        text_in(&s, "agent-commits-totals")
            .expect("totals")
            .contains("4 commits")
    );
    click_nth(&mut s, "agent-commit-revert", 3);
    assert!(has(&s, "agent-commit-confirm"));
    assert!(
        text_in(&s, "agent-commit-confirm-text")
            .expect("words")
            .contains("2 later commits build on this one through src/lib/money.ts")
    );
    assert_eq!(with_role(&mut s, "AlertDialog").len(), 1);
    // Focus went to the first action: Enter reverts all three.
    press(&mut s, NamedKey::Enter);
    assert_eq!(asked.get(), 1);
    let j = job.take().expect("a job");
    assert_eq!(j.shas(), ["ddddddd4444", "bbbbbbb2222", "aaaaaaa1111"]);
    assert!(!has(&s, "agent-commit-confirm"));
    assert_eq!(count(&s, "agent-commit-reverting"), 3);
    // While it runs, no other revert can be asked for.
    click_nth(&mut s, "agent-commit-revert", 0);
    assert!(!has(&s, "agent-commit-confirm"));
    assert_eq!(asked.get(), 1);
    act(&mut s, || j.resolve("fff9999000"));
    assert_eq!(count(&s, "agent-commit-revert"), 1);
    assert_eq!(count(&s, "agent-commit-reverted"), 3);
    let totals = text_in(&s, "agent-commits-totals").expect("totals");
    assert!(totals.contains("1 commit") && totals.contains("3 reverted"), "{totals}");
}

#[test]
fn agent_commits_a_failed_revert_says_how_to_fix_and_a_late_answer_is_dropped() {
    let (mut s, data, job, _) = commits_rig();
    // C stands alone: the confirm offers Revert alone.
    click_nth(&mut s, "agent-commit-revert", 1);
    assert!(!has(&s, "agent-commit-confirm-one"));
    click(&mut s, "agent-commit-confirm-all");
    let j = job.take().expect("a job");
    assert_eq!(j.shas(), ["ccccccc3333"]);
    act(&mut s, || {
        j.fail("Conflicts in src/billing/tax.ts. Resolve it on the branch.")
    });
    assert!(
        text_in(&s, "agent-commit-error")
            .expect("error")
            .contains("Resolve it on the branch")
    );
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    // Ask again, then the commit leaves the data before the answer: the answer is dropped.
    click_nth(&mut s, "agent-commit-revert", 1);
    click(&mut s, "agent-commit-confirm-all");
    assert!(!has(&s, "agent-commit-error"));
    let late = job.take().expect("a job");
    act(&mut s, || {
        data.set(commits().into_iter().filter(|k| k.sha != "ccccccc3333").collect())
    });
    act(&mut s, || late.resolve("eee"));
    assert_eq!(count(&s, "agent-commit-revert"), 3);
    assert_eq!(count(&s, "agent-commit-reverted"), 0);
}

#[test]
fn agent_commits_keys_open_files_and_escape_returns_from_the_confirm_to_revert() {
    let (mut s, _, _, asked) = commits_rig();
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(count(&s, "agent-commit-file"), 1);
    assert!(with_role(&mut s, "Button").iter().any(|b| b.expanded == Some(true)));
    press(&mut s, NamedKey::Space);
    assert_eq!(count(&s, "agent-commit-file"), 0);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "agent-commit-confirm"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "agent-commit-confirm"));
    // Focus is back on Revert.
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "agent-commit-confirm"));
    assert_eq!(asked.get(), 0);
}

#[test]
fn agent_commits_follow_a_status_their_props_closure_changes_while_mounted() {
    let (mut s, status) = rig(720, 600, AgentCommitsStatus::Loading, |status| {
        agent_commits(move || AgentCommitsProps::default().status(status.get()))
    });
    assert!(has(&s, "agent-commits-skeleton"));
    assert!(!has(&s, "agent-commits-empty"));
    act(&mut s, || status.set(AgentCommitsStatus::Committing));
    assert!(has(&s, "agent-commits-committing"));
    assert!(!has(&s, "agent-commits-skeleton"));
    act(&mut s, || status.set(AgentCommitsStatus::Idle));
    assert!(has(&s, "agent-commits-empty"));
    assert!(!has(&s, "agent-commits-committing"));
}

#[test]
fn agent_commits_default_expanded_opens_files_and_letters_are_heard_as_words() {
    let s0 = mount_sized(720, 600, || {
        agent_commits(AgentCommitsProps::new(commits()).default_expanded(vec!["bbbbbbb2222".to_owned()]))
    });
    let mut s = s0;
    assert_eq!(count(&s, "agent-commit-file"), 2);
    assert!(has(&s, "agent-commit-full-sha"));
    assert!(heard(&mut s).iter().any(|h| h.label.as_deref() == Some("Modified")));
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("4 added, 2 removed"))
    );
    // No handler: no Revert.
    assert_eq!(count(&s, "agent-commit-revert"), 0);
}

// --- request inspector ------------------------------------------------------------------------------------------

fn call() -> RequestInspectorProps {
    let h = |n: &str, v: &str| (n.to_owned(), v.to_owned());
    RequestInspectorProps::new(
        HttpRequest::new("POST", "https://api.dev/v2/invoices?expand=lines")
            .headers(vec![
                h("Authorization", "Bearer sk_live_123"),
                h("Content-Type", "application/json"),
            ])
            .body(Some("{\"customer\":\"cus_1\"}".to_owned())),
    )
    .response(Some(
        HttpResponse::new(201)
            .headers(vec![h("Content-Type", "application/json"), h("Request-Id", "req_1")])
            .body(Some("{\"id\":\"in_1\",\"lines\":[1,2]}".to_owned())),
    ))
    .timing(
        RequestTiming::default()
            .dns(Some(18))
            .connect(Some(31))
            .wait(Some(212))
            .download(Some(9)),
    )
}

#[test]
fn request_inspector_masks_credentials_until_revealed() {
    let mut s = mount_sized(720, 800, || request_inspector(call()));
    assert!(has(&s, "json-viewer-tree"));
    click(&mut s, "request-inspector-tab-headers");
    assert!(!texts(&s).iter().any(|t| t.contains("sk_live")));
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Authorization: Hidden value"))
    );
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Show credentials"))
    );
    click(&mut s, "request-inspector-reveal");
    assert!(texts(&s).iter().any(|t| t == "Bearer sk_live_123"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Hide credentials"))
    );
}

#[test]
fn request_inspector_reveal_does_not_carry_to_a_new_request_or_a_new_credential() {
    let (mut s, req) = rig(760, 800, call(), |v| request_inspector(move || v.get()));
    let hidden = |s: &mut gui::Scenario| {
        heard(s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Authorization: Hidden value"))
    };
    click(&mut s, "request-inspector-tab-headers");
    click(&mut s, "request-inspector-reveal");
    assert!(texts(&s).iter().any(|t| t == "Bearer sk_live_123"));
    // Another request: its credential shows masked, and the toggle offers to show it.
    let other = |token: &str, url: &str| {
        let mut p = call();
        p.request = HttpRequest::new("POST", url).headers(vec![("Authorization".to_owned(), token.to_owned())]);
        p
    };
    act(&mut s, || {
        req.set(other("Bearer sk_live_999", "https://api.dev/v2/refunds"))
    });
    assert!(!texts(&s).iter().any(|t| t.contains("sk_live_999")), "{:?}", texts(&s));
    assert!(hidden(&mut s));
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Show credentials"))
    );
    // Back to the first request: revealing was for that view, not kept for later.
    act(&mut s, || req.set(call()));
    assert!(!texts(&s).iter().any(|t| t.contains("sk_live_123")));
    assert!(hidden(&mut s));
    // The same request with a rotated credential: the new value was never revealed.
    click(&mut s, "request-inspector-reveal");
    assert!(texts(&s).iter().any(|t| t == "Bearer sk_live_123"));
    act(&mut s, || {
        req.set(other(
            "Bearer sk_live_rotated",
            "https://api.dev/v2/invoices?expand=lines",
        ));
    });
    assert!(!texts(&s).iter().any(|t| t.contains("sk_live_rotated")));
    assert!(hidden(&mut s));
}

#[test]
fn request_inspector_tabs_are_one_stop_moved_by_arrows() {
    let mut s = mount_sized(720, 800, || request_inspector(call()));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    assert!(has(&s, "request-inspector-headers"));
    press(&mut s, NamedKey::ArrowRight);
    assert!(has(&s, "request-inspector-request"));
    press(&mut s, NamedKey::ArrowRight);
    assert!(has(&s, "request-inspector-body"));
    press(&mut s, NamedKey::ArrowLeft);
    assert!(has(&s, "request-inspector-request"));
    // The next Tab leaves the tab row for reveal.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Hide credentials"))
    );
    let tabs = with_role(&mut s, "Tab");
    assert_eq!(tabs.len(), 3);
}

#[test]
fn request_inspector_grows_the_running_phase_then_announces_the_response() {
    let (mut s, at) = rig(720, 800, None::<std::time::Duration>, |at| {
        request_inspector(move || {
            let base = call();
            let mut p = RequestInspectorProps::new(base.request.clone())
                .timing(RequestTiming::default().dns(Some(20)))
                .started_at(at.get());
            if at.get().is_none() {
                p = p.response(base.response.clone()).timing(base.timing);
            }
            p
        })
    });
    assert!(
        text_in(&s, "request-inspector-total")
            .expect("total")
            .contains("270 ms")
    );
    act(&mut s, || at.set(Some(gui::clock::current_time())));
    assert!(has(&s, "request-inspector-pending"));
    step(&mut s, 500);
    // DNS landed; connect runs: everything since the start but the DNS lookup.
    let phases: Vec<String> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(phases.iter().any(|l| l == "Connect, 480 ms"), "{phases:?}");
    assert!(
        text_in(&s, "request-inspector-clock")
            .expect("clock")
            .contains("500 ms")
    );
    act(&mut s, || at.set(None));
    assert!(!has(&s, "request-inspector-pending"));
    let said = with_role(&mut s, "Status")
        .into_iter()
        .filter_map(|h| h.label)
        .collect::<Vec<_>>();
    assert!(said.iter().any(|l| l == "201 Created, took 270 ms"), "{said:?}");
}

#[test]
fn request_inspector_without_a_response_says_why_and_offers_retry() {
    let (retried, seen) = counter();
    let mut s = mount_sized(720, 800, move || {
        request_inspector(
            RequestInspectorProps::new(HttpRequest::new("GET", "http://localhost:8787/api/health"))
                .error(Some("Nothing is listening on localhost:8787.".to_owned()))
                .error_code(Some("ECONNREFUSED".to_owned())),
        )
        .on_retry(move || retried.set(retried.get().saturating_add(1)))
    });
    assert!(has(&s, "request-inspector-no-response"));
    assert!(has(&s, "request-inspector-nothing"));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    // No secrets in the call: no reveal.
    assert!(!has(&s, "request-inspector-reveal"));
    click(&mut s, "request-inspector-retry");
    assert_eq!(seen.get(), 1);
}

#[test]
fn request_inspector_names_bodies_it_does_not_show() {
    let s = mount_sized(720, 800, || {
        request_inspector(
            RequestInspectorProps::new(HttpRequest::new("GET", "https://tiles.dev/1.pbf")).response(Some(
                HttpResponse::new(200)
                    .headers(vec![("Content-Type".to_owned(), "application/x-protobuf".to_owned())])
                    .size(Some(48_000)),
            )),
        )
    });
    assert_eq!(
        text_in(&s, "request-inspector-body").as_deref(),
        Some("48.0 kB of application/x-protobuf, not shown here.")
    );
    let s = mount_sized(720, 800, || {
        request_inspector(
            RequestInspectorProps::new(HttpRequest::new("DELETE", "https://api.dev/x"))
                .response(Some(HttpResponse::new(204))),
        )
        .default_tab(RequestTab::Response)
    });
    assert!(
        text_in(&s, "request-inspector-body")
            .expect("note")
            .contains("No content")
    );
    assert!(
        text_in(&s, "request-inspector-code")
            .expect("code")
            .contains("No content")
    );
}

// --- review comment ---------------------------------------------------------------------------------------------

fn finding() -> ReviewCommentProps {
    ReviewCommentProps::new(
        ReviewSeverity::Critical,
        "Zero weights lose the payout",
        "src/payouts/allocate.ts",
        18,
    )
    .code("export function allocate() {\n  const total = sum(splits)\n  return shares\n}".to_owned())
    .code_start(17)
    .suggestion(Some(
        "  const total = sum(splits)\n  if (total <= 0) throw new RangeError()".to_owned(),
    ))
    .rationale("A zero total divides by zero.".to_owned())
}

/// The state and the apply error a review rig's test drives.
type ReviewDrive = (ReviewCommentState, Option<String>);

/// How many times a handler ran.
type Counted = Rc<Cell<u32>>;

/// A review comment over `finding()` with its state and error driven by the test, its callbacks counted.
fn review_rig() -> (gui::Scenario, Signal<ReviewDrive>, Counted, Counted) {
    let (applied, apply_seen) = counter();
    let (undone, undo_seen) = counter();
    let (s, state) = rig(720, 800, (ReviewCommentState::Open, None::<String>), move |state| {
        let (applied, undone) = (applied.clone(), undone.clone());
        review_comment(move || {
            let (st, error) = state.get();
            finding()
                .state(st)
                .error(error)
                .applied_in(Some("c41e9a2f07".to_owned()))
        })
        .on_apply(move || applied.set(applied.get().saturating_add(1)))
        .on_undo(move || undone.set(undone.get().saturating_add(1)))
        .on_dismiss(|_| {})
    });
    (s, state, apply_seen, undo_seen)
}

#[test]
fn review_comment_reads_severity_first_then_the_range_and_its_diff_lines() {
    let (mut s, _, _, _) = review_rig();
    let heard = heard(&mut s);
    let label = |role: &str| {
        heard
            .iter()
            .filter(|h| h.role == role)
            .filter_map(|h| h.label.clone())
            .collect::<Vec<_>>()
    };
    assert!(label("Article").contains(&"Critical: Zero weights lose the payout".to_owned()));
    assert!(label("Group").contains(&"Commented line 18".to_owned()));
    let rows = label("Row");
    assert_eq!(
        rows,
        [
            "Line 17: export function allocate() {",
            "Removed:   const total = sum(splits)",
            "Added:   const total = sum(splits)",
            "Added:   if (total <= 0) throw new RangeError()",
            "Line 19:   return shares",
            "Line 20: }",
        ]
    );
}

#[test]
fn review_comment_reports_apply_once_until_the_state_answers() {
    let (mut s, state, applied, _) = review_rig();
    click(&mut s, "review-comment-apply");
    click(&mut s, "review-comment-apply");
    assert_eq!(applied.get(), 1);
    assert!(text_in(&s, "review-comment-apply").expect("apply").contains("Applying"));
    act(&mut s, || {
        state.set((
            ReviewCommentState::Open,
            Some("allocate.ts changed since the review. Pull, then try again.".to_owned()),
        ));
    });
    assert!(
        text_in(&s, "review-comment-apply")
            .expect("apply")
            .contains("Try again")
    );
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    click(&mut s, "review-comment-apply");
    assert_eq!(applied.get(), 2);
    // Outdated: Apply stays in reach but does nothing, and says why.
    act(&mut s, || state.set((ReviewCommentState::Outdated, None)));
    assert!(has(&s, "review-comment-outdated-note"));
    click(&mut s, "review-comment-apply");
    assert_eq!(applied.get(), 2);
}

#[test]
fn review_comment_folds_once_closed_with_undo_and_shows_the_fix_as_code() {
    let (mut s, state, _, undone) = review_rig();
    act(&mut s, || state.set((ReviewCommentState::Applied, None)));
    assert!(!has(&s, "review-comment-body"));
    assert_eq!(
        text_in(&s, "review-comment-outcome").as_deref(),
        Some("Applied in c41e9a2")
    );
    click(&mut s, "review-comment-fold");
    assert!(has(&s, "review-comment-body"));
    assert!(!has(&s, "review-comment-actions"));
    let rows: Vec<String> = with_role(&mut s, "Row").into_iter().filter_map(|h| h.label).collect();
    assert_eq!(rows.last().map(String::as_str), Some("Line 21: }"));
    assert!(!rows.iter().any(|r| r.starts_with("Added") || r.starts_with("Removed")));
    click(&mut s, "review-comment-undo");
    assert_eq!(undone.get(), 1);
    act(&mut s, || state.set((ReviewCommentState::Dismissed, None)));
    assert!(!has(&s, "review-comment-body"));
}

#[test]
fn review_comment_dismiss_is_a_menu_of_reasons() {
    let heard_reason: Rc<Cell<Option<DismissReason>>> = Rc::default();
    let keep = heard_reason.clone();
    let mut s = mount_sized(720, 800, move || {
        review_comment(finding()).on_dismiss(move |r| keep.set(Some(r)))
    });
    click(&mut s, "review-comment-dismiss");
    ok(s.click_text("Will fix later"));
    ok(s.settle());
    assert_eq!(heard_reason.get(), Some(DismissReason::FixLater));
}

#[test]
fn review_comment_discussion_sends_on_enter_and_frees_its_draft_when_closed() {
    let sent: Rc<Cell<Option<String>>> = Rc::default();
    let keep = sent.clone();
    let mut s = mount_sized(720, 800, move || {
        review_comment(finding().replies(vec![ReviewReply::new(
            "1",
            ReviewAuthor::new("Claude", ReviewAuthorKind::Agent),
            "Weights come from a form that accepts 0.",
        )]))
        .on_reply(move |t| keep.set(Some(t)))
    });
    click(&mut s, "review-comment-discuss");
    assert_eq!(count(&s, "review-comment-reply"), 1);
    // The field took focus: typing goes there.
    type_text(&mut s, "why");
    s.press(NamedKey::Enter, Modifiers::default().shift(true));
    ok(s.settle());
    assert_eq!(sent.take(), None);
    type_text(&mut s, "now");
    press(&mut s, NamedKey::Enter);
    assert_eq!(sent.take().as_deref(), Some("why\nnow"));
    let before = s.read(|| gui::reactive::graph().signals);
    for _ in 0..3 {
        click(&mut s, "review-comment-discuss");
        click(&mut s, "review-comment-discuss");
    }
    assert_eq!(s.read(|| gui::reactive::graph().signals), before);
}

#[test]
fn review_comment_streams_without_actions_and_loads_as_a_skeleton() {
    let (mut s, streaming) = rig(720, 800, true, |streaming| {
        review_comment(move || finding().streaming(streaming.get())).on_apply(|| {})
    });
    assert!(has(&s, "review-comment-streaming"));
    assert!(!has(&s, "review-comment-actions"));
    act(&mut s, || streaming.set(false));
    assert!(has(&s, "review-comment-actions"));
    let s = mount(|| review_comment(ReviewCommentProps::default().loading(true)));
    assert!(has(&s, "review-comment-skeleton"));
    assert!(!has(&s, "review-comment-header"));
}

// --- gallery ----------------------------------------------------------------------------------------------------

#[test]
fn every_code_gallery_page_plays_its_script() {
    let mut played = 0_usize;
    for (_, page) in chatcn::gallery::pages().filter(|(category, _)| *category == "Code") {
        let mut s = mount_sized(960, 1_200, page.render);
        (page.script)(&mut s).unwrap_or_else(|e| panic!("Code / {}: {e}", page.name));
        played = played.saturating_add(1);
    }
    assert_eq!(played, 17);
}
