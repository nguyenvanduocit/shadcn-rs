//! Code elements, as a reviewer meets them: the diff viewer and changed files, the commit card, the file tree,
//! the terminal, test results, the sandbox, the preview toolbar, stack traces, environment variables, package
//! info, schema display, findings, agent commits, the request inspector, CI checks and a review comment.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]
#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use crate::support;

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
        tools
            .iter()
            .any(|h| h.label.as_deref() == Some("Select element") && h.keys.as_deref() == Some("S")),
        "its key is its aria-keyshortcuts, not its name: {tools:?}"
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
    // A fold controls the fields under it while they show: customer's open fields, none for folded address.
    let customer = folds.iter().find(|h| h.label.as_deref() == Some("customer fields"));
    assert!(customer.is_some_and(|h| h.controls == 2), "{folds:?}");
    let address = folds.iter().find(|h| h.label.as_deref() == Some("address fields"));
    assert!(address.is_some_and(|h| h.controls == 0), "{folds:?}");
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
    // The High group's rows re-ran to an equal list when the filter changed; its row's own show still opens
    // (GUI-SHOW-DEDUP).
    assert!(!has(&s, "finding-body"));
    click(&mut s, "finding-row");
    assert!(
        has(&s, "finding-body"),
        "the High finding opens after the filter change"
    );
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

// --- session cost footer ----------------------------------------------------------------------------------------

fn session(status: SessionStatus, cents: u64) -> SessionCostFooterProps {
    SessionCostFooterProps::new("Claude Sonnet 5.5", status)
        .input_tokens(3_200_000)
        .output_tokens(96_000)
        .cents(cents)
        .budget_cents(Some(1_000))
        .elapsed_ms(62_000)
        .breakdown(vec![
            SessionCostLine::new("Input", cents / 2).tokens(Some(3_200_000)),
            SessionCostLine::new("Output", cents.saturating_sub(cents / 2)).tokens(Some(96_000)),
        ])
}

#[test]
fn session_cost_footer_ticks_only_while_running_and_says_every_number_in_words() {
    let (mut s, status) = rig(720, 320, SessionStatus::Running, |v| {
        session_cost_footer(move || session(v.get(), 392))
    });
    assert_eq!(text_in(&s, "session-cost-clock").as_deref(), Some("1:02"));
    step(&mut s, 2_100);
    assert_eq!(text_in(&s, "session-cost-clock").as_deref(), Some("1:04"));
    let groups = with_role(&mut s, "Group");
    for said in [
        "Input tokens: 3.2M",
        "Output tokens: 96k",
        "Cost: $3.92 of $10.00",
        "Time: 1:04",
    ] {
        assert!(
            groups.iter().any(|h| h.label.as_deref() == Some(said)),
            "{said}: {groups:?}"
        );
    }
    assert!(
        with_role(&mut s, "Status").is_empty(),
        "the bar is a group, never a live region"
    );
    act(&mut s, || status.set(SessionStatus::Idle));
    step(&mut s, 3_000);
    assert_eq!(text_in(&s, "session-cost-clock").as_deref(), Some("1:02"));
}

#[test]
fn session_cost_footer_rolls_digits_in_place_and_fills_toward_the_budget_in_words() {
    let (mut s, cents) = rig(720, 320, 392_u64, |v| {
        session_cost_footer(move || session(SessionStatus::Running, v.get()))
    });
    assert!(!has(&s, "session-cost-note"), "no note under 80%");
    let before = bounds(&s, "session-cost-fill").expect("fill").width;
    act(&mut s, || cents.set(861));
    step(&mut s, 600);
    assert_eq!(text_in(&s, "session-cost-note").as_deref(), Some("86% of budget"));
    let after = bounds(&s, "session-cost-fill").expect("fill").width;
    assert!(after > before * 2.0, "{before} -> {after}");
    let cost = with_role(&mut s, "Group");
    assert!(cost.iter().any(|h| h.label.as_deref() == Some("Cost: $8.61 of $10.00")));
}

#[test]
fn session_cost_footer_breakdown_opens_on_focus_and_escape_closes_it() {
    let mut s = mount_sized(720, 360, || {
        gui::div()
            .padding_top(200.0)
            .child(session_cost_footer(session(SessionStatus::Idle, 400)))
    });
    assert!(!has(&s, "session-cost-breakdown"));
    press(&mut s, NamedKey::Tab);
    assert!(has(&s, "session-cost-breakdown"), "focus opens the breakdown");
    assert_eq!(with_role(&mut s, "Table").len(), 1);
    assert_eq!(count(&s, "session-cost-line"), 2);
    assert_eq!(text_in(&s, "session-cost-total").as_deref(), Some("Total $4.00"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "session-cost-breakdown"));
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "session-cost-breakdown"), "Enter opens it again");
}

#[test]
fn session_cost_footer_offers_raise_budget_once_paused_and_shows_loading_and_errors_in_place() {
    let (raised, n) = counter();
    let (mut s, status) = rig(720, 320, SessionStatus::Running, move |v| {
        let n = n.clone();
        session_cost_footer(move || session(v.get(), 1_000)).on_raise_budget(move || n.set(n.get().saturating_add(1)))
    });
    assert!(!has(&s, "session-cost-raise"));
    act(&mut s, || status.set(SessionStatus::Paused));
    assert_eq!(text_in(&s, "session-cost-note").as_deref(), Some("Paused at budget"));
    click(&mut s, "session-cost-raise");
    assert_eq!(raised.get(), 1);
    let s = mount(|| session_cost_footer(SessionCostFooterProps::default().loading(true)));
    assert!(has(&s, "session-cost-skeleton") && !has(&s, "session-cost-model"));
    let mut s =
        mount(|| session_cost_footer(SessionCostFooterProps::default().error(Some("Add a billing key.".to_owned()))));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
}

// --- sandbox meters ---------------------------------------------------------------------------------------------

fn box_meters(memory: u64) -> Vec<SandboxMeterData> {
    vec![
        SandboxMeterData::new(MeterKind::Cpu, vec![1_800, 2_000], 4_000),
        SandboxMeterData::new(
            MeterKind::Memory,
            vec![memory.saturating_sub(100_000_000), memory],
            8_000_000_000,
        ),
        SandboxMeterData::new(MeterKind::Network, vec![1_000_000, 3_600_000], 6_000_000).sent(vec![600_000, 652_000]),
    ]
}

#[test]
fn sandbox_meters_read_each_meter_as_one_sentence_and_warn_near_the_memory_limit() {
    let raised: Rc<Cell<Option<MeterKind>>> = Rc::default();
    let keep = raised.clone();
    let (mut s, memory) = rig(720, 600, 3_900_000_000_u64, move |v| {
        let raised = keep.clone();
        sandbox_meters(move || SandboxMetersProps::new("sbx-1", box_meters(v.get())))
            .on_raise_limit(move |k| raised.set(Some(k)))
    });
    let items = with_role(&mut s, "ListItem");
    for said in [
        "CPU: 2.0 of 4 cores, 50%",
        "Memory: 3.9 GB of 8.0 GB, 48%",
        "Network: 3.6 MB/s down, 652.0 kB/s up",
    ] {
        assert!(
            items.iter().any(|h| h.label.as_deref() == Some(said)),
            "{said}: {items:?}"
        );
    }
    assert!(!has(&s, "sandbox-meters-warning") && !has(&s, "sandbox-meter-level"));
    act(&mut s, || memory.set(7_700_000_000));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert!(text_in(&s, "sandbox-meters-warning").is_some_and(|w| w.contains("7.7 GB of 8.0 GB")));
    assert_eq!(count(&s, "sandbox-meter-level"), 1, "a glyph backs the colour");
    let items = with_role(&mut s, "ListItem");
    assert!(
        items
            .iter()
            .any(|h| h.label.as_deref() == Some("Memory: 7.7 GB of 8.0 GB, 96%, at the limit"))
    );
    click(&mut s, "sandbox-meters-raise");
    assert_eq!(raised.get(), Some(MeterKind::Memory));
    act(&mut s, || memory.set(5_000_000_000));
    assert!(!has(&s, "sandbox-meters-warning"), "with room the warning goes");
}

#[test]
fn sandbox_meters_redraw_once_per_sample_and_show_their_states_in_place() {
    let (mut s, memory) = rig(720, 600, 3_900_000_000_u64, |v| {
        sandbox_meters(move || SandboxMetersProps::new("sbx-1", box_meters(v.get())))
    });
    let lines = count(&s, "sandbox-meters-line");
    assert_eq!(lines, 3);
    let before = s.read(gui::reactive::graph).signals;
    for k in 0..5_u64 {
        act(&mut s, || memory.set(4_000_000_000_u64.saturating_add(k)));
    }
    assert_eq!(
        s.read(gui::reactive::graph).signals,
        before,
        "a sample does not grow the graph"
    );
    let (restarted, n) = counter();
    let mut s = mount(move || {
        sandbox_meters(SandboxMetersProps::new("sbx-1", box_meters(1)).state(MetersState::Stopped))
            .on_restart(move || n.set(n.get().saturating_add(1)))
    });
    click(&mut s, "sandbox-meters-restart");
    assert_eq!(restarted.get(), 1);
    let s = mount(|| sandbox_meters(SandboxMetersProps::new("sbx-1", Vec::new()).state(MetersState::Starting)));
    assert!(has(&s, "sandbox-meters-skeleton"));
    let mut s = mount(|| {
        sandbox_meters(SandboxMetersProps::new("sbx-1", Vec::new()).error(Some("Restart the sandbox.".to_owned())))
    });
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    let s = mount(|| sandbox_meters(SandboxMetersProps::new("sbx-1", box_meters(1)).variant(MetersVariant::Compact)));
    assert!(has(&s, "sandbox-meters-compact") && !has(&s, "sandbox-meters-header"));
}

// --- deploy status ----------------------------------------------------------------------------------------------

fn deploy(status: DeployState) -> DeployStatusProps {
    let build = match status {
        DeployState::Building => DeployStep::new("build", "Build", StepStatus::Running)
            .elapsed_ms(3_000)
            .log("compiling\n".to_owned()),
        DeployState::Failed => DeployStep::new("build", "Build", StepStatus::Failed)
            .duration_ms(Some(32_000))
            .log("\u{1b}[31mError\u{1b}[0m: type error\n".to_owned()),
        _ => DeployStep::new("build", "Build", StepStatus::Done)
            .duration_ms(Some(32_000))
            .log("done\n".to_owned()),
    };
    DeployStatusProps::new(status)
        .environment(DeployEnvironment::Production)
        .commit(Some("8f3c2a91d4be".to_owned()))
        .branch(Some("main".to_owned()))
        .elapsed_ms(17_000)
        .url((status == DeployState::Ready).then(|| "https://app.example.dev".to_owned()))
        .previous_deploy(Some(PreviousDeploy::new("3f9c2e1a77")))
        .error_text((status == DeployState::Failed).then(|| "Fix the type, then redeploy.".to_owned()))
        .steps(vec![
            DeployStep::new("install", "Install dependencies", StepStatus::Done)
                .duration_ms(Some(14_000))
                .log("ok\n".to_owned()),
            build,
        ])
}

#[test]
fn deploy_status_opens_the_running_log_folds_it_when_done_and_says_the_outcome_once() {
    let (mut s, status) = rig(640, 720, DeployState::Building, |v| {
        deploy_status(move || deploy(v.get())).on_cancel(|| {})
    });
    assert_eq!(
        text_in(&s, "deploy-status-label").as_deref(),
        Some("Building production")
    );
    assert_eq!(count(&s, "deploy-step-log"), 1, "the running step opens itself");
    assert_eq!(text_in(&s, "deploy-status-time").as_deref(), Some("17 s"));
    step(&mut s, 2_100);
    assert_eq!(text_in(&s, "deploy-status-time").as_deref(), Some("19 s"));
    assert!(has(&s, "deploy-status-cancel"));
    let buttons = with_role(&mut s, "Button");
    assert!(
        buttons.iter().any(|h| h.label.as_deref() == Some("Build, running")),
        "{buttons:?}"
    );
    act(&mut s, || status.set(DeployState::Ready));
    assert_eq!(count(&s, "deploy-step-log"), 0, "a finished step folds");
    assert!(!has(&s, "deploy-status-cancel"));
    assert_eq!(text_in(&s, "deploy-status-time").as_deref(), Some("46 s"));
    let said = with_role(&mut s, "Status");
    assert!(
        said.iter()
            .any(|h| h.label.as_deref() == Some("Deployed to production at app.example.dev")),
        "{said:?}"
    );
    assert!(has(&s, "deploy-status-url"));
}

