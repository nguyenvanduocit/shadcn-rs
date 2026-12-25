# T-436: DOC-RULES
> The ADRs and the failure classes say what was decided (D365).

- **priority**: low
- **effort**: S

## Criteria
- [ ] The ADRs and the failure classes say what was decided (D365).

```gherkin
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

- #1207 (open, minor) · 2026-12-26 · agent · from cove T-133 · owner DOC-RULES: WindowHooks::on_open and on_typing are called bare on the platform thread (crates/gui/src/window.rs:3387, 3219): a panic in either probably ends the app. Decide whether that is intended and write it on WindowHooks. Read in the code at fcebc16f, not reproduced.
- #272 (open, minor) · 2026-12-02 · orchestrator · from AUDIT · owner DOC-RULES: ADR-0026 status line (docs/adr/0026-a-component-runs-once.md:3-4) still says 'K4f, the slice, K5-K8 not yet built'; K8 and release 0.1 (f56323b9) are done and the old render path (on_updated, Part, Element::Component) is gone from crates. Update the status/As built section and ADR-0013's status line as the ADR says happens at K8. | 2026-12-26 triage: re-homed POST-RELEASE->DOC-RULES; read in the code at a96aefa3, still there
- #601 (open, minor) · 2026-12-06 · orchestrator · from CHATCN-B18 · owner DOC-RULES: proposed failure class for docs/failure-classes.md (architect): flattened identity collision - a structured value flattened into text or a non-unique key makes two distinct things compare equal (B18 r1: expected-vs-actual dotted paths, dataset-table repeated ids) | 2026-12-26 triage: re-homed POST-RELEASE->DOC-RULES; designed or proposed, nothing built at a96aefa3
- #919 (open, minor) · 2026-12-10 · orchestrator · from GPUI-RESEARCH · owner DOC-RULES: MEASURE-GLOBALS-RULE (docs/research-2026-12-10-gpui-layout-cache-truncation.md): document in ADR-0019/0014 that Measure::measure reads only the leaf value; any global (font set, hinting) goes through a generation that clears layout and shaping caches. File only when a runtime font API is planned. | 2026-12-26 triage: re-homed architect->DOC-RULES; designed or proposed, nothing built at a96aefa3
