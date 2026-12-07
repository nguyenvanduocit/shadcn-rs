# K4a fix round 3: the last round under cap 3

Round-2 results:
- Both kept verifiers found all round-1 findings FIXED.
- Both fresh hunters returned FAIL, each with repros that ran:
  - Opus: /tmp/m10/k4a-opus-r2.md.
  - Codex: paseo 40c32a8a-4d0e-485f-a56a-dd905b40cb31, get_agent_activity limit 1. Its repro is copied below.

FIRST STEP: make every repro below a permanent test and show it failing.

## A. The implicit box drops its owner's placement (Opus 1 and Codex 1, same root cause, systemic)
A component whose root is a control node is resolved into `boxed(ctl, &range)` (component.rs ~2480-2532, ~2251/2297). That makes a bare div with no key, so `Element::seg` gives it `Index(position)`.

This loses the component's own key or fixed slot (`i.key`, from `chain.place` or `static_key`). The same gap exists in expand's control arm for layers and paragraph inlines (~2562).

Effect: these paths change when they should not:
- an unkeyed component beside an opening branch;
- keyed components that are reordered;
- a keyed row whose component returns `show`.

Scroll, focus, a11y id and compositor key move with the path. Neither the cold frame nor the referee catches it, because both go through the same boxed().

Fix:
- The implicit box takes the placement of what it stands in for: the owning component's key or static slot, or the row's key.
- Add a referee check, independent of boxed(), that each control node's box or range sits at the place its owner is assigned. This could be the key of its owning instance or row.
- Revert proof: drop the key from boxed() and confirm the referee fails.

Repros:
- Opus `a_component_whose_root_is_a_range_keeps_its_path_beside_a_branch`
- Opus `keyed_components_whose_root_is_a_range_keep_their_path_on_reorder`
- Codex:
```rust
#[test]
fn component_root_range_keeps_path_on_move() {
    let items = Signal::new(vec![1, 2]);
    let mut s = Scenario::measuring(move || div().child(each(
        move || items.get(), |i| *i, |row| {
            let k = row.key();
            component((), move |_| move || show(|| true, move || text(k.to_string())).into_element())
        },
    )).into_element(), 200, 200, 1.0).unwrap();
    s.check_cold(false);
    s.frame("mount").unwrap();
    let path = |s: &Scenario| gui::inspect::find_text(&s.last().nodes, "1").unwrap().path.clone();
    let before = path(&s);
    s.act("swap", || items.set(vec![2, 1]));
    s.frame("swap").unwrap();
    assert_eq!(path(&s), before);
}
```

## B. The referee takes a wrapper for a parent (Codex 2, systemic)
A row whose view is `deferred(Positioning::Fill, text(..))` puts its key on the child inside Deferred (component.rs ~2712 root marking). The referee walks each Deferred as a separate parent (control.rs ~886), so two adjacent deferred rows fail the same-parent check on mount (control.rs ~720). Valid lists are rejected.

Fix: the referee compares where the ROW sits in the list, i.e. its root element in the spliced children, while still checking its keyed content. Decide how roots are marked through wrappers (Deferred, and any other single-child wrapper element) so live, cold and referee agree. Add a test with deferred, and with any other wrapper kinds that exist.

Repro:
```rust
#[test]
fn deferred_rows_pass_the_referee() {
    let mut s = Scenario::measuring(|| div().child(each(
        || vec![1, 2], |i| *i,
        |row| deferred(Positioning::Fill, text(row.key().to_string())),
    )).into_element(), 200, 200, 1.0).unwrap();
    s.check_cold(true);
    s.frame("mount").unwrap();
}
```

## C. Duplicate-key reports grow without bound (Opus 2, long-term)
`occurrences` pushes one DuplicateKey per repeated key on every commit and prints it with eprintln (control.rs ~494, 749-760). Only tests drain it. After 1001 commits, 1001 reports are held and 1001 stderr lines printed.

Fix:
- Report a key once per node while it stays duplicated, and again only after it has been resolved and then reappears.
- Route the reports into FrameReport (or Scenario), bounded. This is the "dup-key into FrameReport" item left over from round 1.
- No eprintln per commit.

Repro: `duplicate_reports_grow_per_commit` in /tmp/m10/k4a-opus-r2.md.

## D. Plausible, cheap: the referee does not check for leftovers (Codex plausible, Opus plausible)
Two gaps:
- After walking the source, the referee never checks for a recorded occurrence left over.
- Physical::of keeps only the first place of each key (control.rs ~891).

Fix:
- Assert that no record or instance is left over after the source walk.
- Assert that no row key appears twice, or appears outside its range, among the parent's children.
- Add one more injected fault: on 1 → 0, keep the record, the instance and the node. The referee must report the stale key.

## E. Check whose failure this is
The component suite has one red test: the borrowed-props cold-render test at component/tests.rs:700, observed 0, expected 2. It uses the old path and has no control node. Find whether it is yours (component.rs children order, splicing, static keys) or F1b's (retiring, D3 refusal). Then fix it, or report it with evidence.

## Also
- The nit about adding or removing a control node moving every sibling at once is noted. Fix it only if it falls out of A cheaply.
- This is the LAST round. Keep it narrow. If A needs K4e's identity work, stop and show evidence.

## Checks
- fmt
- clippy --workspace --all-targets -D warnings
- gui lib component:: plain and with GUI_COLD_CHECK=1
- process_state, kept_closures
- the new tests, with revert proof for A, B and C
- release k4a_timing

