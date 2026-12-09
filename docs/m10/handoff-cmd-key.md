# CMD-KEY round 1

D282 issue 759 fixes the lifetime of a Command or Combobox option that
moves across groups while it stays in the built window. Primitives owns
the declaration-to-row key. The virtual window still reads keys in constant
time and filtering does one key calculation per match, including on the
worker used for large lists.

Use `CommandItem::new("Same").key(id)` with a stable `gui::ElementKey` unique
across the groups of a list. Keyed rows use a separate hash domain. Unkeyed
rows use occurrence order among declarations with equal value, disabled
flag and null flag. Keyed declarations do not consume fallback occurrences.
Search and selection still use the value. D278 group membership, option
rank and padding can update as the same row moves under its window parent.
The API snapshot records the new field and builder.

Before the fix, `crates/primitives/src/command.rs:440-441` at `65a143b3`
assigned the enabled and disabled duplicates keys by their occurrence among
all equal values. After the move, each retained key pointed to the other
declaration. The item body dynamically rebuilds when its declaration changes
(`crates/shadcn/src/command.rs:532-550`), so the enabled body mounted on the
other row and the original body cleaned up. The new key assignment is at
`crates/primitives/src/command.rs:453-467`. Command passes these keys to
`virtual_each_in` at `crates/shadcn/src/command.rs:459-465`. Combobox mounts
the same list at `crates/shadcn/src/combobox.rs:435`.

## Verification

The unkeyed regression in `crates/shadcn/tests/slice.rs:743` failed before
the fix in both plain and cold runs, with 2 mounts and 1 cleanup against
the expected 1 mount and 0 cleanups. It now also verifies the retained
accessibility ID.

The GUI structure and window generators do not construct Command or
Combobox declarations. The new slice generator at
`crates/shadcn/tests/slice.rs:815` uses seed 759 and makes 16 cross-group
swaps of six keyed options with the same value. It compares live
accessibility IDs with their initial IDs and checks group labels and ranks
against the model order. Its lifetime oracle requires 6 mounts and 0
cleanups after each edit. With the builder present and the flattener still
ignoring declaration keys, the first swap produced 8 mounts and 2 cleanups.

| Filtered command | Plain | With `GUI_COLD_CHECK=1` |
| --- | --- | --- |
| `cargo test -p shadcn --test slice command_groups_` | 4 passed | 4 passed |
| `cargo test -p primitives --lib duplicate_command_values_keep_distinct_keys_through_filtering` | 1 passed | 1 passed |

All Cargo invocations used `SHADCN_RS_AGENT=CMD-KEY`. Scoped
`tools/check.sh` passed, including workspace compilation, Clippy, format,
pinned API snapshots and scoreboard ratchets. The scoreboard emitted its
shared engine-debt warning. The peer research is in
[`docs/research-2026-12-09-cmd-key.md`](../research-2026-12-09-cmd-key.md).

## Round 2

D283 supersedes the round 1 fallback. Primitives counts occurrences in
source order before filtering, using the author key when supplied and the
value otherwise. The flags can change without changing the key. Repeated
author keys receive distinct row keys and node references by occurrence.
Flattening records the first ambiguity. The UI list emits a diagnostic
through the frame report when it publishes a new sections snapshot. Search
edits on that snapshot keep the same report count.
[`crates/primitives/src/command.rs:454`](../../crates/primitives/src/command.rs#L454)

Command and Combobox now share the item body between the virtual window and
the keyed footer. The row callback receives a snapshot when the body mounts,
and a change to value or null rebuilds it. The live disabled computed controls
opacity, accent, accessibility, hover and click. Main and footer use separate
keyed parents. A move between them ends the old row's lifetime and mounts
the new row. The GUI and primitives API snapshots record the diagnostic
helper and row accessors.
[`crates/shadcn/src/command.rs:469`](../../crates/shadcn/src/command.rs#L469)
[`crates/primitives/src/command.rs:943`](../../crates/primitives/src/command.rs#L943)

The four permanent reviewer repros failed against round 1.

| Repro | Round 1 failure |
| --- | --- |
| Keyed cross-group move with disabled flip | 4 mounts and 1 cleanup instead of 3 and 0 |
| Keyed footer cross-group move | 6 mounts and 3 cleanups instead of 3 and 0 |
| Repeated author key | End targeted Beta but the active descendant named Alpha |
| Unkeyed disabled flip | The unchanged peer acquired the first occurrence's ID |

Issue 759 now checks that the first `Same` occurrence keeps its accessibility
ID, records one mount and zero cleanups, and emits an ambiguity diagnostic.
The seed-759 generator runs 24 edits across both keyed parents. It includes
keyed and unkeyed duplicates, disabled flips, search filters, cross-group
moves and transfers between main and footer. Its independent model checks
the live option order, groups, disabled state, retained IDs and lifetime
deltas. The whole-item body comparison variant failed after the first
disabled flip when the option ID changed. The author-key-only node reference
variant failed when End named the wrong duplicate. Both variants were
reverted.
[`crates/shadcn/tests/slice.rs:1058`](../../crates/shadcn/tests/slice.rs#L1058)

| Filtered command | Plain | With `GUI_COLD_CHECK=1` |
| --- | --- | --- |
| `cargo test -p shadcn --test slice command_groups_` | 8 passed | 8 passed |
| `cargo test -p primitives --lib duplicate_command_values_keep_distinct_keys_through_filtering` | 1 passed | 1 passed |
| `cargo test -p primitives --test select_lists a_command_walks_a_virtual_list_by_data_and_picks -- --exact` | 1 passed | 1 passed |

All Cargo invocations used `SHADCN_RS_AGENT=CMD-KEY`. The release library
check passed with warnings from existing GUI code.

Scoped `tools/check.sh` passed workspace compilation, formatting, generic
edge scanning, pinned API snapshots and fixtures, the motion and doctest
checks, primitives and shadcn Clippy, and the scoreboard ratchets. It
exited 1 because GUI all-target Clippy could not compile the separate
Backdrop review fixture. On retry the fixture compiled far enough to hit
the repository's denied `expect_used`, `as_conversions` and
`arithmetic_side_effects` lints. Issue 779 tracks the fixture. GUI
library-only Clippy passed.
[`crates/gui/tests/backdrop_review_repro.rs`](../../crates/gui/tests/backdrop_review_repro.rs)
