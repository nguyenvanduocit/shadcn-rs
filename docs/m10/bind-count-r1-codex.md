# BIND-COUNT round 1 independent Codex review

**PASS. No IMPORTANT findings.**

Each live phase closure invocation reaches one increment in `PhaseBinding::evaluate` at `crates/gui/src/layout/binding.rs:336`. A clean cached value or cached failure returns above it. The tracker invokes the closure once through either the existing tracker or the probe. Transferring the probe's dependencies requires no second invocation. The held-value paths bypass evaluation. A cold check gets its own `[Fresh]` binding counter at `crates/gui/src/component.rs:1341`.

A temporary tab-after scenario read and drained the counter inside the failing closure. It observed one at panic, zero on the following held frame, one on recovery and zero on the next steady frame. It passed plain and cold. The probe was removed after both runs.

The permanent generator derives its expectation from the two successive pairs of source values. It uses neither the tracker nor the frame report to calculate the expected count. Removing the increment leaves the isolated lock frame with zero against an expected one, as observed in the implementer's negative control.

I compared the 19:28 and 19:50 binding rows in `docs/m10/measures.tsv`. All 27 cases matched by name. Four position changes and four layer-policy changes each added four runs. Each input lock added one at both sibling counts. For dialog-open, the newly mounted surface calls `dialog.content(surface)` in `crates/shadcn/src/dialog.rs:273`, installing the single policy closure in `crates/primitives/src/dialog.rs:484`. For menu/open and menu/submenu, each newly shown panel installs one deferred position closure in `crates/shadcn/src/dropdown_menu.rs:426`. The parent remains mounted when the child opens. Menu highlight stays at four and dialog close at zero. The seven increases account for every changed row. This comparison used the recorded measurements and their source paths.

All 18 requested integration tests, all 29 library tests matching `binding`, and the temporary probe passed both plain and with `GUI_COLD_CHECK=1`.
