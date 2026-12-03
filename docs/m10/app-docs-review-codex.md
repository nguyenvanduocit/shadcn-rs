# APP-DOCS round 1 — FINDINGS

## IMPORTANT — the account menu and palette lost cross-component actions

At HEAD, `app/tests.rs:392–406` selects Billing and observes its toast, then selects Profile and observes the member form. The docs dropdown binds both items to a local “Last action” string (`examples/docs/pages/dropdown_menu.rs:19–25,40–41`). I clicked Profile in the docs scenario and reinstated the original `shows("New member")` assertion. It failed, exit 101. The replacement test also omits the initially closed and visibly reopened menu assertions. Its Escape check already sees the expected closed state if the second click never opened anything.

At HEAD, `app/tests.rs:412–461` also checks a palette command that raises a toast and a route command that both navigates and announces the destination. In the actual docs inspector, Cmd+K followed by “toast” showed “No results found.” Searching Carousel and pressing Enter reached Carousel, with no “Opened Carousel” feedback. The palette builds its commands exclusively from routes and its selection handler just navigates and closes (`examples/docs/docs/mod.rs:403–439`). The Sonner test starts its toast with a button. It preserves expiry and adds shortcut coverage while the toast is up. The new palette test omits the positive match alongside excluded nonmatches, explicit closure on execution, and the command-generated toasts.

## IMPORTANT — removing the member form and customer directory from docs leaves all 46 ordinary tests green

I temporarily excluded the Form and Table worked sections at their actual insertion point, `examples/docs/docs/mod.rs:699`, leaving the standalone components intact. The entire plain docs suite passed with that mutation (46 passed, one ignored measurement, two motion tests skipped). At HEAD, the sidebar test navigates from dashboard to form to data and back, checks the outgoing content disappears, the incoming content appears, and the initial count is 100,000 of 100,000. The replacement checks only the breadcrumb. The root test checks four sidebar names and the breadcrumb in place of all eight route equivalents and the initial page body (`examples/docs/showcase_tests.rs:246–252,274–279`).

The customer and form tests mount the worked component directly (`showcase_tests.rs:10–23`). Keep their detailed assertions and add route-level checks of the rendered body, transitions and starting count. The same fixture tests chart tick visibility in an 800-pixel-high container while the docs shell gives the example 680 pixels. The actual initial ticks fitted on my inspector run.

## IMPORTANT — the field replay bypasses the docs root

The isolated recorder really sends pointer and text events, seals its incident and checks that replay submits “Ada” once at the recorded location with the expected signature and report line. Its root for coordinate discovery, recording and replay is a standalone call to `showcase::form::body` (`tests/support/field_submission.rs:4–6,63–75,133`). At HEAD these three paths use the shell and the recorded events include navigation to Form. The field test passed with the Form worked section removed from the actual docs app in the mutation above. Use the docs root for all three runs and include navigation to Member profile in the recorded input.

## Remaining scenario inventory

Compared with the 26 ordinary HEAD tests, the remaining checks cover sidebar resizing, tab switching, context-menu selection/toast/Escape, form validation/submission/reset, picker month, email rule, deterministic customers, money formatting, table windowing, sorting, filtering and both dialog dismissal paths, inbox reply, streaming milestones, chart intervals and axis bounds, OTP/revoke, theme persistence, carousel steps and arrow placement. The arrow test selects the scheme directly in its fixture. The round-trip test exercises the real docs navigation. The component-level assertions remain, subject to the route and viewport gaps above.

## Measurement and smoke checks

DOCS-MEASURE asserts shell identity on its measured navigation, zero typing setups/unmounts/bindings, zero steady bindings, bounded row construction and allocation growth, sort/filter results, and both dialog transitions. Its table measurements mount the table body directly. I independently ran two broken variants. Navigating during the steady frame reported 737 bindings against zero. Suppressing Escape left “Close” visible. Both exited 101 at the intended assertion. The implementer's closing notes document the other six broken runs. All reviewer mutations were reverted.

The plain scoreboard passed with 3,248 tests. The requested docs-header inspection passed and returned 29 nodes. A repository search found the removed path and command in historical briefs, decisions, issues and notes. The current launch instructions, Cargo target and measurement registry point to docs.

The unmodified DOCS-MEASURE passed independently. The video artifact contains 6,719 H.264 frames at 1920×1200 and 30 fps (223.97 seconds).

One concurrent cold suite run failed at `field_submission.rs:58` with “replay did not reach the submit probe.” Ten consecutive isolated cold repeats passed, and the full cold retry passed all 46. The cause of the intermittent failure is unverified.

After reverting all source edits, the full plain and cold Cargo runs each passed 46 ordinary tests with the motion tests excluded. The aggregate release scoreboard is pending behind concurrent builds on the shared target.

## Round 2

**PASS.** All four round-one repros were verified on the working tree at `5357debb`.

| Item | Result | Evidence |
|---|---|---|
| Account menu and ⌘K actions | FIXED | Billing displayed “Billing is up to date”. Profile opened the member form and accepted “Ada”. Selecting Carousel closed the palette, opened Carousel and displayed “Opened Carousel”. “Show a toast” and “Sign out” each displayed their expected feedback. The docs-root scenarios passed plain and cold. |
| Navigation coverage | FIXED | I independently removed each worked section at the docs route insertion point. Without Form, the sidebar test failed on “New member”. Without Table, it read an empty count and expected “100000 of 100000 customers”. Both runs exited 101. After reverting the mutation, I verified the route file's SHA-256 matched its starting value, rebuilt, and ran the same test successfully plain and cold. |
| Field replay through the app | FIXED | Removing the Form worked section also made the isolated field test exit 101 on the missing “Member profile” link. With the route restored, the test started at the docs root, clicked Form and Member profile, typed “Ada”, submitted, sealed the incident, and replayed from a fresh docs root. The value, source location, signature and report line checks passed. |
| Intermittent cold replay | FIXED | Five consecutive invocations of the exact field test with `GUI_COLD_CHECK=1` each ran one test and passed in a fresh process. The round-one failure did not recur in this sequence. |
