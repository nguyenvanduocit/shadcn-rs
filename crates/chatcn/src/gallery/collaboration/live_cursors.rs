//! Live cursors gallery.

use super::{agent, person};
use crate::collaboration::{CursorPosition, CursorSelection, LiveCursor, LiveCursorsProps, live_cursors};
use crate::gallery::{example, page_frame};
use gui::div;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the examples.
pub fn render() -> Element {
    gui::prelude::IntoElement::into_element(gui::component::once::component(|| {
        let examples = {
            let c = crate::use_chatcn();
            let sheet = div()
                .height(190.0)
                .padding(14.0)
                .background(move || c.get().inset)
                .child(gui::text("Order 4471 · $84.20 · Duplicate"));
            let props = LiveCursorsProps::default().cursors(vec![
                LiveCursor {
                    member: person(),
                    position: CursorPosition { x: 0.58, y: 0.25 },
                    message: Some("Confirm the reference".into()),
                    ..LiveCursor::default()
                },
                LiveCursor {
                    member: agent(),
                    position: CursorPosition { x: 0.12, y: 0.65 },
                    activity: Some("checking settlement".into()),
                    selection: Some(CursorSelection {
                        x: 0.04,
                        y: 0.48,
                        width: 0.9,
                        height: 0.13,
                    }),
                    ..LiveCursor::default()
                },
            ]);
            [
                example("Shared refund sheet", live_cursors(props.clone(), sheet.clone())),
                example("Pointers only", live_cursors(props.show_labels(false), sheet)),
            ]
        };
        page_frame("Live cursors", "", examples)
    }))
}

/// Drive the gallery preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.frame("selection")?;
    Ok(())
}
