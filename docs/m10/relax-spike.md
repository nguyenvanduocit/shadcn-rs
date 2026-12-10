# RELAX-SPIKE (D338)

Goal: can a shadcn-rs demo run under makepad/relax on macOS, and does a UI edit patch live with state kept.

Superseded by D339 (owner, 2026-12-11): relax is dropped; the checkout and cache are removed. Kept as a record.

Status: done (2026-12-11). Verdict: **not usable on our stack yet**; the docs demo stops before its first
frame on a relax compiler bug. Re-try when relax moves past it (one command, below).

Setup: relax `main` cloned to `references/relax` (not committed), macOS arm64.

## How to run it

```sh
# build relax with the real cargo (not our Forge cargo, see finding 1)
cd references/relax && SHADCN_RS_PLAIN_CARGO=1 cargo build --release -p relax-runner --bin relax
# run the docs demo (--allow-c: libproc is built with bindgen)
cd ../.. && references/relax/target/release/relax run --allow-c shadcn --example docs
```

Its cache goes to `target/relax` (857 MB after one run; `relax clean` removes it).

## Findings

1. **Forge breaks relax's own build.** Built through `tools/bin/cargo`, the binary links with
   `ld: duplicate symbol '___forge_asm_…'` across relax-compiler codegen units and panics at start:
   `no host is linked into this binary` (`references/relax/tools/run/runner/src/lib.rs:283`); the
   `__DATA,__relax_host` registration of `linked_host!` (`lib.rs:139`) is lost. Built with the real cargo
   it starts (2 min 21 s, `-j 4`). Third-party tool, outside our workspace: D236 is not touched.
2. **C dependency.** Without `--allow-c` relax stops: `libproc` 0.15.0 needs bindgen. With it, it goes on.
3. **Type check of our code passes.** `app check: 7 of 7 app crates checked (21501 body owners,
   66160 item defs), 0 errors`. Dependencies show relax gaps that do not block the run (lazy compile):
   `fearless_simd` NEON intrinsics missing (`vqtbx1q_u8`, `vcntq_u8`, … E0425), `icu_locale_core`
   macro `subtag` not found, `roxmltree` E0491. Some of these sit on the text path (parley → fearless_simd)
   and would fail if reached.
4. **Blocker: a relax codegen bug on the UI thread.** At t≈90 s:
   `compile error in glue4<closure#353>: …/std/core/clone.rs:1:1: Clone shim: field type
   ModalRoot<DialogProps> has no Clone impl`, parked on thread `gui ui`. `ModalRoot`
   (`crates/shadcn/src/dialog.rs:215`) is not `Clone` by design and rustc builds the same code; relax
   builds a `Clone` shim for a closure that captures it, which rustc only does when every capture is
   `Clone`. So no window, no first frame, nothing to patch. This is relax's bug, not ours: we do not
   change `dialog.rs` for it (D338: no code changes to suit relax).
5. **Inspect socket.** `relax inspect <pid> panics`, as the parked-error message suggests, answered
   `no running app` for the run's pid, so the "fix and resume" path could not be tried.
6. **Cost.** Boot to the parked error ≈ 90 s cold with machine load ~7–12 on 10 CPUs; RSS ~4.2 GB before
   settle, 3.4 GB after.

## What would change the verdict

- Relax fixes the closure `Clone` shim (finding 4) and the NEON intrinsics fearless_simd uses (finding 3).
  Then re-run the two commands above and try: edit a style in one component, save, see it patch with the
  page state kept.
- Reporting finding 4 upstream (makepad/relax) is the owner's call: it is outward-facing.

Until then the run-edit-see loop stays `cargo run -p shadcn --example docs -- --serve` plus the devtools
(`--attach`), which is rustc-built and is the evidence anyway.
