# CMD-KEY round 1 Codex review

**Verdict: FIX**

## IMPORTANT

1. **A keyed option remounts when it crosses groups and changes its disabled flag in the same update.** The declaration key still identifies the outer virtual row at [primitives Command](../../crates/primitives/src/command.rs#L453). Inside that row, `dynamic_view` uses the entire cloned `CommandItem` as its key at [shadcn Command](../../crates/shadcn/src/command.rs#L534). A flag change swaps out the body and its option node. The repro starts with an enabled keyed `Same` option in the first group and an unkeyed `Same` peer. One signal update moves the keyed option to the second group and disables it. While both groups remain in view, the probe count changes from one mount and zero cleanups to two mounts and one cleanup, and the accessibility ID changes. The row body needs a lifetime that follows the declaration key while availability updates.

2. **A keyed footer option remounts on an unchanged declaration moving between groups.** The builder explicitly covers footer groups at [primitives Command](../../crates/primitives/src/command.rs#L105). The footer uses one `dynamic_view` keyed by the tail records and source sections, and rebuilds the entire footer at [shadcn Command](../../crates/shadcn/src/command.rs#L472). The repro holds a Combobox open with no main rows, a fixed option in each footer group, and a keyed `Moving` option. It moves `Moving` from the first footer group to the second without changing the declaration or search. The recorded body count changes from one mount and zero cleanups to two mounts and one cleanup, and the accessibility ID changes.

3. **Repeated author keys can send the active descendant to a different option from the keyboard target.** Both declarations receive the same row key at [primitives Command](../../crates/primitives/src/command.rs#L454). GUI's keyed reconciliation renders duplicate occurrences and reports them, but Command uses only `(footer, row_key)` for the `NodeRef` at [option registration](../../crates/primitives/src/command.rs#L893) and [active-descendant lookup](../../crates/primitives/src/command.rs#L937). The repro gives `Alpha` and `Beta` key 9 in two groups of a Command. End targets Beta, yet the search field exposes Alpha's ID. Home exposes Alpha's ID as expected. GUI warned that multiple live nodes carried the same `NodeRef` and chose the first. Preserve distinct accessibility targets for duplicate occurrences while retaining the duplicate-key diagnostic.

## Other checks

- An unkeyed flip from disabled to enabled can take the existing enabled peer's occurrence and accessibility ID. The repro enables the earlier of two same-value declarations. The earlier declaration acquires occurrence zero, and the untouched later declaration gets a new ID. This follows the specified fallback once the declarations become equal. Stable identity across that transition requires an author key and depends on finding 1.
- **PLAUSIBLE** The string tag separates the keyed and fallback hash inputs at [flattening](../../crates/primitives/src/command.rs#L454) and [occurrence hashing](../../crates/primitives/src/command.rs#L509). Their 64-bit outputs share the same key space. A cross-domain hash collision would reach the same aliasing path as finding 3. No such collision was reproduced.
- The worker repro used 20,003 rows, with a keyed and an unkeyed `Keep` in the first group. The search narrowed the list to two options and clearing restored 20,003. The two option IDs stayed distinct and stable at both worker deliveries. The new hashes and occurrence bookkeeping run in `flatten_into`. The virtual key callback still indexes a precomputed item key in constant time at [shadcn Command](../../crates/shadcn/src/command.rs#L459) and [FlatRows::key](../../crates/primitives/src/command.rs#L278). I found no new panic path or selection-value rewrite in the changed code.
- `CommandItem::key(ElementKey)` matches the builder style of [TableRow::key](../../crates/shadcn/src/table.rs#L148) and uses GUI's public key type. The [seeded scenario](../../crates/shadcn/tests/slice.rs#L815) checks mounts, cleanups, option IDs, group and rank at each swap. The handoff records a failing key-ignored variant. I ran the existing generator on the review tree. Its inputs have unique author keys and fixed flags and stay in the main list, so it does not cover the three findings.

## Reproduction and output

I added and ran a standalone review test target, `crates/shadcn/tests/repro_cmd_key_review.rs`, then removed it. It used `Scenario::measuring`, a run-once mount/cleanup probe for findings 1 and 2, and IDs and relationships read from the real AccessKit tree. The test steps are described above.

```sh
SHADCN_RS_AGENT=CMD-KEY-REVIEW-CODEX cargo test -p shadcn --test repro_cmd_key_review -- --nocapture --test-threads=1
SHADCN_RS_AGENT=CMD-KEY-REVIEW-CODEX GUI_COLD_CHECK=1 cargo test -p shadcn --test repro_cmd_key_review -- --nocapture --test-threads=1
```

Both commands exited 101 with the same results. Output excerpt with the assertion payloads follows.

```text
keyed disabled flip: #85899345921 -> #176093659137, (2, 1)
  left: (#176093659137, (2, 1))
 right: (#85899345921, (1, 0))
keyed footer move: #81604378625 -> #180388626433, (2, 1)
  left: (#180388626433, (2, 1))
 right: (#81604378625, (1, 0))
(key, active descendant, target): [(End, Some(#60129542145), Some(#94489280513)), (Home, Some(#60129542145), Some(#60129542145))]
unkeyed enabled occurrence zero migrated: FullNodeId(TreeIndex(0), #103079215105) -> [FullNodeId(TreeIndex(0), #103079215105), FullNodeId(TreeIndex(0), #128849018881)]
query "keep": size 2, IDs [#60129542145, #77309411329]
query "": size 20003, IDs [#60129542145, #77309411329]
test result: FAILED. 2 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out
```

```sh
SHADCN_RS_AGENT=CMD-KEY-REVIEW-CODEX cargo test -p shadcn --test slice command_groups_
SHADCN_RS_AGENT=CMD-KEY-REVIEW-CODEX GUI_COLD_CHECK=1 cargo test -p shadcn --test slice command_groups_
```

Both commands exited 0.

```text
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 26 filtered out
```

## Round 2

**Verdict: PASS**

All three round-one findings reproduced as passing assertions after D283. The plain and cold repros produced the same output.

| Finding | Status | Observed output in both modes |
| --- | --- | --- |
| 1. Keyed cross-group move with disabled flip | **FIXED** | `keyed disabled flip: #85899345921 -> #85899345921, (1, 0)` |
| 2. Cross-group move of an unchanged keyed footer option | **FIXED** | `keyed footer move: #81604378625 -> #81604378625, (1, 0)` |
| 3. Active descendant with repeated author keys | **FIXED** | `End, Some(#94489280513), Some(#94489280513)` (active descendant and Beta's option ID). `Home, Some(#60129542145), Some(#60129542145)` (active descendant and Alpha's option ID). |

I recreated the three standalone tests in `crates/shadcn/tests/repro_cmd_key_review.rs` and removed the file after the runs. The two lifetime probes reported one mount and zero cleanups. For finding 3 the repro matched the field's active descendant against the ID of the option End moved to, then checked Home the same way.

Each command below ran with `SHADCN_RS_AGENT=CMD-KEY-REVIEW-CODEX` in both plain mode and with `GUI_COLD_CHECK=1`. All eight invocations exited 0.

| Command | Plain | Cold |
| --- | --- | --- |
| `cargo test -p shadcn --test repro_cmd_key_review -- --nocapture --test-threads=1` | 3 passed, 0 failed | 3 passed, 0 failed |
| `cargo test -p shadcn --test slice command_groups_` | 8 passed, 0 failed | 8 passed, 0 failed |
| `cargo test -p primitives --lib duplicate_command_values_keep_distinct_keys_through_filtering` | 1 passed, 0 failed | 1 passed, 0 failed |
| `cargo test -p primitives --test select_lists a_command_walks_a_virtual_list_by_data_and_picks -- --exact` | 1 passed, 0 failed | 1 passed, 0 failed |

The slice filter included the four permanent repros (keyed disabled flip, keyed footer move, repeated author key, and unkeyed disabled flip), the issue 759 scenario, and the seed-759 generator.