#[test]
fn deploy_status_a_reader_opens_a_step_log_by_key_and_a_failure_opens_its_own() {
    let (mut s, status) = rig(640, 720, DeployState::Ready, |v| {
        deploy_status(move || deploy(v.get())).on_retry(|| {})
    });
    assert_eq!(count(&s, "deploy-step-log"), 0);
    click(&mut s, "deploy-step-button");
    assert_eq!(count(&s, "deploy-step-log"), 1);
    let logs = with_role(&mut s, "Region");
    assert!(
        logs.iter()
            .any(|h| h.label.as_deref() == Some("Install dependencies log"))
    );
    press(&mut s, NamedKey::Enter);
    assert_eq!(count(&s, "deploy-step-log"), 0, "Enter closes it again");
    act(&mut s, || status.set(DeployState::Failed));
    assert_eq!(text_in(&s, "deploy-status-label").as_deref(), Some("Build failed"));
    assert_eq!(count(&s, "deploy-step-log"), 1, "the failed step opens by itself");
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert!(has(&s, "deploy-status-retry"));
}

#[test]
fn deploy_status_rollback_asks_in_place_focuses_cancel_and_escape_backs_out() {
    let got: Rc<Cell<Option<String>>> = Rc::default();
    let keep = got.clone();
    let mut s = mount_sized(640, 720, move || {
        let got = keep;
        deploy_status(deploy(DeployState::Ready)).on_rollback(move |p: PreviousDeploy| got.set(Some(p.commit)))
    });
    click(&mut s, "deploy-status-rollback");
    assert!(has(&s, "deploy-status-confirm"));
    assert_eq!(
        text_in(&s, "deploy-status-confirm")
            .as_deref()
            .map(|t| t.starts_with("Roll back to 3f9c2e1?")),
        Some(true)
    );
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "deploy-status-confirm"), "Escape backs out");
    assert!(has(&s, "deploy-status-rollback"));
    click(&mut s, "deploy-status-rollback");
    click(&mut s, "deploy-status-confirm-rollback");
    assert_eq!(got.take().as_deref(), Some("3f9c2e1a77"));
    let s =
        mount(|| deploy_status(deploy(DeployState::Ready).environment(DeployEnvironment::Preview)).on_rollback(|_| {}));
    assert!(!has(&s, "deploy-status-rollback"), "previews never roll back");
}

#[test]
fn deploy_status_inline_names_the_running_step_and_offers_redeploy_on_failure() {
    let (retried, n) = counter();
    let (mut s, status) = rig(640, 200, DeployState::Building, move |v| {
        let n = n.clone();
        deploy_status_inline(move || deploy(v.get())).on_retry(move || n.set(n.get().saturating_add(1)))
    });
    assert_eq!(text_in(&s, "deploy-inline-label").as_deref(), Some("Build"));
    act(&mut s, || status.set(DeployState::Ready));
    assert_eq!(text_in(&s, "deploy-inline-detail").as_deref(), Some("app.example.dev"));
    act(&mut s, || status.set(DeployState::Failed));
    click(&mut s, "deploy-inline-retry");
    assert_eq!(retried.get(), 1);
}

// --- pull request card ------------------------------------------------------------------------------------------

fn pr(checks: Vec<PullRequestCheck>) -> PullRequestCardProps {
    PullRequestCardProps::new("Paginate the runs list", 482, PrStatus::Open)
        .branch(Some("feat/runs".to_owned()))
        .author(Some(PrAuthor::agent("Fern")))
        .files(files())
        .checks(checks)
        .mergeable(Mergeable::Ready)
        .review(Some(PrReview::new(PrReviewState::Approved, vec!["Ines".to_owned()])))
        .href(Some("https://git.example.dev/pull/482".to_owned()))
}

fn passing() -> Vec<PullRequestCheck> {
    vec![
        PullRequestCheck::new("ci / lint", CheckStatus::Passed).href(Some("https://ci/lint".to_owned())),
        PullRequestCheck::new("ci / test", CheckStatus::Passed),
    ]
}

#[test]
fn pull_request_card_merges_once_when_the_gate_is_open_and_says_why_when_it_is_not() {
    let (merged, n) = counter();
    let (mut s, checks) = rig(640, 760, passing(), move |v| {
        let n = n.clone();
        pull_request_card(move || pr(v.get())).on_merge(move || n.set(n.get().saturating_add(1)))
    });
    assert!(!has(&s, "pull-request-merge-reason"));
    click(&mut s, "pull-request-merge-button");
    assert_eq!(merged.get(), 1);
    act(&mut s, || {
        checks.set(vec![
            PullRequestCheck::new("ci / lint", CheckStatus::Failed).href(Some("https://ci/lint".to_owned())),
            PullRequestCheck::new("ci / test", CheckStatus::Passed),
        ]);
    });
    assert_eq!(
        text_in(&s, "pull-request-merge-reason").as_deref(),
        Some("A required check failed.")
    );
    let buttons = with_role(&mut s, "Button");
    let merge = buttons
        .iter()
        .find(|h| h.label.as_deref() == Some("Merge"))
        .unwrap_or_else(|| panic!("merge: {buttons:?}"));
    assert!(merge.disabled, "a blocked merge is unavailable");
    click(&mut s, "pull-request-merge-button");
    assert_eq!(merged.get(), 1, "a blocked merge never calls");
    assert!(
        has(&s, "pull-request-check-list"),
        "a failure opens the checks by itself"
    );
    let first = text_in(&s, "pull-request-check").unwrap_or_default();
    assert!(first.starts_with("ci / lint"), "failures sort first: {first}");
    let links = with_role(&mut s, "Link");
    assert!(
        links
            .iter()
            .any(|h| h.label.as_deref() == Some("Details for ci / lint")),
        "{links:?}"
    );
}

#[test]
fn pull_request_card_lists_files_on_demand_and_settles_into_one_line_once_merged() {
    let picked: Rc<Cell<Option<String>>> = Rc::default();
    let keep = picked.clone();
    let (mut s, status) = rig(640, 760, PrStatus::Open, move |v| {
        let picked = keep.clone();
        pull_request_card(move || pr(passing()).status(v.get()).merged_by(Some("Ines".to_owned())))
            .on_merge(|| {})
            .on_file_select(move |p| picked.set(Some(p)))
    });
    assert!(shows(&s, "Agent"), "an agent author is labelled");
    assert!(!has(&s, "pull-request-file-list"));
    click(&mut s, "pull-request-files");
    assert_eq!(count(&s, "changed-files-row"), files().len());
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowDown);
    assert!(picked.take().is_some(), "arrows move through the file list");
    act(&mut s, || status.set(PrStatus::Merged));
    assert!(has(&s, "pull-request-settled") && !has(&s, "pull-request-merge"));
    let said = with_role(&mut s, "Status");
    assert!(
        said.iter()
            .any(|h| h.label.as_deref() == Some("Pull request 482 merged by Ines")),
        "{said:?}"
    );
}

#[test]
fn pull_request_card_draft_offers_ready_for_review_and_compact_is_one_link() {
    let (ready, n) = counter();
    let mut s = mount(move || {
        pull_request_card(pr(passing()).status(PrStatus::Draft))
            .on_merge(|| {})
            .on_ready_for_review(move || n.set(n.get().saturating_add(1)))
    });
    assert!(!has(&s, "pull-request-merge-button"));
    click(&mut s, "pull-request-ready");
    assert_eq!(ready.get(), 1);
    let opened: Rc<Cell<Option<String>>> = Rc::default();
    let keep = opened.clone();
    let mut s = mount(move || {
        let opened = keep;
        pull_request_card(pr(passing()).variant(PullRequestCardVariant::Compact)).on_open(move |h| opened.set(Some(h)))
    });
    let links = with_role(&mut s, "Link");
    assert_eq!(links.len(), 1);
    assert!(
        links
            .first()
            .and_then(|h| h.label.as_deref())
            .is_some_and(|l| l.starts_with("Open pull request 482")),
        "{links:?}"
    );
    click(&mut s, "pull-request-compact");
    assert_eq!(opened.take().as_deref(), Some("https://git.example.dev/pull/482"));
}

// --- environment picker -----------------------------------------------------------------------------------------

fn places() -> Vec<EnvironmentOption> {
    vec![
        EnvironmentOption::new("local", EnvironmentKind::Local, "This machine").specs(Some("14 cores".to_owned())),
        EnvironmentOption::new("ssh", EnvironmentKind::Ssh, "build-02")
            .status(EnvironmentStatus::Offline)
            .status_text(Some("Unreachable".to_owned())),
        EnvironmentOption::new("cloud", EnvironmentKind::Cloud, "Cloud sandbox").sizes(vec![
            EnvironmentSize::new("2", "2 vCPU", "2 vCPU, 8 GB", 12),
            EnvironmentSize::new("4", "4 vCPU", "4 vCPU, 16 GB", 24),
        ]),
    ]
}

#[test]
fn environment_picker_arrows_choose_skipping_offline_hosts_with_one_tab_stop() {
    let (mut s, value) = rig(640, 520, "local".to_owned(), |v| {
        environment_picker(EnvironmentPickerProps::new(places())).value(v)
    });
    let radios = with_role(&mut s, "RadioButton");
    assert_eq!(radios.len(), 3);
    assert!(
        radios
            .iter()
            .any(|h| h.disabled && h.label.as_deref() == Some("build-02, SSH, Free, offline: Unreachable")),
        "{radios:?}"
    );
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(value.get_untracked(), "cloud", "offline hosts are skipped");
    assert!(has(&s, "environment-sizes"), "the chosen cloud option grows its sizes");
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(value.get_untracked(), "local", "arrows wrap");
    press(&mut s, NamedKey::End);
    assert_eq!(value.get_untracked(), "cloud");
    press(&mut s, NamedKey::Home);
    assert_eq!(value.get_untracked(), "local");
    act(&mut s, || value.set("ssh".to_owned()));
    let on = with_role(&mut s, "RadioButton");
    assert!(
        on.iter()
            .all(|h| !h.disabled || h.label.as_deref().is_some_and(|l| l.contains("offline")))
    );
}

/// A start as heard: the place and its size.
type StartedOn = (String, Option<String>);

