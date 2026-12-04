//! Resizable: a file tree, an editor and a terminal, and a sidebar that collapses.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Axis, Div, Element, Scenario, ScenarioError, Signal, div, text};

use super::{labelled, stack};
use crate::gallery::{example, page_frame};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::workspace::{ResizablePanelHandle, Size, resizable_group, resizable_handle, resizable_panel};

const PAGE: &str = "import { RecentRuns } from \"@/components/recent-runs\"
import { getRuns } from \"@/lib/runs\"

export default async function Page() {
  const runs = await getRuns({ limit: 20 })
  return (
    <main className=\"mx-auto max-w-3xl p-6\">
      <h1 className=\"text-xl font-semibold\">Runs</h1>
      <RecentRuns runs={runs} />
    </main>
  )
}";

const TERMINAL: &str = "$ pnpm test --filter web
 \u{2713} src/app/page.test.tsx (3 tests) 412ms
 \u{2713} src/components/recent-runs.test.tsx (5 tests) 188ms

 Test Files  2 passed (2)
      Tests  8 passed (8)";

const FILES: [(&str, bool); 8] = [
    ("app", true),
    ("page.tsx", false),
    ("layout.tsx", false),
    ("components", true),
    ("recent-runs.tsx", false),
    ("usage-meter.tsx", false),
    ("lib", true),
    ("runs.ts", false),
];

/// A pane's caption.
fn caption(c: ChatcnHandle, words: &'static str) -> Div {
    div()
        .text_size(11.0)
        .font_weight(500)
        .text_color(move || c.get().fg_subtle)
        .child(text(words))
}

fn files(c: ChatcnHandle) -> Div {
    let mut list = stack(2.0).padding(10.0).child(caption(c, "Files").margin_bottom(6.0));
    for (name, folder) in FILES {
        let current = name == "page.tsx";
        list = list.child(
            div()
                .height(26.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .padding_left(if folder { 6.0 } else { 26.0 })
                .radius(move || c.get().radius.sm)
                .text_size(12.5)
                .text_color(move || if current { c.get().fg } else { c.get().fg_muted })
                .background(move || current.then(|| c.get().fill))
                .child(text(name)),
        );
    }
    list.height(pct(100.0)).min_width(0.0).overflow(Overflow::Hidden)
}

fn code(c: ChatcnHandle, title: &'static str, body: &'static str, muted: bool) -> Div {
    stack(10.0)
        .padding(14.0)
        .height(pct(100.0))
        .min_width(0.0)
        .overflow(Overflow::Hidden)
        .background(move || if muted { c.get().bg_subtle } else { c.get().bg })
        .child(caption(c, title))
        .child(
            div()
                .font_family(move || c.mono())
                .text_size(12.5)
                .text_color(move || if muted { c.get().fg_muted } else { c.get().fg })
                .nowrap(true)
                .child(text(body)),
        )
}

fn frame(c: ChatcnHandle, body: impl IntoElement) -> Div {
    div()
        .width(pct(100.0))
        .height(360.0)
        .radius(move || c.get().radius.xl)
        .border(1.0)
        .border_color(move || c.get().border)
        .overflow(Overflow::Hidden)
        .child(body)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let demo = frame(
            c,
            resizable_group()
                .panel(
                    resizable_panel(move || files(c))
                        .id("files")
                        .default_size(26.0)
                        .min_size(Size::Px(160.0))
                        .max_size(40.0),
                )
                .handle(resizable_handle().with_grip(true))
                .panel(resizable_panel(editor_panel).id("editor").min_size(40.0)),
        );
        let sidebar = ResizablePanelHandle::new();
        let collapsed = Signal::new(false);
        let collapsible = frame(
            c,
            resizable_group()
                .panel(
                    resizable_panel(move || files(c))
                        .default_size(28.0)
                        .min_size(18.0)
                        .collapsible(true)
                        .collapsed_size(0.0)
                        .handle(sidebar)
                        .on_collapsed_change(move |on| collapsed.set(on)),
                )
                .handle(resizable_handle())
                .panel(resizable_panel(move || code(c, "page.tsx", PAGE, false))),
        );
        let toggle = div()
            .named("resizable-toggle")
            .role(gui::Role::Button)
            .focusable()
            .padding_x(10.0)
            .height(28.0)
            .display(Display::Flex)
            .align_items(Align::Center)
            .radius(move || c.get().radius.md)
            .border(1.0)
            .border_color(move || c.get().border)
            .text_size(12.0)
            .cursor(Cursor::Pointer)
            .on_click(move |_| {
                if sidebar.is_collapsed() {
                    sidebar.expand();
                } else {
                    sidebar.collapse();
                }
            })
            .child(gui::text_bound(move || {
                if collapsed.get() {
                    "Show files".to_owned()
                } else {
                    "Hide files".to_owned()
                }
            }));
        page_frame(
            "Resizable",
            "Panels split by handles you drag or move with the arrow keys; a panel can have limits, collapse, and \
             keep its size across sessions.",
            [
                example("A file tree, an editor and a terminal", demo),
                example(
                    "Collapsible",
                    stack(10.0)
                        .width(pct(100.0))
                        .child(labelled(
                            "Enter on the handle, or the button, folds the files away",
                            toggle,
                        ))
                        .child(collapsible),
                ),
            ],
        )
    })
    .into_element()
}

/// The editor and its terminal, split the other way.
fn editor_panel() -> impl IntoElement {
    let c = use_chatcn();
    resizable_group()
        .direction(Axis::Vertical)
        .panel(
            resizable_panel(move || code(c, "page.tsx", PAGE, false))
                .default_size(62.0)
                .min_size(25.0),
        )
        .handle(resizable_handle())
        .panel(
            resizable_panel(move || code(c, "Terminal", TERMINAL, true))
                .default_size(38.0)
                .min_size(15.0),
        )
}

/// The page, then the files narrowed from the keyboard, then folded away.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(Duration::from_millis(300));
    s.frame("demo")?;
    crate::gallery::click_named(s, "resizable-toggle")?;
    s.wait(Duration::from_millis(400));
    s.frame("collapsed")?;
    Ok(())
}
