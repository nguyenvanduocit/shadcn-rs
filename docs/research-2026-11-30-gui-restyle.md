# Research: GUI-RESTYLE (2026-11-30)

D143's peer review identifies Compose's per-node phase observer
(OwnerSnapshotObserver.kt:112 and MeasurePassDelegate.kt:465) and Leptos's
per-attribute RenderEffect (tachys/src/reactive_graph/mod.rs:376). Both put
the subscription at the consumer. Vue merges root attributes during render
(componentRenderUtils.ts:164–178). Our run-once components can keep their
output across edits, so a merge performed only during render misses later reads.

Use the existing node-local style replay. Its ordered writes start from the
child's base each time. If the parent's conditional height stops writing,
the most recent child height is already present. The tracker replaces its
dependencies on each run, including reads first reached behind a branch.
Fallthrough caches the styled output by output and closure identity.

The dependency that wakes a replay belongs to resolve. The resulting diff
determines layout and paint work. Revisit if one toggle costs more than one
binding or static placements increase mount counts. The cold referee needs
the previous replay result when a panic or leaving owner holds that result.