#[test]
fn environment_picker_cost_and_estimate_follow_the_size_and_start_names_the_place() {
    let started: Rc<Cell<Option<StartedOn>>> = Rc::default();
    let keep = started.clone();
    let mut s = mount_sized(640, 520, move || {
        let started = keep;
        environment_picker(EnvironmentPickerProps::new(places()))
            .default_value("cloud")
            .on_start(move |id, size| started.set(Some((id, size))))
    });
    let est = with_role(&mut s, "Button");
    assert!(
        est.iter().any(|h| h.label.as_deref() == Some("Start on Cloud sandbox")),
        "{est:?}"
    );
    let rolled = |s: &gui::Scenario| s.last().nodes.iter().filter(|n| n.name == Some("rolling")).count();
    assert_eq!(rolled(&s), 1);
    let said = heard(&mut s);
    assert!(
        said.iter().any(|h| h.label.as_deref() == Some("$0.24")),
        "2 h at 12 cents"
    );
    let sizes = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("environment-size"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect::<Vec<_>>();
    let second = sizes.get(1).copied().expect("two sizes");
    s.click(second.x + second.width / 2.0, second.y + second.height / 2.0);
    ok(s.settle());
    let said = heard(&mut s);
    assert!(
        said.iter().any(|h| h.label.as_deref() == Some("$0.48")),
        "the estimate follows the size"
    );
    assert!(texts(&s).iter().any(|t| t == "$0.24/h"));
    click(&mut s, "environment-picker-start");
    assert_eq!(started.take(), Some(("cloud".to_owned(), Some("4".to_owned()))));
}

#[test]
fn environment_picker_offers_reconnect_beside_an_offline_host_and_reads_disabled() {
    let asked: Rc<Cell<Option<String>>> = Rc::default();
    let keep = asked.clone();
    let mut s = mount_sized(640, 520, move || {
        let asked = keep;
        environment_picker(EnvironmentPickerProps::new(places())).on_reconnect(move |id| asked.set(Some(id)))
    });
    assert_eq!(count(&s, "environment-reconnect"), 1);
    click(&mut s, "environment-reconnect");
    assert_eq!(asked.take().as_deref(), Some("ssh"));
    let mut s = mount(|| environment_picker(EnvironmentPickerProps::new(places()).disabled(true)));
    assert!(with_role(&mut s, "RadioButton").iter().all(|h| h.disabled));
    let s = mount(|| environment_picker(EnvironmentPickerProps::default().loading(true)));
    assert!(has(&s, "environment-picker-skeleton"));
}

// --- git graph --------------------------------------------------------------------------------------------------

fn history() -> Vec<GitCommit> {
    let c = |sha: &str, parents: &[&str], agent: bool| {
        GitCommit::new(
            sha,
            parents.iter().map(|p| (*p).to_owned()).collect(),
            format!("Commit {sha}"),
        )
        .author(if agent { "Fern" } else { "Ines" }.to_owned())
        .agent(agent)
        .date("1 h ago".to_owned())
    };
    vec![
        c("m000001", &["b000001", "f000001"], false).refs(vec!["HEAD -> main".to_owned()]),
        c("b000001", &["a000001"], false),
        c("f000001", &["a000001"], true).files(vec![ChangedFile::new("src/a.ts", FileStatus::Modified, 3, 1)]),
        c("a000001", &[], false),
    ]
}

#[test]
fn git_graph_reads_each_commit_and_walks_by_keys_opening_in_place() {
    let (mut s, sel) = rig(720, 600, String::new(), |v| {
        git_graph(GitGraphProps::new(history())).value(v)
    });
    let options = with_role(&mut s, "ListBoxOption");
    assert_eq!(options.len(), 4);
    assert_eq!(
        options.first().and_then(|h| h.label.as_deref()),
        Some("Commit m000001, Ines, 1 h ago, m000001, HEAD -> main")
    );
    assert!(
        options
            .iter()
            .any(|h| h.label.as_deref() == Some("Commit f000001, Fern, agent, 1 h ago, f000001"))
    );
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(
        sel.get_untracked(),
        "b000001",
        "the header's Agent only comes first, then the list"
    );
    letter(&mut s, 'j');
    assert_eq!(sel.get_untracked(), "f000001");
    press(&mut s, NamedKey::Enter);
    assert_eq!(count(&s, "git-commit-file"), 1, "the commit opens to its files");
    press(&mut s, NamedKey::ArrowLeft);
    assert!(!has(&s, "git-commit-detail"));
    press(&mut s, NamedKey::End);
    assert_eq!(sel.get_untracked(), "a000001");
    press(&mut s, NamedKey::Home);
    assert_eq!(sel.get_untracked(), "m000001");
}

#[test]
fn git_graph_agent_only_quiets_people_and_a_pushed_commit_joins_the_top() {
    let (mut s, log) = rig(720, 600, history(), |v| {
        git_graph(move || GitGraphProps::new(v.get()).fresh(vec!["n000001".to_owned()]))
    });
    let before = bounds(&s, "git-commit-row").expect("row").y;
    assert_eq!(count(&s, "git-commit-agent"), 1, "agent commits carry a label");
    click(&mut s, "git-graph-agent-only");
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Agent only"))
    );
    act(&mut s, || {
        let mut all = vec![GitCommit::new("n000001", vec!["m000001".to_owned()], "Pushed").agent(true)];
        all.extend(history());
        log.set(all);
    });
    assert_eq!(count(&s, "git-commit-row"), 5);
    assert_eq!(text_in(&s, "git-commit-subject").as_deref(), Some("Pushed"));
    assert!(
        (bounds(&s, "git-commit-row").expect("row").y - before).abs() < 0.5,
        "the new commit takes the top row"
    );
    let s = mount(|| git_graph(GitGraphProps::default().loading(true)));
    assert!(has(&s, "git-graph-skeleton"));
    let mut s = mount(|| git_graph(GitGraphProps::default().error(Some("No access.".to_owned()))).on_retry(|| {}));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert!(has(&s, "git-graph-retry"));
}

// --- repo map ---------------------------------------------------------------------------------------------------

fn small_repo() -> RepoNode {
    RepoNode::folder(
        "repo",
        vec![
            RepoNode::folder(
                "src",
                vec![
                    RepoNode::file("a.ts", 400, 3).touched(Touched::Read),
                    RepoNode::file("b.ts", 200, 9).touched(Touched::Changed(FileStatus::Modified)),
                ],
            ),
            RepoNode::file("old.md", 100, 1).touched(Touched::Changed(FileStatus::Deleted)),
        ],
    )
}

fn footer(s: &mut gui::Scenario) -> Option<String> {
    with_role(s, "Status").into_iter().find_map(|h| h.label)
}

#[test]
fn repo_map_names_every_tile_and_what_the_agent_did_to_it() {
    let mut s = mount_sized(720, 560, || repo_map(RepoMapProps::new(small_repo())));
    let labels: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    for want in [
        "src/, 600 lines",
        "src/a.ts, 400 lines, read by the agent",
        "src/b.ts, 200 lines, modified by the agent",
        "old.md, 100 lines, deleted by the agent",
    ] {
        assert!(labels.iter().any(|l| l == want), "{want} in {labels:?}");
    }
    assert_eq!(count(&s, "repo-map-letter"), 2, "changed files carry their letter");
    assert_eq!(count(&s, "repo-map-read"), 1);
    click(&mut s, "repo-map-churn");
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("src/b.ts, 9 commits in 90 days, modified by the agent"))
    );
    let s = mount(|| repo_map(RepoMapProps::default().loading(true)));
    assert!(has(&s, "repo-map-skeleton"));
    let s = mount(|| repo_map(RepoMapProps::new(RepoNode::folder("empty", Vec::new()))));
    assert!(has(&s, "repo-map-empty"));
    let mut s = mount(|| repo_map(RepoMapProps::default().error(Some("No index.".to_owned()))).on_retry(|| {}));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert!(has(&s, "repo-map-retry"));
}

#[test]
fn repo_map_keys_zoom_in_walk_the_tiles_select_and_come_back() {
    let chosen: Rc<Cell<usize>> = Rc::default();
    let seen = chosen.clone();
    let (mut s, path) = rig(720, 560, Vec::<String>::new(), move |v| {
        let seen = seen.clone();
        repo_map(RepoMapProps::new(small_repo())).path(v).on_select(move |p| {
            assert_eq!(p, "src/b.ts");
            seen.set(seen.get().saturating_add(1));
        })
    });
    // Lines, Churn, then the map's one tab stop.
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    assert_eq!(footer(&mut s).as_deref(), Some("src/, 600 lines"));
    press(&mut s, NamedKey::Enter);
    assert_eq!(path.get_untracked(), vec!["src".to_owned()]);
    assert_eq!(count(&s, "repo-map-tile"), 2);
    assert_eq!(
        footer(&mut s).as_deref(),
        Some("src/a.ts, 400 lines, read by the agent"),
        "focus follows in"
    );
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(
        footer(&mut s).as_deref(),
        Some("src/b.ts, 200 lines, modified by the agent")
    );
    press(&mut s, NamedKey::Enter);
    assert_eq!(chosen.get(), 1, "a file is selected, once");
    press(&mut s, NamedKey::Backspace);
    assert!(path.get_untracked().is_empty());
    assert_eq!(
        footer(&mut s).as_deref(),
        Some("src/, 600 lines"),
        "focus comes back to the folder it left"
    );
    press(&mut s, NamedKey::Escape);
    assert!(path.get_untracked().is_empty(), "the top has nowhere to go back to");
}

// --- inline hunk review -----------------------------------------------------------------------------------------

const HUNK_OLD: &str = "a\nb\nc\nd\ne\n";
const HUNK_NEW: &str = "a\nB\nc\nD\ne\nf\n";

fn said(s: &mut gui::Scenario) -> Option<String> {
    with_role(s, "Status").into_iter().find_map(|h| h.label)
}

fn groups(s: &mut gui::Scenario) -> Vec<String> {
    with_role(s, "Group")
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l.starts_with("Change "))
        .collect()
}

#[test]
fn inline_hunk_review_keys_decide_move_on_undo_and_save_the_file_they_make() {
    let saved: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let into = saved.clone();
    let mut s = mount_sized(720, 640, move || {
        inline_hunk_review(InlineHunkReviewProps::new("f.ts", HUNK_OLD, HUNK_NEW))
            .on_save(move |t| into.borrow_mut().push(t))
    });
    assert_eq!(
        groups(&mut s),
        [
            "Change 1 of 3, line 2",
            "Change 2 of 3, line 4",
            "Change 3 of 3, line 6"
        ]
    );
    assert_eq!(
        count(&s, "file-line"),
        8,
        "the whole file: 3 unchanged lines, 2 removed, 3 added"
    );
    assert!(
        with_role(&mut s, "Row")
            .iter()
            .any(|h| h.label.as_deref() == Some("Removed line 2: b"))
    );
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Accept change 2 of 3, line 4"))
    );
    click(&mut s, "inline-hunk-review-change");
    letter(&mut s, 'y');
    assert_eq!(said(&mut s).as_deref(), Some("Accepted change 1 of 3, line 2"));
    letter(&mut s, 'n');
    assert_eq!(
        text_in(&s, "inline-hunk-review-count").as_deref(),
        Some("2 of 3 changes reviewed")
    );
    letter(&mut s, 'u');
    assert_eq!(said(&mut s).as_deref(), Some("Undid change 2 of 3, line 4"));
    assert_eq!(
        text_in(&s, "inline-hunk-review-count").as_deref(),
        Some("1 of 3 changes reviewed")
    );
    letter(&mut s, 'n');
    letter(&mut s, 'y');
    assert!(
        groups(&mut s)
            .iter()
            .all(|g| g.ends_with("accepted") || g.ends_with("rejected"))
    );
    assert_eq!(
        count(&s, "inline-hunk-review-mark"),
        3,
        "each settled change keeps a mark that undoes it"
    );
    assert_eq!(count(&s, "file-line"), 6, "decided changes show one side");
    click(&mut s, "inline-hunk-review-save");
    assert_eq!(saved.borrow().as_slice(), ["a\nB\nc\nd\ne\nf\n"]);
    click(&mut s, "inline-hunk-review-mark");
    assert_eq!(
        groups(&mut s).first().map(String::as_str),
        Some("Change 1 of 3, line 2"),
        "the mark undoes"
    );
}

#[test]
fn inline_hunk_review_waits_on_the_change_being_written_and_decides_all_with_shift() {
    let (mut s, streaming) = rig(720, 640, true, |v| {
        inline_hunk_review(move || InlineHunkReviewProps::new("f.ts", HUNK_OLD, HUNK_NEW).streaming(v.get()))
            .on_save(|_| {})
    });
    assert_eq!(
        groups(&mut s).last().map(String::as_str),
        Some("Change 3 of 3, line 6, still being written")
    );
    assert_eq!(count(&s, "inline-hunk-review-accept"), 2);
    assert!(has(&s, "inline-hunk-review-writing"));
    click(&mut s, "inline-hunk-review-change");
    s.shortcut('y', Modifiers::default().shift(true));
    ok(s.settle());
    assert_eq!(said(&mut s).as_deref(), Some("Accepted all 2 changes"));
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Save file") && h.disabled)
    );
    act(&mut s, || streaming.set(false));
    assert!(!has(&s, "inline-hunk-review-writing"));
    assert_eq!(count(&s, "inline-hunk-review-actions"), 1);
    assert_eq!(
        count(&s, "inline-hunk-review-accept"),
        1,
        "the finished change takes a decision"
    );
    let mut s = mount(|| inline_hunk_review(InlineHunkReviewProps::new("f.ts", HUNK_OLD, HUNK_NEW).disabled(true)));
    assert_eq!(count(&s, "inline-hunk-review-accept"), 0);
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .all(|h| h.label.as_deref() != Some("Accept all changes"))
    );
    let s = mount(|| inline_hunk_review(InlineHunkReviewProps::new("f.ts", HUNK_OLD, HUNK_OLD)));
    assert!(has(&s, "inline-hunk-review-empty"));
    let s = mount(|| inline_hunk_review(InlineHunkReviewProps::default().loading(true)));
    assert!(has(&s, "inline-hunk-review-skeleton"));
}

// --- merge conflict ---------------------------------------------------------------------------------------------

fn two_conflicts(second: Option<MergeSuggestion>) -> MergeConflictProps {
    MergeConflictProps::new(
        "retry.ts",
        vec![
            ConflictHunk::new("one", 12, "a\nb\n", "a\nc\n")
                .scope("retry".to_owned())
                .suggestion(Some(MergeSuggestion::Ready {
                    text: "a\nbc\n".to_owned(),
                    why: "Keeps both.".to_owned(),
                })),
            ConflictHunk::new("two", 30, "x\n", "y\n").suggestion(second),
        ],
    )
    .ours_label("main".to_owned())
    .theirs_label("agent/fix".to_owned())
}

