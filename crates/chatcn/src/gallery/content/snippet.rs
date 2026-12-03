//! Snippet: one command, and install commands under package-manager tabs that share their choice.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, div};

use crate::content::{SnippetChoices, SnippetProps, package_manager_tabs, snippet};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let _choices = SnippetChoices::provide();
        let one = snippet(SnippetProps::default().code("npx chatcn@latest init".to_owned()));
        let tabs = |package: &str| {
            snippet(
                SnippetProps::default()
                    .tabs(package_manager_tabs(package))
                    .storage_key(Some("package-manager".to_owned())),
            )
        };
        let shared = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(tabs("chatcn"))
            .child(tabs("@chatcn/markdown"));
        page_frame(
            "Snippet",
            "A command to copy; the prompt is not copied. Tabs with the same key keep the same package manager.",
            [
                example("Command", div().width(480.0).child(one)),
                example("Package managers", div().width(480.0).child(shared)),
            ],
        )
    })
    .into_element()
}
