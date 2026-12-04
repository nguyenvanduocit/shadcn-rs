//! File tree: an agent adds, edits and deletes files (a new file flashes once); letter and dot markers with
//! churn; a 2,400-file repository drawn a window at a time; and the loading and empty trees.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, NamedKey, Scenario, ScenarioError, Signal, div};

use crate::code::{FileStatus, FileTreeNode as N, FileTreeProps, TreeMarkers, file_tree};
use crate::gallery::{click_named, example, page_frame};

/// The repository the demos show, with `extra` added under `src/lib` once the agent writes it.
#[must_use]
pub fn repo(extra: bool) -> Vec<N> {
    let mut lib = vec![
        N::file("runs.ts")
            .status(Some(FileStatus::Modified))
            .churn(Some((24, 9))),
        N::file("legacy-runs-cache.ts")
            .status(Some(FileStatus::Deleted))
            .churn(Some((0, 12))),
        N::file("db.ts"),
    ];
    if extra {
        lib.push(N::file("retry.ts").status(Some(FileStatus::Added)).churn(Some((48, 0))));
    }
    vec![
        N::folder(
            "src",
            vec![
                N::folder(
                    "app",
                    vec![N::folder(
                        "runs",
                        vec![
                            N::file("page.tsx")
                                .status(Some(FileStatus::Modified))
                                .churn(Some((4, 2))),
                            N::file("load-more.tsx")
                                .status(Some(FileStatus::Added))
                                .churn(Some((36, 0))),
                            N::file("run-row.tsx")
                                .status(Some(FileStatus::Renamed))
                                .churn(Some((1, 0))),
                        ],
                    )],
                ),
                N::folder("lib", lib),
                N::folder("components", vec![N::file("button.tsx"), N::file("table.tsx")]),
            ],
        ),
        N::folder("tests", vec![N::file("runs.test.ts")]),
        N::file("package.json"),
        N::file("README.md"),
    ]
}

/// A large repository: `folders` folders of `files` files.
#[must_use]
pub fn large(folders: usize, files: usize) -> Vec<N> {
    (0..folders)
        .map(|f| {
            N::folder(
                format!("pkg-{f:02}"),
                (0..files).map(|i| N::file(format!("module-{i:03}.ts"))).collect(),
            )
        })
        .collect()
}

fn open() -> Vec<String> {
    ["src", "src/app", "src/app/runs", "src/lib"]
        .map(str::to_owned)
        .to_vec()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let extra = Signal::new(false);
        let _ = gui::clock::after(Duration::from_millis(1200), move || extra.set(true));
        let demo = file_tree(move || FileTreeProps::new(repo(extra.get()))).default_expanded(open());
        let markers = div()
            .display(Display::Flex)
            .gap(24.0)
            .child(
                div()
                    .width(280.0)
                    .child(file_tree(FileTreeProps::new(repo(true))).default_expanded(open())),
            )
            .child(
                div().width(280.0).child(
                    file_tree(
                        FileTreeProps::new(repo(true))
                            .markers(TreeMarkers::Dot)
                            .show_churn(false),
                    )
                    .default_expanded(open()),
                ),
            );
        let big = file_tree(FileTreeProps::new(large(40, 60)).max_height(Some(360.0)))
            .default_expanded_all()
            .on_open(|_| {});
        let states = div()
            .display(Display::Flex)
            .gap(24.0)
            .child(
                div()
                    .width(260.0)
                    .child(file_tree(FileTreeProps::default().loading(true))),
            )
            .child(div().width(260.0).child(file_tree(
                FileTreeProps::default().empty_text("No files changed yet".to_owned()),
            )));
        page_frame(
            "File tree",
            "The files an agent touched, as a keyboard tree with change markers, churn and windowing.",
            [
                example("Agent changes", div().width(320.0).child(demo)),
                example("Markers", markers),
                example("Large repository", div().width(360.0).child(big)),
                example("Loading and empty", states),
            ],
        )
    })
    .into_element()
}

/// Wait for the new file, then walk the tree by key.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(1300));
    s.settle()?;
    s.frame("new file")?;
    click_named(s, "file-tree-row")?;
    s.press(NamedKey::ArrowDown, gui::Modifiers::default());
    s.press(NamedKey::ArrowLeft, gui::Modifiers::default());
    s.settle()?;
    s.frame("stepped out")?;
    Ok(())
}
