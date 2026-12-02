# APP round 2 review

**Verdict — three confirmed IMPORTANT findings.**

1. **The field scenario accepts an unrelated panic as proof of the submit probe.** In `crates/shadcn/examples/app/tests.rs:641`, the report selector accepts any panic. At line 654 the assertion accepts any reproduced signature. I ran the unchanged test against a substitute form with the same input landmarks and a Submit button that panicked immediately, without calling validation or the fixture probe. Both the recorder and replay printed `unrelated button callback`. The test printed `tests::field_replays_a_form_submission ... ok` and exited 0. Replay correctly identified the recorded incident. The scenario needs an independent check that the intended probe ran with the expected value during both recording and replay. A different panic before the probe should fail the test.

2. **Reset leaves two edited profile fields behind.** In `crates/shadcn/examples/app/form.rs:79`, the Reset handler passes eight fields to `form_reset`. Seats and newsletter live in separate signals. In a Scenario I opened Form, moved the slider to its midpoint, clicked the newsletter label and clicked Reset. The frame still showed `26 seats` and the accessibility tree reported the switch as `False`. The assertion expected `5 seats` and `True`. Include both controls in Reset and exercise the button in the form scenario.

3. **The production date picker treats November 30, 2026 as today on every run.** In `crates/shadcn/examples/app/form.rs`, the unconditional `TODAY` constant feeds `picker.today(day)` in `date_picker`. On December 2, 2026 local time I opened Form → Pick a date. The assertion for the current month failed with frame labels `["November 2026", "Event Date, November 2026"]`. Let the normal picker use its current-date default and supply a fixed date in the scenario that chooses November 12.

## Verification

The unmodified example passed 18 tests with default parallelism, both plain and with `GUI_COLD_CHECK=1`. The ignored release measure passed separately and printed all six registered cases. A temporary form variant mounted a second component named `app-shell` on navigation. The unchanged measure failed at `tests.rs:213` with `shell remounted` and exit 101. The temporary PoC was removed.

Headless smoke exited 0 with `APP_FIELD_FIXTURE=1`. The submit probe and its call site are both compiled only for tests. The field driver's wall-clock polling waits for observed presentation and sealed output with a 15-second deadline. The production path reads `GUI_FIELD` into `RunOptions::field` with default redaction.

## Round 3 verify

**PASS.** All three round-two repros verified the fixes.

| Finding | Verdict | Observed output |
|---|---|---|
| Field replay accepts an unrelated panic | FIXED | The substitute Submit button printed `unrelated button callback`. The field test then failed with `recording did not reach the submit probe` and exit 101, as expected. The real submit fixture passed in both app suites. |
| Reset leaves seats and newsletter edited | FIXED | The scenario printed `26 seats, newsletter False` before clicking Reset and `5 seats, newsletter True` afterward. It read the seat label from the frame and the switch state from the accessibility tree. |
| Picker opens to November on every run | FIXED | With the scenario clock set to the host date of December 2, 2026, opening the production form’s picker produced `date picker heading: December 2026`. |

`cargo test --locked -p shadcn --example app` passed plain and with `GUI_COLD_CHECK=1`. Each run reported 18 passed, 0 failed and 1 ignored (the measure harness). The temporary PoC source was deleted.