#[test]
fn merge_conflict_marks_what_differs_and_each_choice_folds_to_its_result_in_words() {
    let done: Rc<std::cell::RefCell<Vec<ConflictResolutions>>> = Rc::default();
    let into = done.clone();
    let mut s = mount_sized(900, 900, move || {
        merge_conflict(two_conflicts(Some(MergeSuggestion::Failed {
            why: "both sides renamed it.".to_owned(),
        })))
        .on_complete(move |r| into.borrow_mut().push(r))
    });
    let regions: Vec<String> = with_role(&mut s, "Region")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(regions, ["Conflict 1 of 2", "Conflict 2 of 2"]);
    let rows: Vec<String> = with_role(&mut s, "Row").into_iter().filter_map(|h| h.label).collect();
    assert!(rows.iter().any(|r| r == "Differs, line 13: b"), "{rows:?}");
    assert!(rows.iter().any(|r| r == "Line 12: a"));
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Keep theirs for conflict 2 of 2"))
    );
    assert!(shows(&s, "The agent could not merge: both sides renamed it."));
    assert_eq!(
        count(&s, "merge-conflict-use-merge"),
        1,
        "only a ready merge can be used"
    );
    assert!(shows(&s, "Resolve 2 more conflicts to finish this file."));
    click(&mut s, "merge-conflict-use-merge");
    assert!(shows(&s, "Used the agent's merge"));
    assert_eq!(said(&mut s).as_deref(), Some("Conflict 1 of 2: Used the agent's merge"));
    assert!(has(&s, "merge-conflict-result"));
    click(&mut s, "merge-conflict-keep-both");
    assert_eq!(
        text_in(&s, "merge-conflict-count").as_deref(),
        Some("2 of 2 conflicts resolved")
    );
    click(&mut s, "merge-conflict-complete");
    let got = done.borrow().first().cloned().expect("completed");
    assert_eq!(got.get("one").map(|r| r.text.as_str()), Some("a\nbc\n"));
    assert_eq!(
        got.get("two").map(|r| (r.choice, r.text.as_str())),
        Some((ConflictChoice::Both, "x\ny\n"))
    );
    click(&mut s, "merge-conflict-change");
    assert!(shows(&s, "Resolve 1 more conflict to finish this file."));
}

#[test]
fn merge_conflict_edits_by_hand_uses_all_merges_once_ready_and_reads_only_when_disabled() {
    let (mut s, second) = rig(900, 900, Some(MergeSuggestion::Loading), |v| {
        merge_conflict(move || two_conflicts(v.get())).on_complete(|_| {})
    });
    assert!(
        has(&s, "merge-conflict-merging"),
        "a merge still arriving shows as merging"
    );
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Use all 1 agent merges"))
    );
    act(&mut s, || {
        second.set(Some(MergeSuggestion::Ready {
            text: "xy\n".to_owned(),
            why: "Joined.".to_owned(),
        }));
    });
    assert!(!has(&s, "merge-conflict-merging"));
    click(&mut s, "merge-conflict-edit-by-hand");
    assert!(has(&s, "merge-conflict-field"));
    click(&mut s, "merge-conflict-field");
    type_text(&mut s, "!");
    click(&mut s, "merge-conflict-save-edit");
    assert!(shows(&s, "Edited by hand"));
    click(&mut s, "merge-conflict-use-all");
    assert_eq!(
        text_in(&s, "merge-conflict-count").as_deref(),
        Some("2 of 2 conflicts resolved")
    );
    assert!(!has(&s, "merge-conflict-use-all"), "nothing left to use");
    let mut s = mount(|| merge_conflict(two_conflicts(None).disabled(true)));
    assert_eq!(count(&s, "merge-conflict-keep-ours"), 0);
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .all(|h| h.label.as_deref() != Some("Mark resolved"))
    );
    let s = mount(|| merge_conflict(MergeConflictProps::new("f", Vec::new())));
    assert!(has(&s, "merge-conflict-empty"));
    let s = mount(|| merge_conflict(MergeConflictProps::default().loading(true)));
    assert!(has(&s, "merge-conflict-skeleton"));
    let mut s =
        mount(|| merge_conflict(MergeConflictProps::default().error(Some("No state.".to_owned()))).on_retry(|| {}));
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
}

// --- pr review --------------------------------------------------------------------------------------------------

fn review_comments() -> Vec<PrComment> {
    vec![
        PrComment::new("nit", ReviewSeverity::Nit, "a.ts", 2, "Name it plainly")
            .code("let x = 1\n".to_owned())
            .suggestion(Some("let count = 1\n".to_owned())),
        PrComment::new("bug", ReviewSeverity::Critical, "a.ts", 9, "Divides by zero").body("Guard it.".to_owned()),
        PrComment::new("warn", ReviewSeverity::Warning, "b.ts", 4, "Caps the wait")
            .code("wait(d)\n".to_owned())
            .suggestion(Some("wait(min(d, 1600))\n".to_owned())),
    ]
}

#[test]
fn pr_review_lists_comments_by_file_most_severe_first_and_reads_suggestions_line_by_line() {
    let applied: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let into = applied.clone();
    let mut s = mount_sized(800, 900, move || {
        pr_review(PullRequestReviewProps::new("Fix payouts", 418).comments(review_comments()))
            .on_apply(move |id| into.borrow_mut().push(id))
            .on_resolve(|_| {})
            .on_dismiss(|_| {})
    });
    let articles: Vec<String> = with_role(&mut s, "Article")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(articles, ["Divides by zero", "Name it plainly", "Caps the wait"]);
    let rows: Vec<String> = with_role(&mut s, "Row").into_iter().filter_map(|h| h.label).collect();
    assert!(rows.contains(&"Removed line 2: let x = 1".to_owned()), "{rows:?}");
    assert!(rows.contains(&"Added line 2: let count = 1".to_owned()));
    assert!(shows(&s, "Critical"), "severity is a word");
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Apply suggestion: Caps the wait"))
    );
    assert_eq!(
        count(&s, "pr-review-apply"),
        2,
        "only comments with a suggestion can apply one"
    );
    // J and K walk the comments.
    click(&mut s, "pr-review-comment");
    letter(&mut s, 'j');
    letter(&mut s, 'j');
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(
        applied.borrow().as_slice(),
        ["warn"],
        "Tab from the third comment reaches its Apply"
    );
    click(&mut s, "pr-review-filter-warning");
    assert_eq!(count(&s, "pr-review-comment"), 1);
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Warning, 1"))
    );
}

#[test]
fn pr_review_fix_all_waits_for_the_review_and_settled_comments_fold_in_place() {
    let fixed: Rc<std::cell::RefCell<Vec<Vec<String>>>> = Rc::default();
    let into = fixed.clone();
    let (mut s, phase) = rig(800, 900, ReviewPhase::Reviewing, move |v| {
        let into = into.clone();
        pr_review(move || {
            let mut list = review_comments();
            if let Some(first) = list.first_mut() {
                *first = first.clone().status(PrCommentStatus::Applied);
            }
            PullRequestReviewProps::new("Fix payouts", 418)
                .comments(list)
                .phase(v.get())
                .progress(Some("b.ts".to_owned()))
        })
        .on_fix_all(move |ids| into.borrow_mut().push(ids))
    });
    assert_eq!(text_in(&s, "pr-review-reviewing").as_deref(), Some("Reviewing b.ts"));
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Fix all 1 suggestions in one commit") && h.disabled)
    );
    assert_eq!(
        text_in(&s, "pr-review-comment-status").as_deref(),
        Some("Applied"),
        "an applied comment folds"
    );
    act(&mut s, || phase.set(ReviewPhase::Done));
    assert!(!has(&s, "pr-review-reviewing"));
    click(&mut s, "pr-review-fix-all");
    assert_eq!(fixed.borrow().as_slice(), [vec!["warn".to_owned()]]);
    let s = mount(|| pr_review(PullRequestReviewProps::new("Docs", 1)));
    assert!(shows(&s, "No issues found"));
    let mut s = mount(|| {
        pr_review(
            PullRequestReviewProps::new("Docs", 1)
                .phase(ReviewPhase::Failed)
                .error(Some("Ran out of context.".to_owned())),
        )
        .on_retry(|| {})
    });
    assert_eq!(with_role(&mut s, "Alert").len(), 1);
    assert!(has(&s, "pr-review-retry"));
    let s = mount(|| pr_review(PullRequestReviewProps::default().loading(true)));
    assert!(has(&s, "pr-review-skeleton"));
}

// --- best of n --------------------------------------------------------------------------------------------------

fn tries(third: AttemptStatus) -> Vec<BestOfNAttempt> {
    let file = |new: &str| diff_text("a\nb\n", new, "f.ts", 3);
    vec![
        BestOfNAttempt::new("a", "Sonnet", AttemptStatus::Done)
            .tests(Some((31, 31)))
            .files(vec![file("a\nB\nc\n")])
            .cost_cents(Some(42)),
        BestOfNAttempt::new("b", "Haiku", AttemptStatus::Done)
            .tests(Some((30, 31)))
            .files(vec![file("a\nB\n")])
            .cost_cents(Some(6)),
        BestOfNAttempt::new("c", "Llama", third)
            .tests(Some((32, 32)))
            .files(vec![file("A\nb\n"), diff_text("", "t\n", "f.test.ts", 3)])
            .cost_cents(Some(18))
            .recommended(true),
    ]
}

#[test]
fn best_of_n_reads_each_attempt_marks_the_best_in_words_and_compares_one_file() {
    let mut s = mount_sized(1_100, 900, || {
        best_of_n(BestOfNProps::new("Fix rounding", tries(AttemptStatus::Done)))
    });
    let radios = with_role(&mut s, "RadioButton");
    let labels: Vec<&str> = radios.iter().filter_map(|h| h.label.as_deref()).collect();
    assert_eq!(
        labels,
        [
            "Attempt 1, Sonnet, 31 of 31 tests pass",
            "Attempt 2, Haiku, 30 of 31 tests pass, 1 failed",
            "Attempt 3, Llama, recommended, 32 of 32 tests pass",
        ]
    );
    assert_eq!(
        count(&s, "best-of-n-best"),
        3,
        "tests (3), diff (2) and cost (2) each have one best"
    );
    assert_eq!(count(&s, "best-of-n-file"), 2, "every file any attempt touched");
    assert!(
        with_role(&mut s, "Row")
            .iter()
            .any(|h| h.label.as_deref() == Some("Added line 2: B")),
        "diffs read Added and Removed"
    );
    click(&mut s, "best-of-n-file");
    assert_eq!(
        count(&s, "best-of-n-untouched"),
        0,
        "f.ts is the most changed and compared first"
    );
    let files = with_role(&mut s, "Button");
    assert!(files.iter().any(|h| h.label.as_deref() == Some("f.test.ts")));
}

#[test]
fn best_of_n_arrows_choose_and_apply_takes_the_chosen_finished_attempt_once() {
    let applied: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let into = applied.clone();
    let (mut s, third) = rig(1_100, 900, AttemptStatus::Running, move |v| {
        let into = into.clone();
        best_of_n(move || BestOfNProps::new("Fix rounding", tries(v.get())))
            .on_apply(move |id| into.borrow_mut().push(id))
    });
    assert_eq!(count(&s, "best-of-n-best"), 3, "a running attempt does not compete");
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Apply attempt 3") && h.disabled),
        "the recommended attempt is chosen, and cannot apply while running"
    );
    click(&mut s, "best-of-n-attempt");
    press(&mut s, NamedKey::ArrowLeft);
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Apply attempt 3")),
        "arrows wrap from the first attempt to the last"
    );
    press(&mut s, NamedKey::Home);
    click(&mut s, "best-of-n-apply");
    assert_eq!(applied.borrow().as_slice(), ["a"]);
    act(&mut s, || third.set(AttemptStatus::Done));
    assert_eq!(count(&s, "best-of-n-best"), 3);
    click(&mut s, "best-of-n-attempt");
    press(&mut s, NamedKey::End);
    click(&mut s, "best-of-n-apply");
    assert_eq!(applied.borrow().as_slice(), ["a", "c"]);
}

// --- worktree switcher ------------------------------------------------------------------------------------------

fn trees() -> Vec<Worktree> {
    vec![
        Worktree::new("main", "main", "~/r").is_main(true),
        Worktree::new("retry", "agent/retry", "../wt-2")
            .ahead(4)
            .behind(1)
            .dirty(2)
            .stats(Some(PrStats {
                files: 7,
                additions: 186,
                deletions: 41,
            })),
        Worktree::new("split", "feat/split", "../wt-4")
            .ahead(9)
            .conflicts(vec!["a.ts".to_owned()]),
    ]
}

#[test]
fn worktree_switcher_trigger_says_drift_in_words_and_the_field_drives_the_list() {
    let (mut s, current) = rig(720, 640, "retry".to_owned(), |v| {
        worktree_switcher(WorktreeSwitcherProps::new(trees())).value(v)
    });
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Worktree agent/retry, 2 uncommitted, 4 ahead, 1 behind"))
    );
    click(&mut s, "worktree-switcher-trigger");
    assert_eq!(count(&s, "worktree-switcher-option"), 3);
    assert!(
        with_role(&mut s, "ListBoxOption")
            .iter()
            .any(|h| h.label.as_deref() == Some("main, main checkout, clean, up to date"))
    );
    assert_eq!(
        text_in(&s, "worktree-switcher-summary").as_deref(),
        Some("4 commits into main, 7 files"),
        "the preview follows the highlight, which starts on the current worktree"
    );
    type_text(&mut s, "split");
    assert_eq!(count(&s, "worktree-switcher-option"), 1, "the list filters as you type");
    press(&mut s, NamedKey::Enter);
    assert_eq!(current.get_untracked(), "split");
    assert_eq!(count(&s, "worktree-switcher-option"), 0, "Enter switches and closes");
}

