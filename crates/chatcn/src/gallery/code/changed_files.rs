//! Changed files: six files of a pagination change, one reviewed; selecting one names it below. Then the
//! skeleton, the empty list and a long path.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, NamedKey, Scenario, ScenarioError, Signal, div, text_bound};

use crate::code::{ChangedFile, ChangedFilesProps, ChangedFilesVariant, FileStatus, changed_files};
use crate::gallery::code::samples::changed;
use crate::gallery::{click_named, example, page_frame};
use crate::theme::use_chatcn;

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let selected = Signal::new("src/lib/runs.ts".to_owned());
        let list = changed_files(
            ChangedFilesProps::new(changed())
                .variant(ChangedFilesVariant::Card)
                .reviewed(vec!["src/app/runs/run-row.tsx".to_owned()]),
        )
        .value(selected);
        let demo = div()
            .width(384.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .child(list)
            .child(
                text_bound(move || format!("Selected: {}", selected.get()))
                    .named("changed-files-demo-selected")
                    .font_family(move || c.mono())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
            );
        let states = div()
            .display(Display::Flex)
            .gap(24.0)
            .align_items(Align::Start)
            .child(
                div().width(300.0).child(changed_files(
                    ChangedFilesProps::default()
                        .loading(true)
                        .variant(ChangedFilesVariant::Card),
                )),
            )
            .child(div().width(300.0).child(changed_files(
                ChangedFilesProps::default().variant(ChangedFilesVariant::Card),
            )))
            .child(
                div().width(300.0).child(changed_files(
                    ChangedFilesProps::new(vec![ChangedFile::new(
                        "packages/billing/src/integrations/stripe/webhooks/handlers/invoice-payment-failed.ts",
                        FileStatus::Modified,
                        1_284,
                        976,
                    )])
                    .variant(ChangedFilesVariant::Card),
                )),
            );
        page_frame(
            "Changed files",
            "The files an agent changed, with status letters, counts and a five-cell bar.",
            [example("Changed files", demo), example("States", states)],
        )
    })
    .into_element()
}

/// Select by click, then move by key.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "changed-files-row")?;
    s.press(NamedKey::ArrowDown, gui::Modifiers::default());
    s.settle()?;
    s.frame("second selected")?;
    Ok(())
}
