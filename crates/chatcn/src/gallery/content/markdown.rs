//! Markdown: a full answer (headings, lists with tasks, a code block, a table, math and a quote) streaming in,
//! and the same answer at rest.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::content::{MarkdownProps, markdown};
use crate::gallery::content::streaming_text::text_of;
use crate::gallery::{example, page_frame};
use crate::stream::{ChatcnStream, script as run_of};

/// The answer every demo shows.
pub const ANSWER: &str = "## Why the deploy failed\n\n\
The build ran out of memory while bundling the **dashboard**; raising `NODE_OPTIONS` fixed it. \
See [the build log](https://ci.example.com/runs/4182) for the full trace.\n\n\
- [x] Reproduce the out-of-memory error\n\
- [x] Raise the heap to 4 GB\n\
- [ ] Split the dashboard bundle\n  - move charts to a lazy chunk\n\n\
```ts title=\"vite.config.ts\" {3}\nexport default defineConfig({\n  build: {\n    chunkSizeWarningLimit: 1500,\n  },\n});\n```\n\n\
| Step | Before | After |\n|:-----|-------:|------:|\n| Bundle | 6m 40s | 3m 12s |\n| Peak memory | 3.9 GB | 2.1 GB |\n\n\
The heap grows with the module graph, roughly $$ m \\approx 1.4\\,n $$\n\n\
> The next deploy picked up the change and passed.";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(
            run_of()
                .wait(Duration::from_millis(300))
                .assistant()
                .text(ANSWER)
                .build(),
        );
        let (text, streaming) = text_of(stream);
        let live = div()
            .width(620.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(markdown(MarkdownProps::default().text(text).streaming(streaming)))
            .child(
                div().child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("markdown-replay")
                        .child("Replay")
                        .on_click(move |_| stream.start()),
                ),
            );
        let still = div()
            .width(620.0)
            .child(markdown(MarkdownProps::default().text(ANSWER.to_owned())));
        page_frame(
            "Markdown",
            "An answer as blocks that hold their place while it streams: a token changes the last block alone.",
            [example("Streaming", live), example("At rest", still)],
        )
    })
    .into_element()
}

/// Mid-stream and done.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("default")?;
    s.wait(Duration::from_millis(1_200));
    s.frame("streaming")?;
    s.wait(Duration::from_millis(6_000));
    s.frame("done")?;
    Ok(())
}
