//! Editor window gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

use gui::text;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            let code = editor_code(
                EditorCodeProps::default()
                    .code("pub fn retry_count() -> u32 {\n    3\n}".into())
                    .language("Rust".into())
                    .cursor(Some(EditorPosition { line: 2, column: 5 }))
                    .suggestion(Some(EditorSuggestion {
                        line: 2,
                        text: "    // Keep retries bounded".into(),
                        hint: Some("Tab to accept".into()),
                    })),
            );
            [example(
                "Code editor",
                editor_window(
                    EditorWindowProps::default()
                        .title("Transport".into())
                        .tabs(vec![EditorTab {
                            id: "retry".into(),
                            path: "src/retry.rs".into(),
                            dirty: true,
                            status: Some(EditorChange::Modified),
                            content: Some(FrameSlot::new(code)),
                        }])
                        .sidebar(Some(FrameSlot::new(text("retry.rs"))))
                        .status_bar(Some(FrameSlot::new(editor_status_bar(
                            EditorStatusBarProps::default()
                                .branch("main".into())
                                .language("Rust".into()),
                        )))),
                ),
            )]
        };
        page_frame("Editor window", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("editor")?;
    Ok(())
}
