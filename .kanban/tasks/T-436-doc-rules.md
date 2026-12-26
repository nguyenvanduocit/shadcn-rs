# T-436: DOC-RULES
> The ADRs and the failure classes say what was decided (D365).

- **priority**: low
- **effort**: S

## Criteria
- [ ] The ADRs and the failure classes say what was decided (D365).

```gherkin
Scenario: Issue #1216
  Given a bar marked window_drag and a layer that is already open
  When the layer's policy turns to one a press outside dismisses, with nothing else changed
  Then a press on the bar is the app's, and a press on nothing is the app's too

Scenario: Issue #1214
  Given an open layer whose Layer::on_key takes Enter, over a focused node with an on_key_down
  When a fork of the frame is given Enter
  Then the fork is dropped and names on_key, and the focused node's handler is not reached in it

Scenario: Issue #1213
  Given a virtual list whose ListRows::group_heading panics for one row
  When the list is drawn and scrolled past that row and back
  Then the panic is recorded once for that row, and every other row keeps its group

Scenario: Issue #1207
  Given an app whose WindowHooks::on_typing panics
  When an input takes the focus
  Then the app does what WindowHooks says it does, for on_open too
```

## Notes

- lane: normal
- status: parked
- round: 0

### Open issues

- #1216 (open, systemic) · 2026-12-26 · agent · from TOUCH-FEEL · owner DOC-RULES: three tests of crates/gui/tests/window_drag.rs fail, plain and cold; 304a034f, which added them, says they were not run. A press gives WindowPart::Drag where App is meant in two cases: on a marked bar once an open layer's policy turns to DismissPolicy::DEFAULT in place (:546, and seed 4 step 1 of the generator at :395), and at (200, 200) of a 400 by 300 window whose only node is a marked box of 100 by 40 (:640). Not looked into further. A guess for the first: Painter's check of Frame::dismissable_open (crates/gui/src/paint.rs:2294) is only reached when something is painted, and a policy change alone asks for no paint.
- #1214 (open, systemic) · 2026-12-26 · agent · from cove T-133 · owner DOC-RULES: a fork that is given a key while a layer with Layer::on_key is open goes on as if the layer had not taken it. InputState::begin_key (crates/gui/src/interact.rs:5303) asks the closure through Kept::call, which answers None in a fork, and goes on to the focused node; nothing drops the fork. Div::on_key_down says InFork::Refuse for the same case (crates/gui/src/element.rs:3000), as no answer keeps a fork on live's path once a handler may have consumed the key. Where the live layer takes the key, the fork's result is of another path. The closure is also kept under Site::Dismiss (crates/gui/src/layer.rs:309), so a panic in it is reported as a dismiss. Layer::on_dismiss answers None in a fork too; there it is written as the choice (Layer::ask). Read in the code at d1061594, not reproduced.
- #1213 (open, systemic) · 2026-12-26 · agent · from cove T-133 · owner DOC-RULES: a panic of the app's ListRows::group_heading is dropped untold in three places of crates/gui/src/list/virtual_list/windowed.rs: check_keys (:283, its own catch_unwind, debug builds only), row_place (:502) and read_group_heading (:524), both engine::attempt then dismiss(), release builds too. Read in the code at 243a5a07, not run. Record the panic once per row or source while the row keeps the recovery that list_group_recovers_from_panics_late_faults_and_reentry asks for. report() is not a drop-in: outside a turn it raises at once, which ends that recovery, and the pinned heading is read again while scrolling, so it could repeat. Whether RowGroup::Fault is reported anywhere is not traced.
- #1207 (open, minor) · 2026-12-26 · agent · from cove T-133 · owner DOC-RULES: WindowHooks::on_open and on_typing are called bare on the platform thread (crates/gui/src/window.rs:3387, 3219): a panic in either probably ends the app. Decide whether that is intended and write it on WindowHooks. Read in the code at fcebc16f, not reproduced.
- #272 (open, minor) · 2026-12-02 · orchestrator · from AUDIT · owner DOC-RULES: ADR-0026 status line (docs/adr/0026-a-component-runs-once.md:3-4) still says 'K4f, the slice, K5-K8 not yet built'; K8 and release 0.1 (f56323b9) are done and the old render path (on_updated, Part, Element::Component) is gone from crates. Update the status/As built section and ADR-0013's status line as the ADR says happens at K8. | 2026-12-26 triage: re-homed POST-RELEASE->DOC-RULES; read in the code at a96aefa3, still there
- #601 (open, minor) · 2026-12-06 · orchestrator · from CHATCN-B18 · owner DOC-RULES: proposed failure class for docs/failure-classes.md (architect): flattened identity collision - a structured value flattened into text or a non-unique key makes two distinct things compare equal (B18 r1: expected-vs-actual dotted paths, dataset-table repeated ids) | 2026-12-26 triage: re-homed POST-RELEASE->DOC-RULES; designed or proposed, nothing built at a96aefa3
- #919 (open, minor) · 2026-12-10 · orchestrator · from GPUI-RESEARCH · owner DOC-RULES: MEASURE-GLOBALS-RULE (docs/research-2026-12-10-gpui-layout-cache-truncation.md): document in ADR-0019/0014 that Measure::measure reads only the leaf value; any global (font set, hinting) goes through a generation that clears layout and shaping caches. File only when a runtime font API is planned. | 2026-12-26 triage: re-homed architect->DOC-RULES; designed or proposed, nothing built at a96aefa3
