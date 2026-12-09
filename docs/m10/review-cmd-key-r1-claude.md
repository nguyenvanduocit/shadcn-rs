# CMD-KEY round 1 Claude review

**Verdict: FIX** (saved by the orchestrator from the reviewer's reply; the reviewer could not write files).

## IMPORTANT

1. **Disabling one of several unkeyed equal-valued options moves its mounted body and accessibility id onto a
   different, unchanged option** (class 8, identity across change; a regression of r1). `crates/primitives/src/command.rs:462-466`
   keys an unkeyed row by its occurrence of `(value, disabled, null)` (`occurrence_key`, line 509). Two unkeyed "Same", A in
   First (K0) and B in Second (K1): disabling A gives A a new tuple, and B becomes occurrence 0 of the enabled tuple, so B
   takes K0. `virtual_each_in` (`crates/shadcn/src/command.rs:459-465`) sees K0 move to B's row and K1 vanish; the body's
   `dynamic_view` (`command.rs:534-550`) keeps A's body for B (same declaration as A had), and B's own body is cleaned up.
   With N equal options, disabling the first shifts every later one onto its predecessor's body.

   Repro (temporary `crates/shadcn/tests/repro_cmd_key_claude.rs`, deleted):
   `SHADCN_RS_AGENT=CMD-KEY-REVIEW-CLAUDE cargo test -p shadcn --test repro_cmd_key_claude -- --nocapture --test-threads=1`

   ```
   keyed=false pair=true
     before=[("First", "Same build 1", #68719476737), ("Second", "Same build 2", #111669149697)]
     after =[("First", "Same build 3", #137438953473), ("Second", "Same build 1", #68719476737)]
     "unchanged second declaration now draws \"Same build 1\" (was \"Same build 2\")",
     "unchanged second declaration changed its accessibility id",
   keyed=true pair=true
     before=[("First", "Same build 1", #68719476737), ("Second", "Same build 2", #111669149697)]
     after =[("First", "Same build 3", #128849018881), ("Second", "Same build 2", #111669149697)]   <- second kept
   ```

   Root cause: the fallback identity is built from fields ordinary edits change; any occurrence rule over them swaps one
   ambiguous edit for another. Needs an architect decision (taken: D283).

## NIT

1. The seeded test (`crates/shadcn/tests/slice.rs:815`) covers only keyed same-value swaps: no unkeyed rows, flag flips,
   filters, worker path or cold check of its own. Finding 1 is that hole; make it a generator edit.
2. Duplicate author keys share one `NodeRef` (`crates/primitives/src/command.rs:943-944`), so the active descendant can name
   the wrong duplicate (code reading only).

## Probed with no finding

Hash domains (prefix-free strings, fixed `DefaultHasher` keys); filtering and the worker path; no per-row work added to the
virtual window; no new panics; `key(ElementKey)` matches `Element::key`.

## Out of scope (filed by the reviewer)

Flipping `disabled` or `null` on any option rebuilds the item body and changes its accessibility id, because the body's
`dynamic_view` is keyed by the whole `CommandItem` (`crates/shadcn/src/command.rs:534-550`).

## Tests run

`cargo test -p shadcn --test slice command_groups_`: 4 passed plain and cold. `cargo test -p primitives --lib
duplicate_command_values_keep_distinct_keys_through_filtering`: 1 passed.

## Round 2 (verify only)

**Verdict: PASS.** The round-1 repro, rebuilt stricter (every option keeps group, body-build serial and accessibility id; only
the first becomes disabled; no new body), passed plain and with `GUI_COLD_CHECK=1`: keyed pair flip, unkeyed pair flip,
unkeyed four-row cascade, and three options under one repeated author key (3 distinct, stable ids). The repro file was
deleted. `cargo test -p shadcn --test slice command_groups_`: 8 of 8 plain and 8 of 8 cold.

| Round-1 finding | Status |
| --- | --- |
| IMPORTANT 1: an unkeyed disabled flip moved body and id onto the peer | FIXED (`command_groups_unkeyed_disabled_flip_keeps_both_occurrences`, slice.rs:912) |
| NIT 1: seeded test skipped the unkeyed path | FIXED (`command_groups_seeded_occurrences_match_their_lifetimes`, slice.rs:1056: keyed and unkeyed duplicates, a repeated key, disabled flips, filters, footer rows) |
| NIT 2: repeated author keys shared one `NodeRef` | FIXED (`command_groups_repeated_key_names_the_keyboard_target`) |
| Issue 773: a flag flip rebuilt the body and changed the id | FIXED (keyed and unkeyed keep id and body; the node reports disabled) |