#[test]
fn worktree_switcher_arrows_move_the_preview_and_conflicts_hold_apply() {
    let applied: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let into = applied.clone();
    let mut s = mount_sized(720, 640, move || {
        worktree_switcher(WorktreeSwitcherProps::new(trees()))
            .default_value("retry")
            .default_open(true)
            .on_apply(move |id| into.borrow_mut().push(id))
            .on_create(|| {})
    });
    assert!(has(&s, "worktree-switcher-list"), "open at first");
    click(&mut s, "worktree-switcher-search");
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(
        with_role(&mut s, "Alert").len(),
        1,
        "the split's conflicts are an alert"
    );
    assert!(shows(&s, "a.ts"));
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Apply to main") && h.disabled),
        "conflicts hold Apply"
    );
    press(&mut s, NamedKey::ArrowUp);
    click(&mut s, "worktree-switcher-apply");
    assert_eq!(applied.borrow().as_slice(), ["retry"]);
    assert!(has(&s, "worktree-switcher-create"));
    let mut s = mount(|| worktree_switcher(WorktreeSwitcherProps::new(trees()).disabled(true)));
    assert!(with_role(&mut s, "Button").iter().any(|h| h.disabled));
    let s = mount(|| worktree_switcher(WorktreeSwitcherProps::default().loading(true)));
    assert!(has(&s, "worktree-switcher-skeleton"));
}

/// The label of the node the focused-or-first combobox names as its active descendant.
fn active_option(s: &mut gui::Scenario) -> Option<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    let target = tree
        .nodes
        .iter()
        .find(|(_, n)| n.role() == gui::Role::ComboBox)
        .and_then(|(_, n)| n.active_descendant())?;
    tree.nodes
        .iter()
        .find(|(id, _)| *id == target)
        .and_then(|(_, n)| n.label().map(str::to_owned))
}

#[test]
fn worktree_switcher_field_names_the_highlighted_option_across_filtering_and_reopening() {
    let mut s = mount_sized(720, 640, || {
        worktree_switcher(WorktreeSwitcherProps::new(trees())).default_value("retry")
    });
    let mut graph = Vec::new();
    for _ in 0..3 {
        click(&mut s, "worktree-switcher-trigger");
        assert_eq!(
            active_option(&mut s).as_deref(),
            Some("agent/retry, 2 uncommitted, 4 ahead, 1 behind")
        );
        type_text(&mut s, "split");
        assert_eq!(count(&s, "worktree-switcher-option"), 1);
        assert_eq!(
            active_option(&mut s).as_deref(),
            Some("feat/split, clean, 9 ahead"),
            "the rows that left gave way"
        );
        press(&mut s, NamedKey::Escape);
        graph.push(s.read(gui::reactive::graph).signals);
    }
    assert!(
        graph.windows(2).all(|w| w.first() == w.last()),
        "no growth across openings: {graph:?}"
    );
}

// --- task composer ----------------------------------------------------------------------------------------------

fn composer_props() -> TaskComposerProps {
    TaskComposerProps::new(
        vec![
            TaskRepo::new("ledger", "acme/ledger", vec!["main".to_owned(), "dev".to_owned()]),
            TaskRepo::new("docs", "acme/docs", vec!["trunk".to_owned()]),
        ],
        vec![
            EnvironmentOption::new("cloud", EnvironmentKind::Cloud, "Cloud sandbox"),
            EnvironmentOption::new("ssh", EnvironmentKind::Ssh, "build-02").status(EnvironmentStatus::Offline),
        ],
    )
}

fn sent_tasks() -> (
    Rc<std::cell::RefCell<Vec<TaskSubmission>>>,
    impl Fn(TaskSubmission) + Clone + 'static,
) {
    let got: Rc<std::cell::RefCell<Vec<TaskSubmission>>> = Rc::default();
    let into = got.clone();
    (got, move |t| into.borrow_mut().push(t))
}

#[test]
fn task_composer_enter_codes_mod_enter_asks_and_each_selector_names_its_value() {
    let (got, hear) = sent_tasks();
    let mut s = mount_sized(800, 500, move || {
        task_composer(composer_props()).default_attempts(2_u32).on_submit(hear)
    });
    let buttons: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    for want in [
        "Repository: ledger",
        "Branch: main",
        "Runs on: Cloud sandbox",
        "Attempts: 2x",
    ] {
        assert!(buttons.iter().any(|b| b == want), "{want} in {buttons:?}");
    }
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "fix it");
    press(&mut s, NamedKey::Enter);
    let first = got.borrow().first().cloned().expect("sent");
    assert_eq!(
        (
            first.text.as_str(),
            first.mode,
            first.repo.as_str(),
            first.branch.as_str(),
            first.attempts
        ),
        ("fix it", TaskMode::Code, "ledger", "main", 2)
    );
    assert_eq!(first.environment, "cloud");
    type_text(&mut s, "why");
    s.press(NamedKey::Enter, Modifiers::default().command(true));
    ok(s.settle());
    assert_eq!(got.borrow().last().map(|t| t.mode), Some(TaskMode::Ask));
}

#[test]
fn task_composer_offline_place_explains_itself_and_disabled_offers_its_action() {
    let (got, hear) = sent_tasks();
    let mut s = mount_sized(800, 500, move || {
        task_composer(composer_props())
            .default_environment("ssh")
            .on_submit(hear)
    });
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Runs on: Cloud sandbox")),
        "an offline place is never the one picked"
    );
    click(&mut s, "task-composer-environment");
    assert_eq!(count(&s, "dropdown-menu-item"), 2, "offline places stay listed");
    assert!(shows(&s, "Offline"));
    assert!(got.borrow().is_empty());
    let hit: Rc<Cell<usize>> = Rc::default();
    let seen = hit.clone();
    let mut s = mount_sized(800, 500, move || {
        task_composer(
            TaskComposerProps::default()
                .disabled(true)
                .disabled_reason(Some("No repository is connected.".to_owned())),
        )
        .disabled_action("Connect GitHub", move || seen.set(seen.get().saturating_add(1)))
    });
    assert!(shows(&s, "No repository is connected."));
    click(&mut s, "task-composer-disabled-action");
    assert_eq!(hit.get(), 1);
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Code") && h.disabled)
    );
    let mut s = mount(|| {
        task_composer(composer_props().error(Some("The clone failed. Reconnect GitHub, then try again.".to_owned())))
    });
    assert_eq!(with_role(&mut s, "Alert").len(), 1, "the error is an alert");
}

// --- cli agent replica ------------------------------------------------------------------------------------------

fn cli_tool(id: &str, state: CliToolState, result: &[&str]) -> CliLine {
    CliLine::new(
        id,
        CliLineKind::Tool {
            name: "Read".to_owned(),
            args: "src/retry.ts".to_owned(),
            state,
            result: result.iter().map(|r| (*r).to_owned()).collect(),
        },
    )
}

fn tools_heard(s: &mut gui::Scenario) -> Vec<String> {
    with_role(s, "Group")
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l.starts_with("Read "))
        .collect()
}

#[test]
fn cli_agent_replica_plays_steps_in_place_pauses_and_says_the_end_once() {
    let ended: Rc<Cell<u32>> = Rc::default();
    let hear = ended.clone();
    let script = vec![
        CliStep::line(500, cli_tool("t", CliToolState::Running, &[]))
            .with_activity(CliActivity::new("Reading", 900, 1_800)),
        CliStep::line(500, cli_tool("t", CliToolState::Done, &["Read 64 lines"])),
        CliStep::line(500, CliLine::new("x", CliLineKind::Text("Fixed.".to_owned()))),
    ];
    let mut s = mount_sized(900, 700, move || {
        let hear = hear.clone();
        cli_agent_replica(
            CliAgentReplicaProps::default()
                .lines(vec![CliLine::new(
                    "p",
                    CliLineKind::Prompt("Fix the retry test".to_owned()),
                )])
                .script(script),
        )
        .on_end(move || hear.set(hear.get().saturating_add(1)))
    });
    assert_eq!(
        with_role(&mut s, "Log")
            .first()
            .and_then(|h| h.label.clone())
            .as_deref(),
        Some("Agent session")
    );
    assert!(shows(&s, "> Fix the retry test"));
    assert!(tools_heard(&mut s).is_empty(), "nothing plays before its delay");
    step(&mut s, 520);
    assert_eq!(tools_heard(&mut s), ["Read src/retry.ts, running"]);
    assert!(shows(&s, "Running\u{2026}"), "a running tool with nothing back says so");
    assert!(shows(&s, "Reading\u{2026}"));
    assert!(shows(
        &s,
        "(0.9 s \u{00B7} \u{2193} 1.8k tokens \u{00B7} esc to interrupt)"
    ));
    click(&mut s, "cli-agent-pause");
    assert_eq!(
        with_role(&mut s, "Button")
            .iter()
            .filter(|h| h.label.as_deref() == Some("Play"))
            .count(),
        1
    );
    step(&mut s, 2_000);
    assert_eq!(
        tools_heard(&mut s),
        ["Read src/retry.ts, running"],
        "paused holds the session"
    );
    click(&mut s, "cli-agent-pause");
    step(&mut s, 520);
    assert_eq!(
        tools_heard(&mut s),
        ["Read src/retry.ts, done"],
        "the step replaced the line with its id"
    );
    assert!(shows(&s, "Read 64 lines"));
    assert!(!has(&s, "cli-agent-activity"), "a step with no status line drops it");
    step(&mut s, 520);
    assert!(shows(&s, "Fixed."));
    assert_eq!(said(&mut s).as_deref(), Some("The session finished"));
    assert_eq!(ended.get(), 1);
    assert!(!has(&s, "cli-agent-pause"), "a finished session offers replay instead");
    step(&mut s, 3_000);
    assert_eq!(ended.get(), 1, "the end is heard once");
    click(&mut s, "cli-agent-replay");
    assert!(!shows(&s, "Fixed."), "replay starts over");
    assert!(tools_heard(&mut s).is_empty());
    step(&mut s, 520);
    assert_eq!(
        tools_heard(&mut s),
        ["Read src/retry.ts, running"],
        "replay plays again"
    );
    step(&mut s, 520);
    step(&mut s, 520);
    assert_eq!(ended.get(), 2);
}

#[test]
fn cli_agent_replica_folds_long_output_reads_the_plan_and_diff_in_words() {
    let lines: Vec<String> = (1..=7).map(|i| format!("line {i}")).collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let session = vec![
        cli_tool("b", CliToolState::Failed, &refs),
        CliLine::new(
            "plan",
            CliLineKind::Todo(vec![
                ("Take a clock".to_owned(), CliTodoState::Done),
                ("Seed the jitter".to_owned(), CliTodoState::Active),
                ("Run the tests".to_owned(), CliTodoState::Pending),
            ]),
        ),
        CliLine::new(
            "d",
            CliLineKind::Diff {
                path: "src/a.ts".to_owned(),
                lines: vec![
                    chatcn::agents::DiffLine::new(DiffKind::Removed, "const a = 1", Some(3), None),
                    chatcn::agents::DiffLine::new(DiffKind::Added, "const a = 2", None, Some(3)),
                ],
            },
        ),
        CliLine::new(
            "q",
            CliLineKind::Approval {
                question: "Run this command?".to_owned(),
                detail: "pnpm db:migrate".to_owned(),
                options: vec!["Yes".to_owned(), "No".to_owned()],
                chosen: Some(0),
            },
        ),
    ];
    let mut s = mount_sized(900, 900, move || {
        cli_agent_replica(
            CliAgentReplicaProps::default()
                .variant(CliVariant::Plain)
                .welcome(false)
                .placeholder(None)
                .lines(session),
        )
    });
    assert!(!has(&s, "cli-agent-titlebar"), "plain has no title bar");
    assert!(!has(&s, "cli-agent-input"), "no placeholder hides the input");
    assert!(!has(&s, "cli-agent-pause"), "nothing to play");
    assert_eq!(tools_heard(&mut s), ["Read src/retry.ts, failed"]);
    assert!(
        shows(&s, "line 4") && !shows(&s, "line 5"),
        "output folds after four lines"
    );
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|h| h.label.as_deref() == Some("Show 3 more lines"))
    );
    click(&mut s, "cli-agent-more");
    assert!(shows(&s, "line 7"));
    assert!(!has(&s, "cli-agent-more"));
    let plan: Vec<String> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(
        plan,
        [
            "Take a clock, done",
            "Seed the jitter, in progress",
            "Run the tests, to do"
        ]
    );
    assert!(shows(&s, "Updated src/a.ts with 1 addition and 1 removal"));
    let heard: Vec<String> = heard(&mut s).into_iter().filter_map(|h| h.label).collect();
    assert!(heard.iter().any(|l| l.starts_with("Removed line 3")), "{heard:?}");
    assert!(heard.iter().any(|l| l.starts_with("Added line 3")), "{heard:?}");
    assert!(
        with_role(&mut s, "Group")
            .iter()
            .any(|h| h.label.as_deref() == Some("Run this command?"))
    );
    assert!(shows(&s, "\u{276F} 1. Yes"));
}

