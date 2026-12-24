# A view keeps its state when its data changes

Cove card T-140. Engine lane: it changes the contract of `dynamic_view` (ADR-0026, "Structure").

## The fault

`dynamic_view(which, view)` mounts `view(&k)` again whenever `which()` gives a `k` that is not equal
(`crates/gui/src/component/control.rs`, `dynamic_view`). One value says both *which view this is* and *what it
shows*. An app that passes its data there gets a new view on every change of the data, and what the engine keeps for
the old one goes: scroll offset, focus, hover, a drag under way.

Seen in cove (T-139), measured through devtools: a file list scrolled to 150 went to 0 when a folder opened, when
another program added a file, and when it removed it; the focused row lost the keyboard. Of about 140 calls in cove,
at least 17 pass a whole `Vec`.

Two guards that should have caught it do not:

- The type bound (`K: Clone + Eq + Debug`) accepts any data.
- The `remount` detector (ADR-0051) counts an unmount and a mount at the same `(site, logical_place)`. A row whose key
  is new takes its `logical` from `Core::next_ident`, so its place is never the one that left
  (`control.rs`, `Rows::mount`; `profile/wire/detectors.rs`, `mounted`). Only a key that goes and comes back counts.

## Peers

| Peer | How it tells the two apart | Where |
| --- | --- | --- |
| Solid | `<Show when>` is not keyed unless asked: a new truthy value keeps the children, and the child function gets an accessor to the value. `keyed` hands it the bare value and builds again. The two have different types | `packages/solid/src/render/flow.ts:86-149` (v1.9.5) |
| Vue Vapor | `createKeyedFragment(key, render)`: the key is an argument of its own, and `render` takes nothing, so it reads its data from signals. `createIf` picks a branch by index, never by data | `packages/runtime-vapor/src/apiCreateFragment.ts`, `apiCreateIf.ts` (branch `minor`) |
| Leptos | `<Show when>` takes a `bool` through a memo: data cannot be passed as the choice | `leptos/src/show.rs` |
| Floem | `dyn_container(update_view, child_fn)` builds again for every value, with no equality at all: the same fault as ours, wider. Deprecated since 0.3.0 for `children` and `stateful_children` | `src/views/dyn_container.rs` |

The rule the peers that avoid it share: the choice is a small value of its own, and a view that stays reads its data
reactively. `each` here already works so: `Row::item()` is a signal the commit writes for a kept key.

## Proposal

1. **`dynamic_view(which, view)` chooses a view.** `K: Choice`, a marker trait for types that name something: `bool`,
   integers, `char`, strings, handles, `Option` and tuples of those, and an app's own enums by an `impl`. Collections,
   maps and shared pointers have none, and `#[diagnostic::on_unimplemented]` names the calls below.
2. **`keyed(value, key, view)` shows data.** `value` gives `Option<T>`, `key(&T)` a `Choice`, and `view` gets the
   `Row<T, K>` of `each`. It is `each` of at most one item, on the same store: an equal key keeps the view and writes
   the item; `None` unmounts it.
3. **`redraw(value, view)` draws a small piece again** (a label, an icon) from data, as `dynamic_view` did. It names
   the cost at the call.
4. **State lost with a `redraw` is reported, in every build,** as duplicate keys are (`FrameReport::duplicate_keys`):
   when it replaces a view that held a scrolled container, the focus or a drag, the frame's report
   (`FrameReport::lost_state`) names the call site and what was lost. Not reported: a view of `dynamic_view` or `keyed`
   whose choice changed, an `each` row whose item is gone, and state the app holds outside the view (a `ScrollHandle`
   or `FocusHandle` made above it), which the new view takes up again.

### Rejected

- **Diffing the old view and the new one** (React, Flutter). A component runs once (ADR-0026): the closures and
  signals a second run makes belong to nobody.
- **Keeping the scroll offset by call site** (Flutter's `PageStorageKey`). The focus, hover and drag still go, and the
  rows are still built again.
- **Only the report.** The fault shows only when a person has scrolled, so it reaches them first.

## Failure classes it touches

8 (identity across change), 9 (introduced later), 1 and 3 (a panic in `value`, `key` or `view`; disposal under way),
20 (a report below the noise floor: a page that is left on purpose while scrolled must stay silent).

Class 20 decides one rule: a change of `Choice` is meant to drop the view's state, so only a `redraw` is reported.
`dynamic_view(|| session_id, transcript)` moving to another session rebuilds the same containers at the same call site,
exactly as a list rebuilt by its data does: nothing in the tree tells the two apart, only the type of the choice. The
cost is one gap: a string that is data passes the bound and goes unreported.

## Open

- Whether hover is worth reporting. Proposed: no, it comes back on the next pointer move.
- Whether `each`'s key should be a `Choice` too. Proposed: not in this change.
