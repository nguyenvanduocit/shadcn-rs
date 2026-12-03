# Design-derived style on rows: one shared preset (architect, 2026-12-03)

**Question.** Live `Design` reads made per-row bindings rise (class 13): select options +6 each
(`select.rs:736-742`), every table `td` +1 (`table.rs:280`, five per row in `showcase/data.rs:339-343`),
accordion panel +1 (`accordion.rs:195`). Which one mechanism makes a mounted row/item/panel cost 0 bindings
for design-derived style, while a switch still updates every mounted node with 0 renders and no remount?

**Decision: (c), a gui `Preset`: one style write many nodes share.** It is an engine-lane task (gui
contract: style resolve plus reactive sources). It cannot be done in shadcn with today's API.

## Why the existing mechanisms do not reach 0

- **A bound setter counts per mount, whatever its source.** `StyleBinding::get` counts each bound op when it
  first binds or is woken (`gui/src/layout/binding.rs:722-726`). A closure also gets its own tracker per node.
  A `Group` source shares one hub tracker (`value/source.rs:24-27`), but every mount still registers, runs its
  map (`source.rs:933-947`), and counts.
- **STY-FRAME-C projections do not address this.** The `@private` projections (`design/handle.rs:26,35,49`)
  are `Computed` cutoffs owned per handle (class 29). They decide which bindings rerun on a switch: a menu
  edit reruns only the menu bindings. Each reader is still a closure binding on its own node.
  `select.rs:736-740` already uses them. They make a switch cheaper, not a mount.
- **Today's API alone gets to +3, not 0.** Text size and line height can move to `provide_content` on the
  list root (`styled.rs:274`, inherited at layout, `layout/mod.rs:252`). Padding as one `Edges`, gap and
  radius stay as one binding each: select +3, td +1, panel +1.

## Rejected

- **(a) The parent writes its rows' Style on a switch.** gui has no write into another node's style. A
  property has one owner (`value.rs:16-21`). The parent would have to enumerate the list window's mounted
  rows, and a row mounted between the switch and the write shows a stale value (class 9).
  `Element::restyle` (`element.rs:1303`) is a tracker per node. It is counted only on a rerun
  (`binding.rs:786`), so it would hide per-row work from the ratchet (class 28).
- **(b) Box values inherited through ContentStyle.** This is CSS custom properties and cascade, which
  ADR-0022 (`:72-79`, `:120`) rejects. It breaks "a read invalidates one phase of one node": a provider change
  must re-resolve its whole subtree, including nodes that do not use it. ContentStyle stays text-only, like
  Compose's `LocalTextStyle`.
- **(d) As is.** Shown above: the floor is +1 to +3 per node.

## The mechanism

```rust
// gui (engine lane)
#[derive(Clone)] pub struct Preset(Rc<PresetCell>);           // a Group of resolved writes + its Fields
impl Preset { pub fn new(build: impl FnOnce(PresetStyle) -> PresetStyle) -> Self; }  // PresetStyle: Styled
trait Styled { fn preset(self, p: &Preset) -> Self; }          // one Op, Kind::Preset
// shadcn
Preset::new(|s| s.padding(move || d.density().table.cell))
```

- **Evaluation.** The preset's bound setters run once, under the preset's own hub tracker (reuse `Group`:
  `source.rs:847-906`). The result is a list of fixed writes plus the union of their `Fields`.
- **On a node.** `.preset(&p)` pushes one `Op` (`Kind::Preset`, `value.rs:851-866`). It follows the field
  ownership rules (`value.rs:1149-1157`): a later write of all its fields drops it, and a partial overlap
  applies in call order. At resolve, the op registers one `Wait` on the preset's hub (`keep`,
  `source.rs:522`) and applies the current writes. No closure runs, no tracker is made, and nothing is
  counted. A woken wait sets `changed` in `StyleBinding::get`, so the memo at `binding.rs:747-757` cannot
  skip it. A frozen (leaving) node keeps the writes it last applied, the same as a frozen bound run, and
  `held()` snapshots them for the cold build. A cold build reads the preset afresh and registers nothing,
  as `Group::current` already does (`source.rs:898-902`).
- **Cost.**
  - Per mount: 0 bindings, 0 trackers, one op `Rc` and one wait slot.
  - Per switch: the preset's own setters run once, counting k bindings for k setters, not per row. Then
    each mounted user resolves once, and the style diff dirties only the phase of the fields that changed.
  - 0 renders and 0 remounts.
  - A row virtualized out costs nothing. When it mounts later, it reads the current writes.
- **Accounting stays honest (class 28).** A `Preset::new` called inside each row runs its setters once per
  row, so the bindings ratchet still catches it.

## Where presets are built (eagerly, never lazily in a row; class 29)

- **Design-only values:** on the handle, built in `Groups::new` beside the projections
  (`handle.rs:30-38`), so their lifetime follows the handle the way the projections' does
  (`handle.rs:227-250`).
  - `table_cell`: padding.
  - `table_head`: height and padding_x.
  - accordion panel: `content_bottom`.
- **Values that read Theme too:** built in the container's setup, where both scopes are known, and passed
  through its cx. A `with_theme` can nest inside a `with_design`, so a handle preset would read the wrong
  theme. The case here is the select item: padding, gap and radius go in a preset built in the select
  content's setup and carried on `SelectCx`.
- **Item typography:** `provide_content(theme.bind_text(...))` on the list root, the existing mechanism.
  It is one binding per list.

**Expected measures after the ports.**
- Select options return to 4002 and 40002.
- `td` +0 per row.
- Accordion panel back to 3.
- A design switch costs (preset setters) bindings, whatever the row count.

## Tasks

1. **GUI-PRESET (engine lane, cap 3).** Owner: one engineer, in gui `value.rs`, `value/source.rs`,
   `layout/binding.rs` and `styled.rs`.
   - Red failure-class tests first:
     - 1: a preset setter panics. Rows keep the last writes, and the next switch recovers.
     - 2: a preset setter writes a signal.
     - 3/19: the preset's owner is disposed while rows hold it. Rows keep the last writes, with no panic.
     - 6: a preset mixed with fixed and bound writes of the same fields, in every order.
     - 9: a switch while a row is hidden or windowed out, then shown.
     - 11/12: the cold referee reads the preset independently. A broken variant that skips the wake is
       caught.
     - 13: scroll 10k rows. Hub waiters stay bounded by the mounted rows.
     - 15: a leaving row stays frozen.
     - 28: a per-row `Preset::new` still counts.
   - Extend the reactive/style seeded generator with preset ops: random nodes and positions, switches,
     mount/unmount, hide. Each step is checked against a cold rebuild.
   - Add a `PRESET-MEASURE` harness to `tools/measures.txt`.
2. **Port lane, after task 1 (cap 2 each).** One engineer each on select, table and accordion. They apply
   the placement above and need no engine edits. Each confirms its measure lines with `score.py --measure`.

**Revisit if:**
- A profile at 1M-row windows shows the per-mount wait registration.
- A design value needs per-row variation. That is row state and stays a binding.
- A third placement rule appears.