#[test]
fn cli_agent_replica_shows_a_script_finished_when_it_does_not_play() {
    let mut s = mount(|| {
        cli_agent_replica(
            CliAgentReplicaProps::default()
                .auto_play(false)
                .script(vec![CliStep::line(
                    500,
                    CliLine::new("x", CliLineKind::Text("Fixed.".to_owned())),
                )]),
        )
    });
    assert!(shows(&s, "Fixed."));
    assert!(has(&s, "cli-agent-replay"));
    assert_eq!(
        said(&mut s).as_deref().unwrap_or(""),
        "",
        "nothing played, nothing to say"
    );
}

// --- error fix card ---------------------------------------------------------------------------------------------

fn fix_props() -> ErrorFixCardProps {
    ErrorFixCardProps::new("TypeError", "Cannot read properties of undefined (reading 'nextRunAt')")
        .location(Some(ErrorLocation::new("src/batch-row.tsx", 12, Some(13))))
        .code(Some(
            "const a = 1\nconst eta = batch.schedule.nextRunAt\nreturn eta".to_owned(),
        ))
        .code_start(11)
        .fix_code(Some("const eta = batch.schedule?.nextRunAt".to_owned()))
        .diagnosis("Manual batches have no schedule.".to_owned())
        .fix_title("Guard the missing schedule".to_owned())
        .steps(vec!["Edit".to_owned(), "Rebuild".to_owned(), "Check".to_owned()])
        .result(Some("No errors for 30 s.".to_owned()))
}

fn rows_heard(s: &mut gui::Scenario) -> Vec<String> {
    with_role(s, "Row").into_iter().filter_map(|h| h.label).collect()
}

#[test]
fn error_fix_card_marks_the_error_line_runs_its_steps_and_shows_the_fix_as_removed_and_added() {
    let phase = Signal::new(ErrorFixPhase::Idle);
    let done = Signal::new(0_usize);
    let (fixes, f) = counter();
    let (undos, u) = counter();
    let picked: Rc<OnceCell<ErrorLocation>> = Rc::default();
    let pick = picked.clone();
    let mut s = mount_sized(800, 900, move || {
        let (f, u, pick) = (f.clone(), u.clone(), pick.clone());
        error_fix_card(move || fix_props().phase(phase.get()).steps_done(done.get()))
            .on_fix(move || f.set(f.get().saturating_add(1)))
            .on_undo(move || u.set(u.get().saturating_add(1)))
            .on_location_select(move |l| {
                pick.set(l).unwrap_or_default();
            })
    });
    let article = with_role(&mut s, "Article");
    assert_eq!(
        article.first().and_then(|h| h.label.clone()).as_deref(),
        Some("TypeError: Cannot read properties of undefined (reading 'nextRunAt')")
    );
    assert_eq!(
        rows_heard(&mut s),
        [
            "Line 11: const a = 1",
            "Error here, line 12: const eta = batch.schedule.nextRunAt",
            "Line 13: return eta"
        ]
    );
    click(&mut s, "error-fix-location");
    assert_eq!(picked.get().map(|l| l.line), Some(12));
    assert!(
        shows(&s, "batch.schedule.nextRunAt"),
        "the run from the column is its own text"
    );
    assert!(!has(&s, "error-fix-steps"), "no steps before the fix");
    click(&mut s, "error-fix-fix");
    assert_eq!(fixes.get(), 1);
    act(&mut s, || {
        phase.set(ErrorFixPhase::Fixing);
        done.set(1);
    });
    let steps: Vec<String> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(steps, ["Done: Edit", "Now: Rebuild", "Next: Check"]);
    assert!(shows(&s, "Fixing: Guard the missing schedule"));
    assert!(has(&s, "error-fix-clock"));
    step(&mut s, 2_100);
    assert!(shows(&s, "2 s"), "the clock runs while fixing");
    assert!(!has(&s, "error-fix-fix"), "no second fix while one runs");
    act(&mut s, || {
        phase.set(ErrorFixPhase::Fixed);
        done.set(3);
    });
    assert_eq!(
        rows_heard(&mut s),
        [
            "Line 11: const a = 1",
            "Removed line 12: const eta = batch.schedule.nextRunAt",
            "Added line 12: const eta = batch.schedule?.nextRunAt",
            "Line 13: return eta"
        ]
    );
    assert_eq!(said(&mut s).as_deref(), Some("No errors for 30 s."));
    assert!(shows(&s, "Runtime error, fixed"));
    assert!(!has(&s, "error-fix-clock"));
    click(&mut s, "error-fix-undo");
    assert_eq!(undos.get(), 1);
}

#[test]
fn error_fix_card_failed_fix_is_an_alert_with_try_again_and_diagnosing_holds_the_fix() {
    let mut s = mount_sized(800, 900, || {
        error_fix_card(
            fix_props()
                .phase(ErrorFixPhase::Failed)
                .steps_done(2)
                .error(Some("A hydration mismatch now; pass a fixed locale.".to_owned())),
        )
        .on_fix(|| {})
    });
    let steps: Vec<String> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(steps, ["Done: Edit", "Done: Rebuild", "Failed: Check"]);
    assert_eq!(with_role(&mut s, "Alert").len(), 1, "what to do next is an alert");
    assert!(shows(&s, "Try another fix"));
    assert!(said(&mut s).is_none(), "nothing is announced as fixed");
    let (fixes, _) = counter();
    let f = fixes.clone();
    let mut s = mount_sized(800, 900, move || {
        error_fix_card(fix_props().diagnosing(true)).on_fix(move || f.set(f.get().saturating_add(1)))
    });
    assert!(shows(&s, "Diagnosing"));
    assert!(
        with_role(&mut s, "Button").iter().any(|h| h.disabled),
        "Fix it waits on the diagnosis"
    );
    click(&mut s, "error-fix-fix");
    assert_eq!(fixes.get(), 0);
    let s = mount_sized(800, 900, || {
        error_fix_card(fix_props().disabled(true).code(None).kind(ErrorKind::Build)).on_fix(|| {})
    });
    assert!(!has(&s, "error-fix-fix"), "read only has no actions");
    assert!(!has(&s, "error-fix-frame"), "no code, no frame");
    assert!(shows(&s, "Build error"));
}

// --- next edit ghost --------------------------------------------------------------------------------------------

const GHOST_CODE: &str = "fn settle(account_id: u64) {\n    let l = ledger(account_id);\n    log(user_id);\n}";

fn edit_rows(s: &mut gui::Scenario) -> Vec<String> {
    with_role(s, "Row").into_iter().filter_map(|h| h.label).collect()
}

#[test]
fn next_edit_ghost_tab_jumps_to_a_far_edit_then_accepts_and_escape_dismisses() {
    let accepted: Rc<OnceCell<(String, Caret)>> = Rc::default();
    let took = accepted.clone();
    let stages: Rc<Cell<u32>> = Rc::default();
    let staged = stages.clone();
    let next = Signal::new(Some(NextEdit::Edit {
        start_line: 3,
        end_line: 3,
        text: "    log(account_id);".to_owned(),
    }));
    let mut s = mount_sized(800, 500, move || {
        let (took, staged) = (took.clone(), staged.clone());
        next_edit_ghost(move || {
            NextEditGhostProps::new("src/settle.rs", GHOST_CODE, Caret::new(2, 4)).suggestion(next.get())
        })
        .on_accept(move |code, at| {
            took.set((code, at)).unwrap_or_default();
        })
        .on_stage_change(move |st| {
            assert_eq!(st, EditStage::Jumped);
            staged.set(staged.get().saturating_add(1));
        })
    });
    assert_eq!(
        said(&mut s).as_deref(),
        Some("Next edit at line 3. Tab to jump, Esc to dismiss.")
    );
    assert!(
        edit_rows(&mut s).contains(&"Line 3:     log( removed user_id  suggested account_id );".to_owned()),
        "{:?}",
        edit_rows(&mut s)
    );
    assert!(shows(&s, "to jump here"));
    assert!(shows(&s, "Ln 2, Col 5"));
    assert!(shows(&s, "Click the editor to use Tab"));
    click(&mut s, "next-edit-editor");
    assert!(
        !shows(&s, "Click the editor to use Tab"),
        "the hint goes once the editor has focus"
    );
    press(&mut s, NamedKey::Tab);
    assert_eq!(stages.get(), 1);
    assert!(accepted.get().is_none(), "the first Tab only jumps");
    assert_eq!(said(&mut s).as_deref(), Some("Tab to accept, Esc to dismiss."));
    assert!(shows(&s, "Ln 3, Col 5"), "the cursor moved to the edit");
    assert!(shows(&s, "to accept"));
    press(&mut s, NamedKey::Tab);
    let (code, at) = accepted.get().cloned().expect("accepted");
    assert!(code.contains("log(account_id);") && !code.contains("user_id"));
    assert_eq!(at, Caret::new(3, 20));
    assert!(!has(&s, "next-edit-hint"), "an accepted edit leaves until the next one");
    act(&mut s, || {
        next.set(Some(NextEdit::Complete {
            text: "\n    done();".to_owned(),
        }))
    });
    assert!(has(&s, "next-edit-hint"));
    assert!(edit_rows(&mut s).contains(&"Suggested:     done();".to_owned()));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "next-edit-hint"), "Esc dismisses");
    assert_eq!(said(&mut s).unwrap_or_default(), "");
}

#[test]
fn next_edit_ghost_strikes_replaced_lines_shows_the_jump_pill_and_reads_off_and_thinking() {
    let mut s = mount_sized(800, 600, || {
        next_edit_ghost(
            NextEditGhostProps::new("src/settle.rs", GHOST_CODE, Caret::new(3, 4)).suggestion(Some(NextEdit::Edit {
                start_line: 2,
                end_line: 3,
                text: "    let l = ledger(account_id);\n    log(account_id);\n    l.settle()".to_owned(),
            })),
        )
    });
    let rows = edit_rows(&mut s);
    assert!(
        rows.contains(&"Removed line 2:     let l = ledger(account_id);".to_owned()),
        "{rows:?}"
    );
    assert!(rows.contains(&"Removed line 3:     log(user_id);".to_owned()));
    assert_eq!(rows.iter().filter(|r| r.starts_with("Suggested: ")).count(), 3);
    assert_eq!(
        said(&mut s).as_deref(),
        Some("Tab to accept, Esc to dismiss."),
        "the cursor is inside the edit"
    );
    let long: String = (1..=40).map(|i| format!("line {i}\n")).collect();
    let mut s = mount_sized(800, 600, move || {
        next_edit_ghost(
            NextEditGhostProps::new("a.txt", long, Caret::new(1, 0))
                .height(Some(200.0))
                .suggestion(Some(NextEdit::Edit {
                    start_line: 30,
                    end_line: 30,
                    text: "line thirty".to_owned(),
                })),
        )
    });
    assert!(shows(&s, "Jump to line 30"));
    click(&mut s, "next-edit-jump");
    assert!(!has(&s, "next-edit-jump"), "the pill goes once jumped");
    assert!(shows(&s, "Ln 30, Col 1"));
    let mut s = mount(|| next_edit_ghost(NextEditGhostProps::new("a.rs", "x", Caret::new(1, 1)).pending(true)));
    assert_eq!(said(&mut s).as_deref(), Some("Thinking"));
    let mut s = mount(|| {
        next_edit_ghost(
            NextEditGhostProps::new("a.rs", "x", Caret::new(1, 1))
                .disabled(true)
                .suggestion(Some(NextEdit::Complete { text: "y".to_owned() })),
        )
    });
    assert_eq!(said(&mut s).as_deref(), Some("Suggestions are off"));
    assert!(!has(&s, "next-edit-hint"), "no suggestion shows while off");
}

// --- agents window ----------------------------------------------------------------------------------------------

