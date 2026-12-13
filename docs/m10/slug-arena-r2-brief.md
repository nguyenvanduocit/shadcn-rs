# SLUG-ARENA r2 brief

Round 2 of 3, engine lane. Reviewers only verify this round.

Round 1 verdicts:
- Codex FAIL, one IMPORTANT finding in #1032: `docs/m10/review-slug-arena-r1-codex.md`
- Claude PASS, with NITs N1–N3: `docs/m10/review-slug-arena-r1-claude.md`

## 1. #1032: page identity, not the text before the first `@` (Codex IMPORTANT, Claude N2, Claude N3)

A user label can contain `@`, because `ComponentElement::named` takes any static string. Two labels can also be the same under different parents. The profiler splits on the first `@`, which goes wrong in three ways:

- it truncates the label `Ops::Queue@night` to `Ops::Queue`;
- `--page Ops::Queue` therefore selects samples from both pages;
- the night page prints as `Ops::Queue`.

Same-label pages under different parents (`App>Watcher@a` and `App>Other>Watcher@b`) also merge silently.

Fix: parse the page identity by its real structure, not by `split('@')`. Read how the collector builds the page path in `crates/gui-telemetry/src/window.rs` ~306 and how `SiteName` renders it in `crates/gui/src/profile/site.rs` ~130. If that format cannot be parsed unambiguously, fix the format at the source. For example, let the collector emit the label and the site as separate fields, or escape `@`, `>`, `<` and `-` inside labels. Whichever way you choose, a reader must recover exactly the label that was declared.

Required behaviour:
- `--page <label>` matches the pages whose declared label equals the given label.
- If more than one page matches, the tool warns and lists them.
- `--page <full identity>` matches exactly one page.
- Reports print the label. Where two pages in a session share a label, they also print enough of the site to tell the pages apart.
- N3: these parse correctly:
  - an unbalanced `<` in a parent label, as in `App>a<b@x>Watcher@y`;
  - a parent label ending in `-`, as in `App>Step->Watcher@y`.

Tests in `tools/fixtures/field`, each red on r1:
- a label with `@`, in both the literal and the qualified form, with asserts on sample identities and on the printed frame label;
- the same-label collision, with the warning and site-disambiguated output;
- both N3 shapes.

## 2. N1: pin the compaction rule (#1136)

Add a case with survivors larger than 64 KiB. Assert that:
- the new capacity is the power of two at or above 2× the live bytes;
- a sweep that releases one more glyph does not compact again.

Both broken variants must fail this test:
- `live.next_power_of_two()`;
- compacting at half occupancy.

## Rules

- Use filtered tests only, plain and cold, with `SHADCN_RS_AGENT=SLUG-ARENA`.
- Run the scoped `check.sh`.
- If you change the collector format (`crates/gui-telemetry`), claim those files first and keep the existing telemetry tests green. No backward compatibility is needed for old logs: we build the final shape.
- When done, add an "r2" section to `docs/m10/slug-arena-handoff.md`.
