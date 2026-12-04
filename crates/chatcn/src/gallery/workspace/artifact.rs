//! Artifact: a usage meter written into a card that opens the panel beside the conversation, and every state.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, clock, div, text};

use super::{labelled, stack};
use crate::gallery::{example, page_frame};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::workspace::{
    ArtifactKind, ArtifactSource, ArtifactStatus, ArtifactVersion, artifact, artifact_layout, artifact_panel,
    jsx_preview,
};

/// The usage meter the demo writes.
pub const METER: &str = "export function UsageMeter({ used, limit }) {
  const share = Math.round((used / limit) * 100);
  return (
    <section className=\"rounded-chatcn-lg border bg-chatcn-card p-4 flex flex-col gap-3\">
      <div className=\"flex items-center justify-between\">
        <p className=\"chatcn-text-13 font-medium\">Agent runs</p>
        <p className=\"chatcn-text-12 text-chatcn-fg-muted\">84%</p>
      </div>
      <p className=\"chatcn-text-20 font-semibold\">8,420 <span className=\"chatcn-text-12 text-chatcn-fg-muted\">/ 10,000</span></p>
      <div className=\"h-1.5 rounded-full bg-chatcn-fill\">
        <div className=\"h-1.5 rounded-full bg-chatcn-fg\" style={{ width: 230 }} />
      </div>
      <p className=\"chatcn-text-12 rounded-chatcn-md p-3 bg-chatcn-bg-subtle\">
        Warning: you have used 84% of your monthly runs.
      </p>
    </section>
  );
}";

/// A component's preview: its JSX rendered by the JSX preview as it is written.
pub(crate) fn preview(src: ArtifactSource) -> Div {
    let ArtifactSource { content, streaming, .. } = src;
    div()
        .padding(20.0)
        .child(jsx_preview(move || crate::read(&content)).streaming(move || crate::read(&streaming)))
}

/// A user's bubble.
pub(crate) fn user_bubble(c: ChatcnHandle, words: &'static str) -> Div {
    div().display(Display::Flex).justify_content(Justify::End).child(
        div()
            .max_width(440.0)
            .padding_x(14.0)
            .padding_y(10.0)
            .radius(move || c.get().radius.xl)
            .background(move || c.get().fill)
            .text_size(14.0)
            .child(text(words)),
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let open = Signal::new(true);
        let written = Signal::new(String::new());
        let status = Signal::new(ArtifactStatus::Streaming);
        let lines: Vec<&'static str> = METER.lines().collect();
        let total = lines.len();
        for (n, ms) in (1..=total).zip((400_u64..).step_by(90)) {
            let text = lines.iter().take(n).copied().collect::<Vec<_>>().join("\n");
            let _t = clock::after(Duration::from_millis(ms), move || {
                written.set(text.clone());
                if n == total {
                    status.set(ArtifactStatus::Done);
                }
            });
        }
        let streaming = move || status.get() == ArtifactStatus::Streaming;
        let conversation = move || {
            stack(16.0)
                .padding(24.0)
                .child(user_bubble(
                    c,
                    "Build a usage meter card for the billing page: plan limit, current usage, and a warning once \
                     they pass 80%.",
                ))
                .child(text(
                    "I'll write it as a small React component with a progress bar and a warning state.",
                ))
                .child(
                    artifact("Usage meter")
                        .label("React component")
                        .kind(ArtifactKind::Code)
                        .status(move || status.get())
                        .content(move || written.get())
                        .open(open),
                )
        };
        let panel = move || {
            artifact_panel("Usage meter", move || written.get())
                .label(Some("React component".to_owned()))
                .language("tsx")
                .filename(Some("usage-meter.tsx".to_owned()))
                .streaming(streaming)
                .versions(vec![ArtifactVersion::new("v1").content(Some(METER.to_owned()))])
                .preview(preview)
                .on_close(move || open.set(false))
        };
        let demo = div()
            .width(pct(100.0))
            .height(520.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .overflow(Overflow::Hidden)
            .child(artifact_layout(panel, conversation).open(open));
        let card = |title: &'static str| artifact(title).label("React component").content(METER);
        let states = stack(20.0)
            .width(pct(100.0))
            .child(labelled(
                "Writing",
                card("Usage meter").status(ArtifactStatus::Streaming),
            ))
            .child(labelled("Ready, closed", card("Usage meter").version(Some(2))))
            .child(labelled("Open in the panel", card("Usage meter").default_open(true)))
            .child(labelled(
                "Stopped",
                card("Usage meter")
                    .status(ArtifactStatus::Error)
                    .error_text("Stopped at line 9"),
            ))
            .child(labelled(
                "A document",
                artifact("Spring menu launch plan for the Matosinhos and Porto kitchens")
                    .kind(ArtifactKind::Document)
                    .label("Document")
                    .content("# Plan\n\nWeek 1: tasting\nWeek 2: photos\nWeek 3: soft launch"),
            ));
        page_frame(
            "Artifact",
            "A card in the message stands for a file the assistant wrote; it opens the panel beside the \
             conversation, or a sheet on a narrow window.",
            [example("Usage meter", demo), example("States", states)],
        )
    })
    .into_element()
}

/// The meter written, then the panel closed and opened again from the card.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.wait(Duration::from_millis(900));
    s.frame("writing")?;
    s.wait(Duration::from_secs(2));
    s.frame("ready")?;
    crate::gallery::click_named(s, "artifact-panel-close")?;
    s.wait(Duration::from_millis(400));
    s.frame("closed")?;
    Ok(())
}
