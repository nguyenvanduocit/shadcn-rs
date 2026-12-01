# API round 3 — Codex verification

## Round-two findings

**Codex — FIXED.** I recompiled the original downstream literals for `Time`, `DateEntry` and `DateRange`, plus a `SystemDate` literal with month zero. Rustc rejected each with E0451. Four independent attempts to assign their fields failed with E0616. The pinned-nightly privacy doctests also passed all eight cases, plain and with `GUI_COLD_CHECK=1`. The regenerated release snapshots classify all four types as opaque.

| Original input | Result through the public constructors |
|---|---|
| Hour precision with 1 hour, 59 minutes and 59 seconds | `Time::new` rejects it. `Time::at` retains the hour, yielding 3,600 seconds. |
| December 1, 2026 with hour 99 | `DateEntry::new` rejects it. The editable `with_time` path leaves the hour blank and serializes to an empty string. |
| December 2 as the start and December 1 as the end | `DateRange::new` rejects it. `between` returns December 1 as the start. |
| Gregorian February 29 | `SystemDate::new` rejects 2026 and accepts 2024. |

I ran these constructor checks from a downstream crate in both modes. The permanent date regression also passed, including partial values, month and day zero, and a year outside the representable range.

**Claude — FIXED.** The Field repro now shows and hides its child under both fixed responsive and bound orientation. The same scenario passed for ButtonGroup and the InputGroup addon. I separately replaced one keyed row with two inside each group wrapper and verified the visible text after replacement. Both modes passed.

## D169

The control stores the modifier at mount, forwards it when it creates a row, and the concrete output root installs it in its own scope. Nested direct outputs compose their modifiers. The old range fault and FieldError exemption are gone. The placed-twice diagnostic and documented one-slot rule for positional joins remain.

All 14 active GUI restyle scenarios passed plain and cold. The nested component/each/show scenario retained the surviving node ID, applied the style to new boxes and ran three bindings on resizing three live boxes. Setups and unmounts stayed flat. A steady frame and a resize after hiding all boxes each ran zero bindings.

| Existing rows before append | Range expansion allocations | Plain frame allocations | Styled frame allocations | Difference |
|---:|---:|---:|---:|---:|
| 16 | 34 | 103 | 107 | 4 |
| 256 | 34 | 117 | 123 | 6 |
| 1,024 | 34 | 125 | 131 | 6 |

Each append ran the modifier once and recorded zero setups, unmounts and rerun bindings. For an independent negative control I disabled modifier application in a temporary copy of the measurement test. The test failed on zero calls where it required one. The original pre-fix Field and nested-range failures are also recorded in the round-three evidence. The measurements above came from the unmodified harness.

## D170 and setter checks

`Color` remains literal. The shared `unit` function maps NaN to zero and clamps finite values and infinities to the SDR range. I traced it through compositing, both mix paths, opacity and alpha, byte conversion, GPU packing, glyph foreground and chunk parameters. Hex constructs bounded byte-derived channels and opaque alpha. The floating-point colour constructors normalize their output. The CPU and GPU literal regressions passed in both modes, as did the in-range sRGB round-trip and reference-token tests.

I reran the baseline comparator with page coverage against the existing Vega rendering. All 23 Field and ButtonGroup demos met their committed baselines. FieldResponsive scored exactly 36.7. The recorded visual run scored 96/100 overall and exited 1 because that demo remains below the absolute threshold of 75.

The snapshots expose by-value setters for `Fonts::heading(Heading)`, `CalendarOptions::first_weekday(Option<u8>)`, `CalendarOptions::strings(Option<DateStrings>)` and `Popper::arrow(Option<(f32, f32)>)`. Heading-family resolution and calendar locale fallbacks have separate names.

## Gates

- `tools/check.sh` exited 0 and printed `check: PASS`.
- `python3 tools/score.py --release` exited 0 and printed `PASS  R8 public API snapshots`. The remaining release checks retain their separate status.
- `python3 tools/score.py --measure` completed 63 cases with zero gated increases and zero failed commands. It appended its normal measurement rows.

All builds used the shared target. I removed the temporary repro.

PASS
