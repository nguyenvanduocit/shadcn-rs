//! MODAL-ROOT-FLOW (cove: chatcn markdown +12 px). A markdown message holds a controlled link-confirm dialog with no
//! trigger. Radix `Dialog.Root` renders no box, so the dialog takes no place in the message's `gap(12)` column: one
//! paragraph gives a markdown box as tall as the paragraph, 24 px at the compact density.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]

use crate::support;

use chatcn::content::{MarkdownProps, markdown};
use gui::prelude::*;
use support::*;

fn height(s: &gui::Scenario, name: &str) -> f32 {
    s.last()
        .walk()
        .find(|n| n.name == Some(name))
        .expect("mounted")
        .bounds(gui::inspect::OUTSIDE)
        .height
}

#[test]
fn one_paragraph_gives_a_24_px_markdown_box() {
    let s = mount_sized(640, 480, || {
        gui::div()
            .width(506.0)
            .child(markdown(MarkdownProps::default().text("One short paragraph.")))
    });
    assert_eq!(count(&s, "markdown-paragraph"), 1);
    let paragraph = height(&s, "markdown-paragraph");
    assert!((paragraph - 24.0).abs() < 0.01, "paragraph is {paragraph}");
    let whole = height(&s, "markdown");
    assert!((whole - paragraph).abs() < 0.01, "markdown is {whole}, paragraph {paragraph}");
    let dialog = height(&s, "dialog");
    assert!(dialog.abs() < 0.01, "the closed confirm dialog is {dialog} tall");
}
