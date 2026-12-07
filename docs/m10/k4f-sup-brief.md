# K4f devtools events and binding reasons

Give devtools a per-root account of what mounted, moved, left, revived, hid, showed, and bound in a frame. Control nodes own row lifecycle events. Layout owns node visibility, and the binding runtime owns reasons. The frame report keeps exact counts when it caps event detail. Verify that the recording cost follows visible work for windowed lists with 10 thousand, 1 million, and 10 million source rows.

Start from the K4d and K4e checkpoint. Capture the before measurements on that tree before editing production code. Use `docs/research-2026-11-27-k4f.md` for peer evidence, `docs/m10/k4f-test-plan.md` for red tests and fault proofs, `docs/m10/arch-k4f.md` for the corrections to that plan, and `docs/m10/perf-k4f.md` for measurement and acceptance. Apply decisions D049–D054 to the test plan and reports.

Verify the identity precondition in the architecture note first. Exercise ordering, root isolation, cold checks, and capped detail through real frame reports. Verify the referee with deliberate faults. Use the existing CI commands and the recorded before/after workload. The thread-wide reactive trace has its own issue under D051.
