# SLUG-ARENA round 2 Codex verification

**PASS. The r1 finding on #1032 is FIXED.**

I reran the two-page repro against both forms emitted by the r2 collector. For each query I checked the full page tags from profile samples and frame-record samples, then rendered a timeline line for that identity.

| Form | Query | Only identity returned | Printed frame label |
|---|---|---|---|
| Literal | `Ops::Queue` | `Ops::Queue` | `Ops::Queue` |
| Literal | `Ops::Queue@night` | `Ops::Queue%40night` | `Ops::Queue@night` |
| Site | `Ops::Queue` | `App>Ops::Queue@000000000000000a` | `Ops::Queue` |
| Site | `Ops::Queue@night` | `App>Ops::Queue%40night@000000000000000b` | `Ops::Queue@night` |

With a literal page and a site page both labelled `Watcher`, the label query returned both and printed one warning listing `=Watcher` and `=App>Watcher@000000000000000b`. Each listed selector returned only its own identity with empty stderr. Each frame line displayed its own selector beside `Watcher`. The permanent CLI fixture also checked the warning and identities in `rank --page Watcher --json`.

**Red evidence.** R1 was uncommitted. I ran the four new Python cases against an in-memory reconstruction of the reviewed r1 filtering and frame-label code on its tracked base. Both night-label forms selected zero samples, the shared-label lookup emitted no warning, both punctuation-bearing parent cases lost the child, and the two-field reader rejected the long label's three-field name row. These extend the [original r1 repro](review-slug-arena-r1-codex.md), which directly observed cross-page selection and truncation.

**Green evidence.** All six Python page fixtures, the Rust collector identity test and the Slug headroom test passed plain and with `GUI_COLD_CHECK=1` under `SHADCN_RS_AGENT=SLUG-ARENA`. The Slug test pins the existing r1 rule. Its red controls are the two deliberately broken compaction variants recorded in the [engineer’s handoff](slug-arena-handoff.md#r2).
