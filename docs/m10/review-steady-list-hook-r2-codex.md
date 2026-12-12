# STEADY-LIST-HOOK round 2 Codex verification

**FIXED.** The round-one `resting_clamped_anchor` repro passed on macOS both plain and with `GUI_COLD_CHECK=1`. With 100 rows of 20 px and a 200 px viewport, successive requests for rows 99 and 98 left the viewport top at 1,800 px. The cached anchor and the fresh measurement forced by registering an inert owner both reported row 90, key 90, inset 0. In round one the cached result was row 98 with no key.

The retiring pass now derives the anchor from the applied offset and laid-out scrolling children, checks the built key, and writes `Position::Held(anchor)`. Installing the settled cache requires that derivation to have succeeded in the same write. This satisfies D413 for the reproduced path. [Anchor derivation](../../crates/gui/src/list/virtual_list.rs#L1570) · [Retirement](../../crates/gui/src/list/virtual_list.rs#L3107) · [Cache condition](../../crates/gui/src/list/virtual_list.rs#L3151)

**Both referees are independent for this class.** Their shared `frame_anchor` reads the published frame's scroll offset, viewport inset, row boxes and element keys. The fixtures key rows by index and supply their own expected heights. The fixed case additionally asserts the literal anchor at row 90. The seeded case takes its height from the fixture's signal. Neither calculates its expected value through the list's anchor helper, extent tree or built-key table. [Frame referee](../../crates/gui/src/list/virtual_list/windowed/tests.rs#L28) · [Fixed expectation](../../crates/gui/src/list/virtual_list/windowed/tests.rs#L75) · [Seeded expectation](../../crates/gui/src/list/virtual_list/windowed/tests.rs#L113)

PASS
