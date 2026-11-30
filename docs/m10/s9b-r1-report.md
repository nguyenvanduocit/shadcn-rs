# S9B round 1

The inherited batch moves Vega card density, elevation and text, choice-card borders and padding, field gaps, checked radio indicators, and native-select and OTP geometry into design parts. It updates field controls, calendar heading selects, carousel arrows, button-group text width and the input-group textarea demo. The GUI decoration owns background clipping for both colour and image. The takeover also covers a solid background clipped to text without a gradient. The ratchet rejects incomplete runs and empty scores and reports the floor it actually kept.

## Vega verdict

Mean demo score by page, from the saved S9A full light/default run to the scoped runs on this shared checkout. Changes on shared pages such as select include other tasks since S9A.

| Page | Demos | S9A | Current |
|---|---:|---:|---:|
| attachment | 6 | 99.67 | 99.67 |
| button | 12 | 100.00 | 100.00 |
| button-group | 11 | 90.05 | 98.46 |
| calendar | 9 | 60.96 | 96.39 |
| card | 1 | 78.70 | 99.50 |
| carousel | 6 | 98.85 | 100.00 |
| combobox | 5 | 97.96 | 97.96 |
| field | 12 | 74.53 | 94.12 |
| input | 6 | 88.55 | 98.25 |
| input-group | 11 | 80.25 | 97.47 |
| input-otp | 5 | 76.46 | 99.96 |
| native-select | 5 | 64.20 | 99.88 |
| number-field | 5 | 0.00 | 96.04 |
| radio-group | 1 | 86.50 | 100.00 |
| range-calendar | 1 | 100.00 | 100.00 |
| select | 3 | 71.47 | 98.63 |
| shimmer | 8 | 100.00 | 100.00 |
| textarea | 2 | 83.30 | 99.50 |

The 15-page run judged all 100 demos and scored 98/100. It exited 1 solely for AttachmentDemo at 99.9 against its 100.0 row (0.05% different, matching S9A). Issue 104 records the GATE disposition under D109 and keeps the baseline. The inherited diff contains no attachment-specific fix. The extra select, combobox and range-calendar run used the same release binary and held all nine rows. Both runs predate the solid-only clipping correction. The style floor of 85 applies to a full run. The ratchet requires a full run, so this scoped verification supplies no floor or baseline update.

## Checks

The Node ratchet suite passed all seven tests. The initial decoration suite passed 20 with the existing unequal-border test ignored. After formatting only claimed Rust files, the initial tools/check.sh passed the locked build, formatting, clippy, dependency bans and scoreboard. Guard issue 131 is resolved.

After the solid-colour correction, the decoration suite again passed 20 with one ignored. The final tools/check.sh passed the locked workspace build, clippy, dependency bans and scoreboard. Its formatting check reported concurrent edits outside S9B, including gui/src/compositor/tests.rs and gui/tests/sources.rs, and exited 1. No commit was made.

## Round 2

The calendar heading now places its inset inside the native select's focusable field. The border and shadow stay on the inner box. The pass-through chevron sits over the field's padding and shares its hit target. The native select attaches focus and keyboard handling to the field returned by its class callback.

The permanent month and year tests in `crates/shadcn/tests/calendar_heading.rs` each failed before the change. Clicking the chevron yielded no focus while clicking the field center focused the select. Both passed after the fix with `cargo test -p shadcn --test calendar_heading` and again with `GUI_COLD_CHECK=1`.

Fresh light/default Vega runs used the final clipping code. Calendar, range-calendar, shimmer, marker and native-select scored 99/100 over 31 demos and held every committed row. All nine calendar demo scores matched round one exactly, as did range-calendar at 100. The remaining round-one pages scored 98/100 over 86 demos. AttachmentDemo was the sole baseline miss, still 99.9 against 100.0 (issue 104). Both scoped scores exceed the full-run Vega floor of 85.
