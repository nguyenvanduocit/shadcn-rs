//! File edit tool: a finished edit as a mini diff, and an edit waiting for approval.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::agents::{ToolFileEditProps, tool_file_edit};
use crate::contract::{Approval, ToolDisplayState};
use crate::gallery::agents::samples::{self, stack};
use crate::gallery::{example, page_frame};

const CONFIG_DIFF: &str = "--- a/next.config.ts
+++ b/next.config.ts
@@ -1,7 +1,8 @@
 import type { NextConfig } from \"next\"

 const config: NextConfig = {
-  reactStrictMode: false,
+  reactStrictMode: true,
+  experimental: { ppr: \"incremental\" },
   images: { remotePatterns: [{ hostname: \"cdn.tallyline.app\" }] },
 }
";

/// The page.
pub fn render() -> Element {
    let done = stack(560.0, 8.0).child(
        tool_file_edit(
            ToolFileEditProps::new("src/app/runs/layout.tsx", ToolDisplayState::OutputAvailable)
                .old_text(Some(samples::LAYOUT_BEFORE.to_owned()))
                .new_text(Some(samples::LAYOUT_AFTER.to_owned()))
                .start_line(4)
                .duration(Some(Duration::from_millis(210))),
        )
        .default_open(true),
    );
    let approval = stack(560.0, 8.0).child(tool_file_edit(
        ToolFileEditProps::new("next.config.ts", ToolDisplayState::ApprovalRequested)
            .diff(Some(CONFIG_DIFF.to_owned()))
            .approval(Some(Approval::new("edit-config").reason(
                "Turn on strict mode and partial prerendering for the routes that opt in.",
            )))
            .on_approve(|_, _| ())
            .on_deny(|_, _| ())
            .on_open_diff(|| ()),
    ));
    page_frame(
        "File edit tool",
        "A file edit: the path and +5 -3 in the header, a unified mini diff that reads without colour.",
        [example("File edit", done), example("Edit approval", approval)],
    )
    .into_element()
}

/// The page as it is.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("edited and waiting")?;
    Ok(())
}
