//! Diff viewer: the pagination change for review beside its files, decisions kept per file; the split view; a
//! patch streaming in; the gray tone; then the states (large diff guard, deleted file, waiting, no changes,
//! binary, wrapped lines).

use std::collections::BTreeMap;
use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{
    ChangedFilesProps, DiffFile, DiffTone, DiffView, DiffViewerProps, DiffViewerVariant, FileStatus, HunkDecisions,
    changed_files, diff_text, diff_viewer,
};
use crate::gallery::code::samples::{PATCH, RUNS_AFTER, RUNS_BEFORE, changed, runs_file};
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let selected = Signal::new("src/lib/runs.ts".to_owned());
        let decisions: Signal<BTreeMap<String, HunkDecisions>> = Signal::new(BTreeMap::new());
        let files = Signal::new(vec![runs_file()]);
        let file_of = move |path: &str| -> DiffFile {
            files.with(|f| f.iter().find(|f| f.path == path).cloned()).unwrap_or_else(|| {
                // The other files show as a small stand-in diff of their own.
                diff_text("export {}\n", "export { load }\n", path, 3)
            })
        };
        let current = move || {
            let p = selected.get();
            decisions.with(|d| d.get(&p).cloned().unwrap_or_default())
        };
        let store = move |d: HunkDecisions| {
            let p = selected.get_untracked();
            decisions.update(|all| {
                all.insert(p, d);
            });
        };
        let reviewed = move || {
            decisions.with(|d| {
                d.iter()
                    .filter(|(p, dec)| file_of(p).reviewed(dec))
                    .map(|(p, _)| p.clone())
                    .collect::<Vec<_>>()
            })
        };
        let demo = div()
            .display(Display::Flex)
            .gap(16.0)
            .align_items(Align::Start)
            .child(
                div()
                    .width(300.0)
                    .flex_shrink(0.0)
                    .child(changed_files(move || ChangedFilesProps::new(changed()).reviewed(reviewed())).value(selected)),
            )
            .child(
                div().flex_grow(1.0).min_width(0.0).child(
                    diff_viewer(move || DiffViewerProps::of(file_of(&selected.get())).review(true))
                        .decisions(current)
                        .on_decisions_change(store),
                ),
            );
        let split = diff_viewer(DiffViewerProps::of(runs_file()).view_toggle(true)).default_view(DiffView::Split);
        let shown = Signal::new(0_usize);
        tick(Duration::from_millis(40), move || {
            let n = shown.get_untracked();
            if n >= PATCH.len() {
                return false;
            }
            let mut next = n.saturating_add(24).min(PATCH.len());
            while !PATCH.is_char_boundary(next) {
                next = next.saturating_add(1);
            }
            shown.set(next);
            true
        });
        let streaming = diff_viewer(move || {
            let n = shown.get();
            DiffViewerProps::of_patch(PATCH.get(..n).unwrap_or_default()).streaming(n < PATCH.len())
        });
        let mono = diff_viewer(DiffViewerProps::of_texts("src/lib/runs.ts", RUNS_BEFORE, RUNS_AFTER).tone(DiffTone::Mono));
        let big_old: String = (0..1_400).map(|i| format!("row {i}\n")).collect();
        let big_new: String = (0..1_400_u32).map(|i| format!("row {}\n", i.saturating_mul(3))).collect();
        let deleted = DiffFile::default()
            .path("src/lib/legacy-runs-cache.ts".to_owned())
            .status(FileStatus::Deleted)
            .hunks(diff_text("const cache = new Map()\nexport const runsCache = cache\n", "", "", 3).hunks);
        let long = "const message = \"This line is long on purpose so that it wraps inside the unified view instead of scrolling sideways, which is what wrap does.\"\n";
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(diff_viewer(DiffViewerProps::of_texts("src/generated/rows.ts", big_old, big_new)))
            .child(diff_viewer(DiffViewerProps::of(deleted)))
            .child(diff_viewer(
                DiffViewerProps::of_patch(String::new())
                    .path(Some("src/app/runs/page.tsx".to_owned()))
                    .streaming(true),
            ))
            .child(diff_viewer(DiffViewerProps::of_texts("README.md", "same\n", "same\n")))
            .child(diff_viewer(DiffViewerProps::of(
                DiffFile::default().path("public/logo.png".to_owned()).binary(true),
            )))
            .child(diff_viewer(
                DiffViewerProps::of_texts("src/copy.ts", "const message = \"short\"\n", long)
                    .wrap(true)
                    .variant(DiffViewerVariant::Card),
            ));
        page_frame(
            "Diff viewer",
            "Review an agent's change: unified or split, word highlights, folded unchanged lines and per-hunk review.",
            [
                example("Review an agent change", demo),
                example("Split view", split),
                example("Streaming patch", streaming),
                example("Gray tone", mono),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Accept a hunk, then reject the next by key, then show the split view.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "diff-viewer-accept")?;
    s.frame("first accepted")?;
    s.shortcut('r', gui::Modifiers::default());
    s.settle()?;
    s.frame("second rejected")?;
    s.wait(Duration::from_secs(2));
    s.settle()?;
    s.frame("stream done")?;
    Ok(())
}
