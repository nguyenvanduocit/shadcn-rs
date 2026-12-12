# L2F-BASELINE r2 Claude verify

**Verdict: PASS.** The r1 IMPORTANT finding is fixed and the NIT is addressed.

## IMPORTANT 1 (an absolute box kept x 10 instead of 30): FIXED

I recreated the r1 repro unchanged. Command:
`SHADCN_RS_AGENT=L2F-BASELINE cargo test -p gui --features testing --test repro_l2f_baseline_claude -- --nocapture --test-threads=1`

Plain and with `GUI_COLD_CHECK=1` the output is the same:

```
Row text + C left 30: live C [30.0, 2.0, 5.0, 5.0] cold C [30.0, 2.0, 5.0, 5.0]   (r1: live 10.0)
Row none/append, Column none/text/append: live == cold
```

The repro file has been deleted.

## Outstanding work kept by every path (checked in the code)

- Changed children and `defer_to_parent` now share one collection, `collect_child_work` (`mod.rs:2239-2268`). The
  ordinary loop calls it at `mod.rs:2358` and `defer_to_parent` at `mod.rs:2283`.
- **Anchor moves** go to `node.move_anchor` (`mod.rs:2245-2248`). An unroutable one sets `reposition`.
- **Overflow deltas** are appended (`mod.rs:2266`).
- **Hoisted slots:** `place_slots` are appended (`mod.rs:2253`, `2261`).
- **`reposition`** is taken (`mod.rs:2252`) and ORed into the node (`mod.rs:2264`), so it is no longer cleared.
- **Out of flow:** a deferred out-of-flow child counts as `failed` (`mod.rs:2251`), so its containing block places it
  again.

## NIT (leaf baseline reads height): addressed

- `MeasureReads::baseline_reads_height` (`mod.rs:353`).
- `ALL` is true, and an undeclared `Measure::reads` returns `ALL` (`mod.rs:396-397`).
- `TEXT` and `WIDTH_ONLY` are false, and Image declares false (`layout/leaf.rs:265`).
- A leaf's flag comes from its declaration (`mod.rs:1515`). A typed row passes it up for stretched children (`mod.rs:1805`).

**PASS**
