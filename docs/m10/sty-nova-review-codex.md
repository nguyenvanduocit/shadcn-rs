# STY-NOVA r1 independent review

**Verdict — IMPORTANT findings (3).**

1. **Mounting select options exceeds both binding budgets by three.** I ran the release `slice_measure` binary with `slice_options_mount --ignored --nocapture`, plain and with `GUI_COLD_CHECK=1`. The harness at `crates/shadcn/tests/slice_measure.rs:175` adds options to an already mounted closed select. Both runs recorded **4,005** bindings for 1,000 options and **40,005** for 10,000, against the required 4,002 and 40,002. Both had zero setups and unmounts. The excess is constant across these workloads. The row preset at `crates/shadcn/src/select.rs:376` supplies three bound getters for padding, gap and radius. The first mounted user evaluates the shared preset, and `Writes::capture` counts each bound getter at `crates/gui/src/value.rs:1153`. The harness itself exits successfully because it prints the totals for the scoreboard to judge.

2. **A narrow Nova select opens a popup 16 px narrower than React’s minimum.** In a 320 × 200 scenario I mounted an 80 px trigger with one short option, opened it with `default_open(true)`, and switched from Vega to Nova. The visible `select-content` kept its node ID with zero setups and unmounts. Its measured border box was **128 px** wide in Nova. The assertion that it be at least 144 px failed plain and cold. `content_box` sets a fixed 128 px minimum at `crates/shadcn/src/select.rs:410`. The pinned Nova sheet specifies `min-w-36` (144 px) on `.cn-select-content` at `apps/v4/registry/styles/style-nova.css:1020`. The 192 px trigger in the scored SelectDemo masks this difference.

3. **Small avatar fallback initials miss both their size and their foreground colour.** I mounted `avatar_sized(AvatarSize::Sm, |p| p.fallback("AB"))` inside a div, selected Nova, and inspected the resolved text in light and dark schemes. The initials rendered at **16 px in black** in both. The small-size assertion expected 12 px and failed plain and cold. The resolved muted foreground was approximately 0.452 per RGB channel in light mode and 0.630 in dark mode. `AvatarParts::fallback_with` sets the muted background and inserts the initials with inherited typography at `crates/shadcn/src/avatar.rs:155`. React applies `text-xs` to small fallback initials at `apps/v4/registry/bases/radix/ui/avatar.tsx:51` and `text-muted-foreground` at `apps/v4/registry/styles/style-nova.css:79`.

The existing select, avatar, input-group and Nova unit scenarios passed plain and cold. The focused input and textarea probes preserved typed text and selection through the style switch and read-only toggle, blocked typing, the paste shortcut and IME commit while locked, and accepted an IME replacement after unlocking. I compared the existing Vega light capture with its per-demo floors for SelectDemo (100), InputGroupWithSpinner (94.7), FieldDemo (98.6) and AvatarDemo (0). All four matched. The temporary PoC was removed after both modes reproduced the two visual findings.

## Round 2

**Verdict — PASS.** The round-one repros produced the following results both plain and with `GUI_COLD_CHECK=1`. The cold runs included debug builds for all three findings.

| Round-one finding | Status | Observed result |
|---|---|---|
| 1. Select option mount bindings | FIXED under D190 | `slice_options_mount` measured 4,005 bindings at 1,000 options and 40,005 at 10,000. The delta was exactly 36,000. Both workloads recorded 0 setups and 0 unmounts. D190 accepts the three first-use bindings. |
| 2. Open select popup width | FIXED | With an 80 px trigger and one short option, the open popup measured 144 px in Vega and Nova, 128 px with the Mira minimum applied to Nova, then 144 px on returning to Nova. It stayed visible and kept its node ID, with 0 setups and 0 unmounts across switches. |
| 3. Small avatar fallback initials | FIXED | The resolved text for `AB` measured 12 px in both schemes and exactly matched each palette’s muted foreground. Its RGB channels were approximately 0.452 in light mode and 0.630 in dark mode, with alpha 1 in both. |

The temporary PoC was removed after verification.
