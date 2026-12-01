# K8 round 2: fix brief (engine lane, cap 3)

Round 1 failed both reviews:
- Claude: `docs/m10/k8-r1-claude.md`, 2 IMPORTANT;
- Codex: `docs/m10/k8-r1-codex.md`, 3 IMPORTANT.

Read both. Every finding has a repro. Rebuild each repro as a real test that fails first, then fix the code. Every test runs plain and with `GUI_COLD_CHECK=1`.

## Fix

1. **A restyle on a range root poisons the root** (Claude I1). `component.rs:2202-2207` raises the D153 fault with `engine::go_on`, so the unwind reaches `Root::resolve`, which poisons the root, and the app remounts every turn.
   - Route the fault through `contain(failed, parent, Fault::..)`, the way a setup panic is routed. Only the owning slot is affected.
   - The test: a stateful sibling keeps setups at 1, the fault names the component, and the sibling's text stays drawn.
2. **A decorated window does not retry a first-mount panic** (Codex 1). The retry escalates only when the failing child's parent has no parent (`component.rs:2152`). Under `decorate`, the app is the `content` child, so the failure is contained in that slot and is never retried.
   - Make "the app body panicked at first mount" retry on the next turn whatever the wrapper is. For example, the retry belongs to the app body's own slot, not to "a root without a parent".
   - The test uses the real `decorate` wrapper: `(first frame empty, calls, mounted) == (true, 2, true)`.
3. **D155 decorative rows** (Codex 2). `layout/write.rs:703` recognizes only four roles. Any explicitly authored non-item role is decorative.
   - The test: a `Role::Note` row with `item_position == None` raises no fault.
   - Keep the test of the implicit-div fallback.
4. **A faulted row publishes two options** (Codex 3). The fallback at `layout/write.rs:736-745` demotes only the outermost targets, and a nested option keeps its role (`access.rs:925-929`).
   - While a row is faulted, every item role inside it reports Generic, so each index announces one item.
   - Exercise a nested descendant in both the fault step and the recovery step.
5. **Root-migration misses** (Claude I2), D158.
   - Migrate by hand the 6 failing `crates/gui/tests/shown_frames.rs` tests. Then migrate the tests that now pass without testing anything:
     - `shown_frames::a_click_queued_under_a_picks_the_span_a_showed`;
     - `interaction.rs:261` `a_handle_a_render_makes_starts_as_its_node_is`;
     - `dispatch_turn.rs:241` `a_hooks_panic_before_a_renders_stays_first`.
   - Each must exercise its branch again. Show it by breaking the code under test once.
   - Grep all of `crates/*/tests` and in-crate tests for root and setup bodies that read `.get()` and expect the value to change later. Fix the ones you find, and list them in the report.
   - The machine check is SNAPSHOT-READ (D158), which runs after this round. K8 closes only when it finds nothing.
6. **Control-declaration stimulus** (Codex NIT). The stimulus in `component/control/tests.rs:1026` got narrower. If a run-once way to insert a control beside existing siblings remains, through `dynamic_view` or `each`, restore that stimulus.

## Generators

Each hole that review found becomes a generator edit, in structure/identity and in list/a11y:
- a restyle on a range root inside a live tree;
- a first-mount panic under a wrapper;
- random explicit roles on virtual rows, item and non-item;
- nested item roles inside a faulted row.

Show that a broken variant fails each new step.

## Run

Run each of these plain and cold:
- the touched test targets;
- `--test shown_frames`, `interaction`, `dispatch_turn`;
- the `layout` and `access` lib tests;
- `tools/check.sh`;
- `score.py --flows --measure`.

Add a "Round 2" section to `docs/m10/k8-r1-report.md`. Don't commit.
