# ON-LAYOUT-REMOVE round 2 · Codex

**IMPORTANT — Streaming output stops following after a one-pixel wheel away from the end.** The former ANSI Output callback remembered whether the reader was within two logical pixels before new lines arrived. In `crates/chatcn/src/research/research_progress.rs:946`, the new `follow_while` computes that predicate from the latest layout. A one-pixel wheel leaves the predicate true, so the effect sends no new request. The wheel releases the engine's end hold at `crates/gui/src/scroll.rs:1066`, which retains it only at the exact end. When content grows, the predicate becomes false and the helper disables following. Reasoning, ANSI Output, Research Progress, Agent Lanes and Artifact Panel share this helper.

The temporary `streaming_one_pixel_from_end` repro mounted the actual ANSI Output component with streaming enabled and 100 newline-terminated lines. It checked that the pane opened at its end, wheeled up one logical pixel, and verified that the presented offset was exactly one pixel below the old maximum. It then appended five lines. The next frame presented **1603** against the expected new end of **1699**, leaving the newest output outside the viewport. The same assertion failed plain and with `GUI_COLD_CHECK=1` on macOS under `SHADCN_RS_AGENT=ON-LAYOUT-REMOVE`.

Both modes passed the actual Model Compare two-pane wheel repro, the GUI edge-wheel and keyed-reveal repros, and the steady-list referee. The referee recorded zero owner runs at rest for 1,000 and 100,000 rows. Both public hook gates are gone and all seven remaining `on_layout(` matches belong to Splitter/Resizable.

FAIL
