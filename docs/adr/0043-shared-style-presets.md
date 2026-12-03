# ADR-0043: Shared style presets (GUI-PRESET, D187)

GUI owns the D187 contract. A preset captures setter definitions and their
field union without reading setter inputs. On first mounted use its source
evaluates the setters under one dependency tracker and
publishes a complete immutable set of typed writes. Each mounted user owns
a wait and its last version. A cold resolve evaluates the definitions afresh,
except where the owner or the mount holds a version. Ordinary field ownership
and style diffing apply.

The builder exposes the same typed property setters as a node. Each captured
fixed setter also writes the node's fixed base, so a later helper can read the
same base that inline setters provide. A whole shape owns its curve as well
as its four radii. Partial corner setters preserve the curve.

Including another preset subscribes the enclosing definition to the included
provider. Both direct and nested consumers use that provider's published
version. The provider compares typed setter results once per refresh and keeps
the existing version when they compare equal. A shared read held by a frozen
owner queues one wake for release through the engine's owner gate.

For 10k rows the first resolve pays once for the preset's surviving setters.
Each additional mount costs zero setter evaluations and zero trackers.
A switch evaluates the surviving setters once across the window.
A parent walking the window would couple style to virtualization. Inheriting
box style would invalidate unrelated descendants. Per-row group maps still
run at mount. See [the architect's decision](../m10/design-binding-decision.md)
and [the peer implementation](../research-2026-12-03-gui-preset.md).
Revisit registration cost if it appears in a million-row window profile.
