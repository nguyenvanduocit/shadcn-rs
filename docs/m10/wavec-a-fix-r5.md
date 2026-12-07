# Wave C (a) scroll — fix round 5 (root cause; no round cap). Reviews r5: Codex FAIL 8 (/tmp/m10/wavec-a-codex-r5.md), Opus FAIL 1 + nits (confirmed claims 1–7, 9; no path applies a delta without the jump rule; NodeIndex correct; Linux check clean). Rules: /tmp/m10/rules.md, AGENTS.md (cite evidence).

## Root cause A — a stamp is assigned where an event is handled, not where it happened (Codex 2, 4, 5; Opus nit "UI jumps not caused by the wheel")
Decide: every input event carries its origin stamp end to end, and any write it causes inherits that stamp through one mechanism (a "current input" context set by the dispatcher for the duration of handling the event, read by every scroll write — wheel, scrollbar callback, thumb drag, keyboard scroll, touch pan, devtools). No write takes `now` or a watermark when a current input exists. Per-sample stamps for precise unphased samples (not the gesture start). Tests: Codex 2 (second unphased sample after a jump survives), Codex 4 (queued touch pan before a jump is refused), Codex 5 (scrollbar callback jump stamped with its wheel's time), keyboard scroll and thumb drag the same.

## Root cause B — two clocks (Codex 3)
Generations come from per-handle history while program-input stamps come from a global LAST_JUMP watermark. Decide: one clock for both — a jump's generation IS its stamp on the same u64 HLC (Kulkarni 2014: max(physical, last+1)), global per UI thread; program input without an origin is stamped by the same clock. Opus believes input_nanos is sound for one handle; Codex's case is two handles — write Codex's scenario as a test first; it must pass after the fix.

## Root cause C — a gesture begin without a target loses its identity (Codex 1)
A zero-delta Began with no target still opens a WheelGesture (target pending) carrying its start stamp; the first nonzero Changed routes it with that stamp, so a jump between them refuses it. Test.

## Root cause D — cost (Codex 7, 8; Opus 1, nits)
- Held gestures look nothing up on the render thread either: keep the held target's index/position from compose (like scrollers); extend the 20,000-entry cost test to the compositor route (Dispatched path), both sides.
- Owed input is a running sum per (target, generation), not a list re-folded each notch; pending/steps collapse per generation; bounded memory under a stalled UI. Test: stalled UI, 10,000 notches → O(1) work per notch, O(generations) entries.
- Held::find per rebuild: use the NodeIndex.

## Root cause E — native pairing heuristics (Codex 6; Opus nit)
winit 0.30 gives no event identity. Decide with evidence whether to (a) take scroll events for our windows directly in gui-display (the monitor consumes them and gui feeds them itself, so pairing disappears), or (b) keep pairing but make it exact: pair only events that reached our view (the monitor checks the event's window AND that it is the key/hit view's window; consumed-elsewhere events are dropped at once), and never time out a momentum begin — instead treat an unpaired Started during Lifted as momentum. Document the fallback as a degradation. Tests for both of Codex's cases.

Each fix: a test failing without it. Checks: fmt; clippy -p gui -p gui-display; Linux cross-check of gui-display; narrow tests (compositor scroll latch interact window motion clock; presented_routing layers interaction; gui-display; primitives scroll_area); GUI_COLD_CHECK=1 gui lib narrow (wait/retry if engine.rs from F1 is mid-edit). Report: evidence then per root cause fix + test.
