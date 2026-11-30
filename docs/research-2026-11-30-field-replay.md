# Field replay

ADR-0040 assigns replay to `gui`. The workload is a session of up to 32 MB, with external inputs played from the app's setup. The first different frame or incident falsifies equivalence.

- rr and ReVirt put each asynchronous input at its original execution point. This is the rule behind the existing grant and mail observations. Keep the file's order when timestamps overlap. See `docs/m10/research-scroll.md:63-70`.
- Burin's replay tests document a missing tree rebuild and events that do nothing. Start from the app factory and reuse the existing compositor routing. See `references/burin/tests/l5_record_replay.rs:1-7`.
- Rune's determinism notes call for comparing a state hash at every frame. Compare the recorded digest to a freshly computed one at the matching observation. See `references/rune/research/14-research-determinism-verification.md:145-152`.

The refx search for replay and shrinking found schedulers and state walks. For minimization use the chunk-complement algorithm specified in ADR-0040, with the original incident signature as the predicate. The schedule-free candidate needs the same predicate as every later candidate.