fn fleet() -> Vec<WorkspaceAgent> {
    vec![
        WorkspaceAgent::new(
            "retry",
            "Fix the retry test",
            AgentRunState::Done,
            "laptop",
            "agent/retry",
        )
        .worktree("~/wt/retry".to_owned())
        .elapsed(256)
        .additions(22)
        .deletions(9)
        .tokens(22_000)
        .cost_cents(21)
        .activity(vec![
            AgentActivity::new("1", ActivityKind::Read, "src/retry.ts"),
            AgentActivity::new("2", ActivityKind::Edit, "src/retry.ts").result(Some("+6 -3".to_owned())),
        ]),
        WorkspaceAgent::new(
            "batch",
            "Add a batch column",
            AgentRunState::Waiting,
            "cloud",
            "agent/batch",
        )
        .request(Some(
            AgentRequest::new("Run a migration on staging?").command(Some("pnpm db:migrate".to_owned())),
        )),
        WorkspaceAgent::new(
            "vitest",
            "Upgrade vitest",
            AgentRunState::Running,
            "cloud",
            "agent/vitest",
        )
        .started_at(Some(std::time::Duration::ZERO)),
        WorkspaceAgent::new(
            "profile",
            "Profile settlement",
            AgentRunState::Failed,
            "build",
            "agent/profile",
        )
        .error(Some(
            "perf is not allowed on build. Allow it on the host, then retry.".to_owned(),
        )),
    ]
}

fn spots() -> Vec<AgentLocation> {
    vec![
        AgentLocation::new("laptop", "This laptop", LocationKind::Local),
        AgentLocation::new("cloud", "Cloud sandboxes", LocationKind::Cloud),
        AgentLocation::new("build", "build", LocationKind::Ssh),
        AgentLocation::new("db", "staging-db", LocationKind::Ssh).offline(true),
    ]
}

/// The label of the node the reader hears as current.
fn current(s: &mut gui::Scenario) -> Option<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .find(|(_, n)| n.aria_current().is_some())
        .and_then(|(_, n)| n.label().map(str::to_owned))
}

/// The labels of the tabs the reader hears selected.
fn selected_tabs(s: &mut gui::Scenario) -> Vec<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .filter(|(_, n)| n.role() == gui::Role::Tab && n.is_selected() == Some(true))
        .filter_map(|(_, n)| n.label().map(str::to_owned))
        .collect()
}

#[test]
fn agents_window_sidebar_is_a_navigation_by_place_and_the_arrows_move_the_current_agent() {
    let heard_value: Rc<Cell<u32>> = Rc::default();
    let h = heard_value.clone();
    let mut s = mount_sized(1_100, 700, move || {
        agents_window(AgentsWindowProps::new(fleet(), spots()))
            .on_value_change(move |_: String| h.set(h.get().saturating_add(1)))
            .on_reconnect(|_| {})
    });
    assert_eq!(with_role(&mut s, "Navigation").len(), 1);
    let groups: Vec<String> = with_role(&mut s, "Group").into_iter().filter_map(|h| h.label).collect();
    for g in ["This laptop", "Cloud sandboxes", "build", "staging-db, offline"] {
        assert!(groups.contains(&g.to_owned()), "{groups:?}");
    }
    assert!(shows(&s, "1 need you"));
    assert!(shows(&s, "Needs you"), "a waiting agent says so in words");
    assert!(shows(&s, "No agents here."), "the offline place has no agents");
    assert!(has(&s, "agents-window-reconnect"));
    assert_eq!(
        current(&mut s).as_deref(),
        Some("Fix the retry test, Ready to review, agent/retry")
    );
    click(&mut s, "agents-window-agent");
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(
        current(&mut s).as_deref(),
        Some("Add a batch column, Needs you, agent/batch")
    );
    assert!(has(&s, "agents-window-approval"), "the pane follows the current agent");
    press(&mut s, NamedKey::End);
    assert_eq!(
        current(&mut s).as_deref(),
        Some("Profile settlement, Failed, agent/profile")
    );
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(
        current(&mut s).as_deref(),
        Some("Fix the retry test, Ready to review, agent/retry"),
        "it wraps"
    );
    press(&mut s, NamedKey::ArrowUp);
    press(&mut s, NamedKey::Home);
    assert_eq!(
        current(&mut s).as_deref(),
        Some("Fix the retry test, Ready to review, agent/retry")
    );
    assert_eq!(
        heard_value.get(),
        6,
        "the click and each of the five moves are heard once"
    );
    let focused = s.read(gui::focus::focused);
    assert!(focused.is_some(), "focus moved with the current agent");
}

#[test]
fn agents_window_tabs_move_with_left_and_right_and_the_grid_title_opens_a_tab() {
    let view = Signal::new(AgentsView::Tabs);
    let mut s = mount_sized(1_100, 700, move || {
        agents_window(AgentsWindowProps::new(fleet(), spots())).view(view)
    });
    assert_eq!(with_role(&mut s, "Tab").len(), 4);
    assert_eq!(
        selected_tabs(&mut s),
        vec!["Fix the retry test, Ready to review".to_owned()]
    );
    click(&mut s, "agents-window-tab");
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(selected_tabs(&mut s), vec!["Add a batch column, Needs you".to_owned()]);
    press(&mut s, NamedKey::ArrowLeft);
    press(&mut s, NamedKey::ArrowLeft);
    assert_eq!(
        selected_tabs(&mut s),
        vec!["Profile settlement, Failed".to_owned()],
        "Left wraps to the last"
    );
    assert_eq!(
        count(&s, "agents-window-error"),
        1,
        "the failed agent's pane shows its failure"
    );
    assert_eq!(count(&s, "agents-window-pane"), 1);
    click(&mut s, "agents-window-view-grid");
    assert_eq!(view.get_untracked(), AgentsView::Grid);
    assert!(shows(&s, "4 agents"));
    assert_eq!(count(&s, "agents-window-pane"), 4);
    assert_eq!(with_role(&mut s, "Tab").len(), 0);
    let pressed: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|b| b.label)
        .filter(|l| l.starts_with("Open "))
        .collect();
    assert_eq!(pressed.len(), 4, "{pressed:?}");
    click(&mut s, "agents-window-pane-title");
    assert_eq!(
        view.get_untracked(),
        AgentsView::Tabs,
        "a pane's title opens it as a tab"
    );
    assert_eq!(
        selected_tabs(&mut s),
        vec!["Fix the retry test, Ready to review".to_owned()]
    );
}

#[test]
fn agents_window_reports_an_approval_once_per_request_and_again_for_a_new_request() {
    let approvals: Rc<Cell<u32>> = Rc::default();
    let denials: Rc<Cell<u32>> = Rc::default();
    let (a, d) = (approvals.clone(), denials.clone());
    let command = Signal::new("pnpm db:migrate".to_owned());
    let mut s = mount_sized(1_100, 700, move || {
        let (a, d) = (a.clone(), d.clone());
        agents_window(move || {
            let mut agents = fleet();
            if let Some(b) = agents.get_mut(1) {
                b.request = Some(AgentRequest::new("Run a migration on staging?").command(Some(command.get())));
            }
            AgentsWindowProps::new(agents, spots())
        })
        .default_value("batch")
        .on_approve(move |id| {
            assert_eq!(id, "batch");
            a.set(a.get().saturating_add(1));
        })
        .on_deny(move |_| d.set(d.get().saturating_add(1)))
    });
    assert!(shows(&s, "Run a migration on staging?"));
    assert!(shows(&s, "pnpm db:migrate"));
    click(&mut s, "agents-window-approve");
    click(&mut s, "agents-window-approve");
    click(&mut s, "agents-window-deny");
    assert_eq!((approvals.get(), denials.get()), (1, 0), "one answer per request");
    let answered: Vec<bool> = with_role(&mut s, "Button")
        .into_iter()
        .filter(|b| matches!(b.label.as_deref(), Some("Approve" | "Deny")))
        .map(|b| b.disabled)
        .collect();
    assert_eq!(answered, vec![true, true], "both read unavailable once answered");
    act(&mut s, || command.set("pnpm db:migrate --env staging".to_owned()));
    click(&mut s, "agents-window-deny");
    assert_eq!(
        (approvals.get(), denials.get()),
        (1, 1),
        "a new request can be answered"
    );
}

#[test]
fn agents_window_offers_stop_retry_and_review_by_status_and_reads_handlers_live() {
    let stops: Rc<Cell<u32>> = Rc::default();
    let retries: Rc<Cell<u32>> = Rc::default();
    let reviews: Rc<Cell<u32>> = Rc::default();
    let (st, re, rv) = (stops.clone(), retries.clone(), reviews.clone());
    let active = Signal::new("vitest".to_owned());
    let status = Signal::new(AgentRunState::Running);
    let mut s = mount_sized(1_100, 700, move || {
        let (st, re, rv) = (st.clone(), re.clone(), rv.clone());
        agents_window(move || {
            let mut agents = fleet();
            if let Some(v) = agents.get_mut(2) {
                v.status = status.get();
            }
            AgentsWindowProps::new(agents, spots())
        })
        .value(active)
        .on_stop(move |_| st.set(st.get().saturating_add(1)))
        .on_retry(move |_| re.set(re.get().saturating_add(1)))
        .on_review(move |_| rv.set(rv.get().saturating_add(1)))
    });
    assert!(has(&s, "agents-window-stop"));
    assert!(!has(&s, "agents-window-retry") && !has(&s, "agents-window-review"));
    click(&mut s, "agents-window-stop");
    click(&mut s, "agents-window-stop");
    assert_eq!(stops.get(), 1, "Stop is reported once per run");
    act(&mut s, || status.set(AgentRunState::Stopped));
    assert!(!has(&s, "agents-window-stop"));
    assert!(shows(&s, "Stopped"));
    act(&mut s, || status.set(AgentRunState::Running));
    click(&mut s, "agents-window-stop");
    assert_eq!(stops.get(), 2, "a new run can be stopped again");
    act(&mut s, || active.set("profile".to_owned()));
    assert!(has(&s, "agents-window-retry"));
    assert_eq!(
        text_in(&s, "agents-window-error").as_deref(),
        Some("perf is not allowed on build. Allow it on the host, then retry.")
    );
    assert!(with_role(&mut s, "Alert").len() == 1, "the failure is an alert");
    click(&mut s, "agents-window-retry");
    assert_eq!(retries.get(), 1);
    act(&mut s, || active.set("retry".to_owned()));
    click(&mut s, "agents-window-review");
    click(&mut s, "agents-window-review");
    assert_eq!(reviews.get(), 2, "Review changes opens the review each time");
}

#[test]
fn agents_window_running_clock_ticks_from_its_start_and_activity_streams_in() {
    let lines = Signal::new(1_usize);
    let mut s = mount_sized(1_100, 700, move || {
        agents_window(move || {
            let mut agents = fleet();
            if let Some(v) = agents.get_mut(2) {
                v.activity = (0..lines.get())
                    .map(|i| AgentActivity::new(i.to_string(), ActivityKind::Run, format!("step {i}")))
                    .collect();
            }
            AgentsWindowProps::new(agents, spots())
        })
        .default_value("vitest")
    });
    assert_eq!(text_in(&s, "agents-window-pane-clock").as_deref(), Some("0:00"));
    for _ in 0..3 {
        step(&mut s, 1_000);
    }
    assert_eq!(text_in(&s, "agents-window-pane-clock").as_deref(), Some("0:03"));
    assert_eq!(
        texts(&s).iter().filter(|t| *t == "0:03").count(),
        2,
        "the sidebar and the footer count the same clock"
    );
    assert!(
        texts(&s).iter().any(|t| t.starts_with("+22")),
        "a finished agent shows its diff in the sidebar instead"
    );
    assert_eq!(count(&s, "agents-window-line"), 1);
    act(&mut s, || lines.set(3));
    assert_eq!(count(&s, "agents-window-line"), 3);
    assert_eq!(
        with_role(&mut s, "Log")
            .iter()
            .filter(|h| h.label.as_deref() == Some("Activity"))
            .count(),
        1,
        "the feed is one log named Activity"
    );
    assert!(heard(&mut s).iter().any(|h| h.label.as_deref() == Some("Ran step 2")));
}

