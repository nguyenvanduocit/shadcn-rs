//! Artifact panel: a component with its versions, code and preview, a document, and a preview that failed.

use std::time::{Duration, SystemTime};

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, clock, div};

use super::artifact::{METER, preview};
use super::stack;
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;
use crate::workspace::{ArtifactKind, ArtifactVersion, ArtifactView, artifact_panel};

const FIRST: &str = "export function UsageMeter({ used, limit }) {
  return (
    <section className=\"rounded-chatcn-lg border bg-chatcn-card p-4\">
      <p className=\"chatcn-text-13 font-medium\">Agent runs</p>
      <p className=\"chatcn-text-20 font-semibold\">8,420 / 10,000</p>
    </section>
  );
}";

const NOTES: &str = "# Release notes\n\nRuns now show their **usage** on the billing page.\n\n- A meter per plan\n- A \
                     warning past 80%\n- Exports as CSV";

fn versions() -> Vec<ArtifactVersion> {
    let now = SystemTime::UNIX_EPOCH;
    vec![
        ArtifactVersion::new("v1")
            .content(Some(FIRST.to_owned()))
            .summary(Some("The count".to_owned()))
            .created_at(now.checked_add(Duration::from_secs(60))),
        ArtifactVersion::new("v2")
            .content(Some(METER.to_owned()))
            .summary(Some("The bar and the warning".to_owned()))
            .created_at(now.checked_add(Duration::from_secs(600))),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let version = Signal::new("v2".to_owned());
        let source = move || {
            let id = version.get();
            versions()
                .into_iter()
                .find(|v| v.id == id)
                .and_then(|v| v.content)
                .unwrap_or_default()
        };
        let framed = |body: Element| {
            div()
                .width(pct(100.0))
                .height(460.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .overflow(Overflow::Hidden)
                .child(body)
        };
        let demo = framed(
            artifact_panel("Usage meter", source)
                .label(Some("React component".to_owned()))
                .language("tsx")
                .versions(versions())
                .version(version)
                .default_view(ArtifactView::Preview)
                .preview(preview)
                .on_close(|| {})
                .into_element(),
        );
        let written = Signal::new(String::new());
        let streaming = Signal::new(true);
        let chars: Vec<char> = NOTES.chars().collect();
        for (n, ms) in (8..=chars.len()).step_by(8).zip((300_u64..).step_by(60)) {
            let text: String = chars.iter().take(n).collect();
            let last = n.saturating_add(8) > chars.len();
            let _t = clock::after(Duration::from_millis(ms), move || {
                written.set(if last { NOTES.to_owned() } else { text.clone() });
                if last {
                    streaming.set(false);
                }
            });
        }
        let document = framed(
            artifact_panel("Release notes", move || written.get())
                .kind(ArtifactKind::Document)
                .label(Some("Document".to_owned()))
                .language("markdown")
                .streaming(move || streaming.get())
                .on_close(|| {})
                .into_element(),
        );
        let failed = framed(
            artifact_panel("Usage meter", FIRST)
                .label(Some("React component".to_owned()))
                .language("tsx")
                .default_view(ArtifactView::Preview)
                .preview(|_| div())
                .preview_error(Some("ReferenceError: limit is not defined".to_owned()))
                .on_fix_error(|_| {})
                .on_close(|| {})
                .into_element(),
        );
        page_frame(
            "Artifact panel",
            "The panel an artifact opens in: its code and a live preview, its versions, copy and download, full \
             screen, and a calm bar when the preview fails.",
            [
                example("A component with two versions", demo),
                example("A document while it is written", document),
                example("A preview that failed", stack(0.0).width(pct(100.0)).child(failed)),
            ],
        )
    })
    .into_element()
}

/// The preview, the code, the first version.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.wait(Duration::from_millis(400));
    s.frame("preview")?;
    crate::gallery::click_named(s, "artifact-panel-tab-code")?;
    s.wait(Duration::from_millis(300));
    s.frame("code")?;
    crate::gallery::click_named(s, "artifact-versions-previous")?;
    s.wait(Duration::from_millis(300));
    s.frame("first")?;
    Ok(())
}
