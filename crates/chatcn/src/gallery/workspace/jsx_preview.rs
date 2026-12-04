//! JSX preview: a deploy card written by a model, rendered as it streams; a fallback; what is dropped.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, clock, div, text_bound};
use serde_json::json;

use super::{labelled, stack};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;
use crate::workspace::jsx_preview;

/// The deploy card.
pub const DEPLOY: &str = "<section className=\"w-72 rounded-chatcn-lg bg-chatcn-card p-4 shadow-chatcn-sm\">
  <p className=\"chatcn-text-12 text-chatcn-fg-subtle\">Deploy to production</p>
  <h3 className=\"mt-1 chatcn-text-16 font-medium text-chatcn-fg\">relay-web@4f2a91c</h3>
  <ul className=\"mt-3 flex flex-col gap-1.5\">
    {checks.map((check) => (
      <li className=\"flex items-center justify-between chatcn-text-13\">
        <span className=\"text-chatcn-fg-muted\">{check.name}</span>
        <span className=\"tabular-nums text-chatcn-fg\">{check.time}</span>
      </li>
    ))}
  </ul>
  <Button className=\"mt-4 w-full\">Promote to production</Button>
</section>";

const BROKEN: &str = "<div className=\"p-4\">\n  <ul>\n    <li>Build passed\n  </ul>\n</div>";

const HOSTILE: &str = "<div className=\"flex flex-col gap-2\">
  <p>Text stays.</p>
  <script>steal(document.cookie)</script>
  <iframe src=\"https://evil.example\" />
  <a href=\"javascript:alert(1)\" onClick={pwn}>A link with no address</a>
  <a href=\"https://chatcn.dev\">A safe link</a>
  <img src=\"https://cdn.example/team.png\" alt=\"The team at the offsite\" />
</div>";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let written = Signal::new(String::new());
        let live = Signal::new(true);
        let chars: Vec<char> = DEPLOY.chars().collect();
        for (n, ms) in (12..=chars.len().saturating_add(11))
            .step_by(12)
            .zip((300_u64..).step_by(40))
        {
            let text: String = chars.iter().take(n).collect();
            let last = n >= chars.len();
            let _t = clock::after(Duration::from_millis(ms), move || {
                written.set(text.clone());
                if last {
                    live.set(false);
                }
            });
        }
        let bindings = json!({ "checks": [
            { "name": "Build", "time": "38 s" },
            { "name": "Type check", "time": "12 s" },
            { "name": "Tests", "time": "1 m 04 s" },
        ]});
        let demo = div()
            .display(Display::Grid)
            .grid_columns(vec![gui::Track::Fr(1.0), gui::Track::Fr(1.0)])
            .width(pct(100.0))
            .height(340.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .overflow(Overflow::Hidden)
            .child(
                div()
                    .padding(16.0)
                    .background(move || c.get().bg)
                    .font_family(move || c.mono())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .overflow(Overflow::Hidden)
                    .child(text_bound(move || written.get())),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .background(move || c.get().bg_subtle)
                    .child(
                        jsx_preview(move || written.get())
                            .streaming(move || live.get())
                            .bindings(bindings)
                            .component("Button", move |p| {
                                div()
                                    .height(32.0)
                                    .margin_top(16.0)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .justify_content(Justify::Center)
                                    .radius(move || c.get().radius.md)
                                    .background(move || c.get().primary)
                                    .text_color(move || c.get().primary_fg)
                                    .text_size(13.0)
                                    .font_weight(500)
                                    .children(p.children)
                            }),
                    ),
            );
        let fallback = stack(16.0)
            .width(pct(100.0))
            .child(labelled("A closing tag that does not match", jsx_preview(BROKEN)));
        let safety = stack(12.0).width(pct(100.0)).child(labelled(
            "Scripts, frames, handlers and unsafe links are dropped; text stays",
            jsx_preview(HOSTILE).on_link(|_| {}),
        ));
        page_frame(
            "JSX preview",
            "Renders JSX a model wrote, as it streams, without running it: values from bindings, your own \
             components, and a calm fallback when it does not parse.",
            [
                example("A deploy card", demo),
                example("Fallback", fallback),
                example("Safety", safety),
            ],
        )
    })
    .into_element()
}

/// Half written, finished, the source of the broken one.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.wait(Duration::from_millis(1_200));
    s.frame("streaming")?;
    s.wait(Duration::from_secs(2));
    s.frame("done")?;
    crate::gallery::click_named(s, "jsx-preview-show-source")?;
    s.wait(Duration::from_millis(200));
    s.frame("source")?;
    Ok(())
}
