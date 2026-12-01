# API round 2 — Codex verification

## Round-one findings

| Finding | Result | Evidence |
|---|---|---|
| Codex 1. Struct constructibility | FIXED | All seven freeze fixtures passed. The downstream compiler accepts the original `Position { x: 0 }` and rejects the added private field. The snapshots distinguish both shapes, tuple-field visibility, enum and variant exhaustiveness, and variant fields. Renamed and glob re-exports resolve through public paths. Removing only `gui::scene::PixelRect` from the in-memory allowlist made compare and `--write` each name the public path and return 1 before any write. |
| Codex 2. Test counters | FIXED | Fresh default-feature snapshots matched. The holder counters and forwarded menu counter have testing gates. The fixture also checks the seven retention counters, pruning work and layout passes. The remaining sampled matches have production uses, including layout visits and painter residency in `app.rs`, access and reactive probes in `devtools.rs`, and the select event's kept-open state. |
| Claude 1. Grammar assets rebuilt per block | FIXED | `code_block/highlighter.rs:85` keeps immutable assets in a process-wide `OnceLock`. After warming one Rust block, one mount used 170,422 allocations and 33,341,755 bytes. Twenty used 179,302 and 37,308,182. The extra 19 cost 8,880 allocations and 3,966,427 bytes total. The permanent one-versus-four ratchet passed at 1,460 allocations and 635,723 extra bytes. Its recorded pre-fix run failed at 378,782 and 117,329,864. Both release invocations gave the same counts with and without `GUI_COLD_CHECK=1`. These are allocation measurements. The frame referee requires debug assertions. |
| Claude 2. Snapshot gate never invoked | FIXED | `tools/check.sh` runs compare, the fixture suite and the pinned-nightly typed-part tests offline. With an empty Rustup home it exited 1 at the first step and named the required nightly. An ordinary `score.py --release` passed the snapshot check. I rendered a throwaway public function from stdin and added its signature to the current listing in memory. Running the release scoreboard with its real compare function in-process printed the one-function diff, reported `FAIL  R8 public API snapshots` and returned 1. The engineer's separate on-disk stale-function run shows the diff through the shell gate in `api-r2-stale-gate.output`. |

## IMPORTANT — D165 freezes three invariant-bearing types as literals

`tools/api_closed_values.tsv` approves `Time`, `DateEntry` and `DateRange`. External callers can bypass rules their constructors enforce. The snapshots accept these exports, and the release-shape fixture explicitly requires a literal `DateRange`.

I ran a downstream integration test against primitives in the plain and cold-environment invocations. These inputs reproduce the conflict:

| Type | Downstream operation | Observed result |
|---|---|---|
| `Time` | Construct an hour-precision literal with hour 1, minute 59 and second 59. Compare with `Time::at` on the same arguments. | The literal's `seconds()` returns 7,199 and `value()` emits `01:59`. The constructor produces 3,600 and `01:00`. `at` enforces precision at `crates/primitives/src/time_field.rs:95`. Both readers rely on that invariant at lines 136 and 151. |
| `DateEntry` | Build 2026-12-01 at hour precision. Compare `with_time(Some(99), None, None)` with a downstream struct update setting `hour: Some(99)`. | The checked entry serializes to the empty string. The literal serializes to `2026-12-01T99:00`. The range check at `crates/primitives/src/date_field.rs:210` is bypassed, and `iso` at line 321 formats the value that a form sends. |
| `DateRange` | Set `start` to December 2 and `end` to December 1. Compare the literal with `DateRange::between` for those dates. | The literal compiled with `start > end`. The constructor orders the dates. The type documents `start <= end` at `crates/primitives/src/range_calendar.rs:61`. |

The freeze needs opaque fields for these invariants, with checked construction and readable accessors. A downstream compile-fail case for literal construction and field assignment would protect the boundary. The valid constructor paths supply independent behaviour checks.

## Other classification and behaviour checks

- Sampled gui inputs `Camera`, `Keyframe` and `DataItem`, outputs `FrameInfo` and layout `Stats`, closed geometry `PixelRect` and typed `Anchor`, opaque `Motion`, `Oklch` and `Curves`, and the open renderer enum `scene::Item`. Their shapes match D166–D168. Layout step 0 exposes three closed geometry values, three opaque marker types and two readable reports. The other nine internal declarations are absent from the default shape inventory. Layout `Stats` keeps its engine-used default.
- Primitives' `AccordionOptions` and `SliderConfig` are growable inputs and tabs' `Indicator` is an output. Shadcn's `CodeBlockContentProps` and `BubbleProps` have defaults, `QuestionnaireItem` has a required constructor, and `MessageScrollerVisibility` exposes output fields. The sampled setters consume and return the receiver, carry the field name and preserve callable constructors. The snapshots contain zero receiver-taking setters named `default`.
- Checked migrated caller expressions for accordion collapse, carousel orientation and basis, code-block wrapping and size, pagination, sidebar tooltips, message scroller auto-scroll, the example's debug HUD, stepper availability and the tinted-bubble test. Each supplies its previous option through a builder.
- All 13 `flow_form` tests passed plain and cold. `FieldError` may yield no node, and each non-empty branch uses a box whose width already defaults to auto. Skipping the redundant width operation targets its actual owner and preserves the engine's bare-control fault. The `Styled` diff adds generated documentation only.
- All three `m4_` tests passed plain and cold. The CPU oracle and runtime split device x with `column_origin` before texture translation. Line and candle packing consume that phase, and the cache hashes its bits. The fixed column-963 case reads back the GPU count for two adjacent floats and expects 1 then 2. The engineer recorded 2 instead of 1 against the old packing. I reran the current regression and kept production source read-only.
- `score.py --measure` completed 60 cases with zero counter regressions and zero failed commands. It appended its normal readings to the measurement ledger.

## Nits

The 69 runnable shadcn examples mount and draw a frame. They passed plain and cold, alongside 26 compile-fail doctests, with three explicitly ignored snippets. The ten migrated typed-part cases also passed in both modes under the pinned nightly that checks E0277. The per-block probe signal and its write require the opt-in testing feature. The seeded and replay RNGs share the SplitMix64 mixer and bounded sampler. The Markdown replay advances a byte cursor and retains blocks by index. Its streaming fence scenario passed plain and cold. The root ignore file covers `tools/__pycache__/`.

FAIL