#[test]
fn agents_window_shows_no_agents_with_new_agent_and_a_loading_skeleton() {
    let news: Rc<Cell<u32>> = Rc::default();
    let n = news.clone();
    let mut s = mount_sized(1_000, 500, move || {
        agents_window(AgentsWindowProps::new(Vec::new(), spots()))
            .on_new_agent(move || n.set(n.get().saturating_add(1)))
    });
    assert!(shows(&s, "No agents running"));
    assert_eq!(count(&s, "agents-window-group-empty"), 4);
    click(&mut s, "agents-window-empty-new");
    click(&mut s, "agents-window-new");
    assert_eq!(news.get(), 2);
    assert!(!has(&s, "agents-window-tab") && !has(&s, "agents-window-pane"));
    let mut s = mount(|| agents_window(AgentsWindowProps::default().loading(true)));
    assert!(has(&s, "agents-window-skeleton"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Loading agents"))
    );
    assert!(!shows(&s, "No agents running"), "loading is not empty");
}

#[test]
fn agents_window_offline_place_dims_and_offers_reconnect_else_says_offline() {
    let asked: Rc<OnceCell<String>> = Rc::default();
    let got = asked.clone();
    let mut agents = fleet();
    agents.push(WorkspaceAgent::new("fill", "Backfill", AgentRunState::Queued, "db", "agent/fill").elapsed(47));
    let more = agents.clone();
    let mut s = mount_sized(1_100, 700, move || {
        let got = got.clone();
        agents_window(AgentsWindowProps::new(more, spots())).on_reconnect(move |id| {
            got.set(id).unwrap_or_default();
        })
    });
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Reconnect staging-db"))
    );
    click(&mut s, "agents-window-reconnect");
    assert_eq!(asked.get().map(String::as_str), Some("db"));
    assert!(shows(&s, "0:47"));
    let mut s = mount_sized(1_100, 700, move || {
        agents_window(AgentsWindowProps::new(agents, spots()))
    });
    assert!(!has(&s, "agents-window-reconnect"));
    assert!(shows(&s, "Offline"));
    let _ = heard(&mut s);
}

#[test]
fn agents_window_narrow_window_turns_the_sidebar_into_a_menu() {
    let mut s = mount_sized(560, 600, || agents_window(AgentsWindowProps::new(fleet(), spots())));
    act(&mut s, || gui::environment::set_window_size((560.0, 600.0)));
    assert!(!has(&s, "agents-window-sidebar"));
    assert!(has(&s, "agents-window-menu"));
    assert!(
        heard(&mut s)
            .iter()
            .any(|h| h.label.as_deref() == Some("Agents, 1 need you"))
    );
    click(&mut s, "agents-window-menu");
    assert!(has(&s, "agents-window-menu-list"), "every agent stays reachable");
    assert_eq!(count(&s, "agents-window-agent"), 4);
    act(&mut s, || gui::environment::set_window_size((1_100.0, 600.0)));
    assert!(has(&s, "agents-window-sidebar"));
}

#[test]
fn agents_window_render_pane_replaces_the_default_pane_with_the_live_agent() {
    let title = Signal::new("Upgrade vitest".to_owned());
    let mut s = mount_sized(1_100, 700, move || {
        agents_window(move || {
            let mut agents = fleet();
            if let Some(v) = agents.get_mut(2) {
                v.title = title.get();
            }
            AgentsWindowProps::new(agents, spots())
        })
        .default_value("vitest")
        .render_pane(|agent, compact| {
            gui::text_bound(move || format!("{} {compact}", agent.with(|a| a.title.clone())))
                .named("custom-pane")
                .into_element()
        })
    });
    assert!(!has(&s, "agents-window-pane"));
    assert_eq!(text_in(&s, "custom-pane").as_deref(), Some("Upgrade vitest false"));
    act(&mut s, || title.set("Upgrade vitest to 3.2".to_owned()));
    assert_eq!(
        text_in(&s, "custom-pane").as_deref(),
        Some("Upgrade vitest to 3.2 false")
    );
}

// --- review round 2: one test per finding -----------------------------------------------------------------------

fn log_edit() -> NextEdit {
    NextEdit::Edit {
        start_line: 3,
        end_line: 3,
        text: "    log(account_id);".to_owned(),
    }
}

#[test]
fn jumped_edit_does_not_overwrite_a_different_line_after_code_changes() {
    let accepted: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let took = accepted.clone();
    let code = Signal::new(GHOST_CODE.to_owned());
    let mut s = mount_sized(800, 500, move || {
        let took = took.clone();
        next_edit_ghost(move || {
            NextEditGhostProps::new("src/settle.rs", code.get(), Caret::new(2, 4)).suggestion(Some(log_edit()))
        })
        .on_accept(move |c, _| took.borrow_mut().push(c))
    });
    click(&mut s, "next-edit-editor");
    press(&mut s, NamedKey::Tab);
    // A line lands above the target between the jump and the accept: the edit follows its line.
    act(&mut s, || code.set(format!("// header\n{GHOST_CODE}")));
    press(&mut s, NamedKey::Tab);
    let want = format!("// header\n{}", GHOST_CODE.replace("log(user_id)", "log(account_id)"));
    assert_eq!(accepted.borrow().as_slice(), [want]);
    // The target line itself changes: the suggestion is gone, never applied to another line.
    let accepted: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let took = accepted.clone();
    let code = Signal::new(GHOST_CODE.to_owned());
    let mut s = mount_sized(800, 500, move || {
        let took = took.clone();
        next_edit_ghost(move || {
            NextEditGhostProps::new("src/settle.rs", code.get(), Caret::new(2, 4)).suggestion(Some(log_edit()))
        })
        .on_accept(move |c, _| took.borrow_mut().push(c))
    });
    click(&mut s, "next-edit-editor");
    press(&mut s, NamedKey::Tab);
    act(&mut s, || code.set(GHOST_CODE.replace("log(user_id)", "log(other_id)")));
    assert!(!has(&s, "next-edit-hint"), "a target that changed drops the suggestion");
    press(&mut s, NamedKey::Tab);
    assert!(accepted.borrow().is_empty(), "{:?}", accepted.borrow());
}

#[test]
fn repeated_suggestion_after_none_can_be_accepted() {
    let (accepted, n) = counter();
    let next = Signal::new(Some(log_edit()));
    let mut s = mount_sized(800, 500, move || {
        let n = n.clone();
        next_edit_ghost(move || {
            NextEditGhostProps::new("src/settle.rs", GHOST_CODE, Caret::new(2, 4)).suggestion(next.get())
        })
        .on_accept(move |_, _| n.set(n.get().saturating_add(1)))
    });
    click(&mut s, "next-edit-editor");
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    assert_eq!(accepted.get(), 1);
    assert!(!has(&s, "next-edit-hint"));
    act(&mut s, || next.set(None));
    act(&mut s, || next.set(Some(log_edit())));
    assert!(
        has(&s, "next-edit-hint"),
        "the same suggestion offered again is a new offer"
    );
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    assert_eq!(accepted.get(), 2);
}

#[test]
fn canceled_required_check_blocks_merge_even_with_an_approval() {
    for status in [CheckStatus::Cancelled, CheckStatus::Queued, CheckStatus::Running] {
        let (merged, n) = counter();
        let mut s = mount_sized(640, 760, move || {
            let n = n.clone();
            pull_request_card(pr(vec![
                PullRequestCheck::new("ci / lint", status),
                PullRequestCheck::new("ci / test", CheckStatus::Passed),
            ]))
            .on_merge(move || n.set(n.get().saturating_add(1)))
        });
        assert!(has(&s, "pull-request-merge-reason"), "{status:?} says why it waits");
        click(&mut s, "pull-request-merge-button");
        assert_eq!(merged.get(), 0, "{status:?} is not a pass");
    }
    assert_eq!(
        merge_gate(&pr(vec![PullRequestCheck::new("ci / lint", CheckStatus::Cancelled)])),
        Err("A required check did not pass. Run it again, then merge.".to_owned())
    );
    assert_eq!(
        merge_gate(&pr(vec![PullRequestCheck::new("ci / lint", CheckStatus::Skipped)])),
        Ok(())
    );
}

#[test]
fn merge_clicks_before_provider_acknowledgment_report_once() {
    let (merged, n) = counter();
    let (mut s, merging) = rig(640, 760, false, move |v| {
        let n = n.clone();
        pull_request_card(move || pr(passing()).merging(v.get())).on_merge(move || n.set(n.get().saturating_add(1)))
    });
    click(&mut s, "pull-request-merge-button");
    click(&mut s, "pull-request-merge-button");
    assert_eq!(merged.get(), 1, "a second press before the answer is the same merge");
    // The provider answers (merging, then back: the merge failed); a new press is a new merge.
    act(&mut s, || merging.set(true));
    act(&mut s, || merging.set(false));
    click(&mut s, "pull-request-merge-button");
    assert_eq!(merged.get(), 2);
    // The class across the batch: Redeploy reports once per failure.
    let (retried, n) = counter();
    let (mut s, status) = rig(640, 200, DeployState::Failed, move |v| {
        let n = n.clone();
        deploy_status_inline(move || deploy(v.get())).on_retry(move || n.set(n.get().saturating_add(1)))
    });
    click(&mut s, "deploy-inline-retry");
    click(&mut s, "deploy-inline-retry");
    assert_eq!(retried.get(), 1);
    act(&mut s, || status.set(DeployState::Building));
    act(&mut s, || status.set(DeployState::Failed));
    click(&mut s, "deploy-inline-retry");
    assert_eq!(retried.get(), 2);
}

#[test]
fn enter_with_no_repository_keeps_draft_until_repository_arrives() {
    let (got, hear) = sent_tasks();
    let (mut s, repos) = rig(800, 500, Vec::<TaskRepo>::new(), move |v| {
        task_composer(move || {
            TaskComposerProps::new(
                v.get(),
                vec![EnvironmentOption::new("cloud", EnvironmentKind::Cloud, "Cloud sandbox")],
            )
        })
        .on_submit(hear.clone())
    });
    click(&mut s, "prompt-input-textarea");
    type_text(&mut s, "fix it");
    press(&mut s, NamedKey::Enter);
    assert!(got.borrow().is_empty(), "no repository, no task");
    act(&mut s, || {
        repos.set(vec![TaskRepo::new("ledger", "acme/ledger", vec!["main".to_owned()])]);
    });
    click(&mut s, "prompt-input-textarea");
    press(&mut s, NamedKey::Enter);
    let texts: Vec<String> = got.borrow().iter().map(|t| t.text.clone()).collect();
    assert_eq!(texts, ["fix it"], "the draft waited for the repository");
}

#[test]
fn accepting_a_hunk_preserves_crlf_line_endings_on_save() {
    // Mixed endings: every line that does not change comes back byte for byte.
    const OLD: &str = "a\r\nb\r\nc\nd\r\n";
    const NEW: &str = "a\r\nB\r\nc\nd\r\n";
    let saved: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let into = saved.clone();
    let mut s = mount_sized(720, 640, move || {
        inline_hunk_review(InlineHunkReviewProps::new("f.ts", OLD, NEW)).on_save(move |t| into.borrow_mut().push(t))
    });
    click(&mut s, "inline-hunk-review-change");
    letter(&mut s, 'y');
    click(&mut s, "inline-hunk-review-save");
    assert_eq!(saved.borrow().as_slice(), [NEW]);
    let f = diff_text(OLD, NEW, "f.ts", 3);
    assert_eq!(
        apply_hunks(&f, &HunkDecisions::new(), None),
        OLD,
        "rejected keeps the old bytes"
    );
    let all: HunkDecisions = f.hunks.iter().map(|h| (h.id.clone(), HunkDecision::Accepted)).collect();
    assert_eq!(apply_hunks(&f, &all, None), NEW);
    // A last line without its ending stays without it.
    let f = diff_text("a\r\nb", "a\r\nB", "f.ts", 3);
    let all: HunkDecisions = f.hunks.iter().map(|h| (h.id.clone(), HunkDecision::Accepted)).collect();
    assert_eq!(apply_hunks(&f, &all, None), "a\r\nB");
}

#[test]
fn cli_plays_script_supplied_after_mount() {
    let (mut s, script) = rig(900, 700, Vec::<CliStep>::new(), |v| {
        cli_agent_replica(move || {
            CliAgentReplicaProps::default()
                .lines(vec![CliLine::new("p", CliLineKind::Prompt("go".to_owned()))])
                .script(v.get())
        })
    });
    assert!(!has(&s, "cli-agent-pause"), "no script, no controls");
    act(&mut s, || {
        script.set(vec![CliStep::line(
            500,
            CliLine::new("x", CliLineKind::Text("Fixed.".to_owned())),
        )]);
    });
    assert!(has(&s, "cli-agent-pause"), "the controls follow the script");
    step(&mut s, 600);
    assert!(shows(&s, "Fixed."), "{:?}", texts(&s));
    assert!(has(&s, "cli-agent-replay"), "played to the end");
    // It grows: the player goes on with the new step.
    act(&mut s, || {
        script.update(|v| {
            v.push(CliStep::line(
                500,
                CliLine::new("y", CliLineKind::Text("Done.".to_owned())),
            ))
        });
    });
    step(&mut s, 600);
    assert!(shows(&s, "Done."), "{:?}", texts(&s));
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
    assert_eq!(played, 34);
}
