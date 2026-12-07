# K4f budgets: devtools events and binding reasons

D048, amended by D054 after the architect's D049-D053 (`docs/m10/arch-k4f.md`).

Owner: performance-dx-lead. Inputs: `docs/research-2026-11-27-k4f.md` ("Bounded memory", open question 6),
`docs/m10/k4f-test-plan.md`, B0 (`docs/baseline-2026-11-24.md`), D045 (the K4d gate pattern).
Not measured: the code does not exist yet and the machine load was 29.8/23.4/19.8 on 10 CPUs (2026-11-27 15:58).

## (a) Detail caps

One cap of 1,024 shared by row events and binding events is replaced by two caps, per root per frame:

| Constant | Value | What it holds in detail |
|---|---|---|
| `STRUCTURE_EVENTS_PER_FRAME` | 512 | mount, unmount, move, leave, revive, duplicate key (and hide/show if the architect adds them) |
| `BIND_EVENTS_PER_FRAME` | 128 | binding runs with their reason |

Past either cap only counters grow, and the report prints "… N more" with the exact count per kind. The
per-callsite binding table (Flutter's `_ElementLocationStatsTracker` shape) is always exact.

Why: a windowed list jump replaces the window. On a 1080p window with 24 px rows and overscan, that is
about 100 to 300 mounts and unmounts. With five bindings per row, a shared 1,024 cap would be used up by binding
events, and the mounts the user asked about would be lost. 512 covers twice the worst window replace. Binding
detail is the less useful view because the per-site table answers "what keeps binding". A cap of 1,024 would
double the worst-case memory and buys no use case.

The caps are crate constants. Tests (the events referee) may raise them through a `pub(crate)` override. No
public knob or `events --cap` command until a real caller needs one.

## (b) Release builds

Record in every build when a devtools session or an attached window has the trace on. Do not add a
`cfg(debug_assertions)` gate or a Cargo feature. ADR-0010 attaches in any build. Release-only perf and
ordering bugs are the main reason to attach. Off costs one predictable branch per site, so a feature flag would add
a build matrix with no measurable payoff. Revisit only if gate 5 below fails and hoisting the flag cannot fix it.

## (c) Budgets the tests enforce

1. **Off, exact.** A steady frame allocates 0 times and 0 bytes. A commit of unchanged rows allocates 0, using the
   pattern in `control/tests.rs:516`. A binding run allocates exactly what it does today. The bound is equality,
   not a tolerance. A broken variant that allocates when off must fail the test.
2. **On, steady frame with nothing changing:** 0 allocations after warm-up.
3. **On, frames with events:** recording allocates 0 after `2 × LOG_FRAMES` frames of a repeating workload. To get
   this, event storage is recycled. When `FrameLog` evicts a report, its event buffers go back to the recorder.
   Key text goes into a per-frame arena that also keeps its capacity. Payoff: `counters` reports allocations per
   frame, and it must not count the devtools' own allocations. Flutter's tracker allocates nothing after
   warm-up for the same reason. Test: 10,000 frames of windowed-list scrolling. `held_bytes` at frame 10,000
   equals its value at frame 240.
4. **Bytes on:** `size_of::<Event>() <= 48`, enforced by a const assert. Key text lives in a per-frame arena,
   and events refer to it by range. Key text is cut at 64 bytes and ends with "…". The reason is the pair
   `Why::Signal { dep, source }` (D052), inline, with no arena. Detail for one root and one frame, at both caps, is
   at most 64 KiB. The worst-case log is therefore 120 × 64 KiB = 7.5 MiB per root, and `held_bytes` counts all of
   it. The test fills both caps, takes `held_bytes` of that one frame, and asserts it is no more than 65,536.
5. **Million rows:** with events on, scroll the stress scenes over 10,000, 1,000,000 and 10,000,000 rows with the
   same window. Per-frame event counts, held bytes and the per-site table length must be the same at all three
   sizes. There is no live join of scopes to `NodeId`s (D049). Printing resolves a scope only for the events it
   prints, so `events` and `why` cost at most the logged events, never the rows.
6. **Reason hooks in the reactive core (D052), both observe-only:**
   - `check_dirty` (`reactive/runtime.rs:2186`) records only when `dirty` first becomes true.
   - `shallow_propagate` (`runtime.rs:1518`) records only inside the branch that already marks a sub DIRTY. It
     reads the flag once per call, into a local before the loop, from the `&mut self` it already holds. That costs
     no TLS access and adds no branch to links that are not marked.

   With the flag on, each marked sub gets one fixed-size write into storage the node already has. It does not
   push to a `Vec`, insert into a map or touch another node. This site fits the gate on three conditions:
   - **(i) Storage is per node, not the runtime's one check slot.** One `shallow_propagate` marks many subs before
     any of them is checked, so a single slot would give every sub except the last the wrong reason (class 16
     shape). The runtime slot stays for the `check_dirty` result only.
   - **(ii) `Node` does not grow.** `size_of::<Node>()` is const-asserted to equal its value before K4f. The reason
     fits in existing padding or an existing word, for example a `u32` arena index next to `flush_runs`. It is not
     a new `usize`, because reactive nodes scale with rows and store items.
   - **(iii) Fan-out test.** `tests/reactive_alloc.rs` gains a case where one computed has 100,000 subscribers and
     changes. It allocates 0 with the flag off and 0 with it on, and the oracle (10,000 seeded graphs) passes with
     the flag on and off. The gui crate has no `propagate` bench, so none is required. The page instruction gate
     and the 1M/10M stress scenes cover the cost. Add a microbench only if a page shows SLOWER and the cause has to
     be pinned on this site.

   When the flag is off, gate 1 and the bench instruction gate cover both sites.

## (d) Bench evidence (quiet machine: 1-minute load below 10 on 10 CPUs, release, light scheme, all 85 B0 pages)

- **Before:** run `crates/shadcn/bench.sh` on the live tree after K4d and K4e land and before any K4f code. Do
  not compare with the committed B0, because it predates K4a to K4g. Also run both CI stress lines (`--cold` and
  plain) and record the frame times of the 1M and 10M list scenes.
- **After, events off:** run `bench.sh --prev`. The gate is no SLOWER page, so instructions stay within B0's
  noise (8% of the base + 3,000), and allocations and bytes are +0 on every page. Both stress lines pass.
- **After, events on:** K4f adds `--events` to `docs --bench` and the stress example. The trace is on and
  events are recorded. Compare with the after-off run (`--baseline=`). Gate: allocations +0 on every page (budget 2
  and 3), and instructions at most +5% on every page. Report the median and worst page with numbers. Observer
  effect is the payoff: a frame measured while attached must be representative. The 1M and 10M list scenes keep the
  frame budget they meet with events off.
- Every claim gives the workload, the machine, the load, the build settings and the numbers.

`bench.sh` writes to `/tmp/shadcn-bench…`, which breaks the repo's no-`/tmp` rule (issue filed). Its output
moves under `target/` once K4d's A/B (D045, which uses the `/tmp` prev run) is done, and K4f's before run
uses the new location.

## DX review of the planned API

1. **No owned data per event.** Key text as a `String` per event would allocate on every event and break budget
   3. Instead, `report.events()` yields `EventRef<'_>` with `.key() -> &str` and `.why() -> Why`, where
   `Why::Signal { dep, source }` is `Copy` (D052). There is no `roots()` (D049): the scope is resolved to
   `@PATH` when an event is printed.
2. **"… N more" must name the counts per kind**, for example `… 212 more: 101 mount, 101 unmount, 10 move`, and not
   only a total. Otherwise the reader cannot tell what the cap hid.
3. **`why SEL` past the cap** answers "mounted in frame F (detail past cap; 340 mounts that frame)". It must not
   say "no record".
4. **Component authors see nothing new.** `each`'s `K` already requires `Debug`. No author-facing signature changes,
   and the devtools types stay out of `crates/primitives` and `crates/shadcn`.
