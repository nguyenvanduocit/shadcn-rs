# LOCAL-EXIT: an exit is local to its block (research, 2026-12-18)

Lane: engine (presence). Amends D144 ("anywhere under its roots, including deferred layers"). Decision: D486,
[ADR-0058](adr/0058-an-exit-is-local-to-its-block.md). Requested by cove.

## 1. Goal, invariant, workload

**User-visible goal.** In cove, toggling the right sidebar flashes once: the old pane stays on screen next to the
new one for about 160ms. Repro (`crates/shadcn/tests/flow_overlay.rs`,
`a_branch_with_an_open_tooltip_leaves_in_the_frame_its_key_changes`): a `dynamic_view` branch holds an open
`shadcn::tooltip`; changing the key leaves the old branch in the frame for about 10 more frames, the tooltip's fade.

**Cause.** `resolved_exit_duration` (`crates/gui/src/layout/write.rs`) walked the whole placed subtree of a
leaving row and every layer under it. The tooltip's content is the branch of a `show` nested in the row, so its
150ms exit became the row's lifetime. Nothing of it played: the nested `show` never removed its branch.

**Invariant (owner: presence, `component/presence.rs`; lifetime read by layout).** A branch or row a control node
removes waits only for the exits of its own elements: its roots, their descendants and the layers they declare,
through ordinary components. From the root of a nested control node's branch down, the elements are that node's.
Their exit plays only when that node removes them, and it never holds the outer row. Nothing opts in.

**Workload.** One walk of the instance tree under the leaving row per resolve of its node while it leaves, the same
order as the existing walks of its output (`leaving_copy`, the layout walk). No perf gate applies (D475).

**Evidence that would change this.** A component whose close animation cannot be kept by keeping its own block
mounted while its own exits play (§4).

## 2. Peers

- **Svelte 5** makes transitions local by default. `pause_children` (`packages/svelte/src/internal/client/
  reactivity/effects.js:707-743`, main) collects a transition only if it `is_global` or `local`, and passes
  `local` on only through a transparent child (`EFFECT_TRANSPARENT`, or a branch directly under a block). A nested
  `{#if}` is a block (`dom/blocks/if.js:30`, transparent only for `{:else if}`), so its transitions do not play
  when an outer block is destroyed. Components are not blocks, so their elements stay local to the enclosing
  block. `|global` opts in.
- **Motion** (`packages/framer-motion/src/components/AnimatePresence/index.tsx:53,71`, main): a nested
  `AnimatePresence` plays its children's exits on its parent's removal only with `propagate` (default `false`).
- **Vue** `Transition` reads the leave duration from the leaving root element only
  (`runtime-dom/src/components/Transition.ts:304,389`, as D144 cites).
- **Radix** tooltip content is inside `<Presence present={forceMount || context.open}>`
  (`packages/react/tooltip/src/tooltip.tsx:399`): unmounting the trigger's tree unmounts it with no exit.

We take Svelte's rule without `|global`: a nested control node is the boundary, a component is not.

## 3. Mechanism

- `nested_branches(row)` (`component/control.rs`) walks the instance tree under the leaving row and collects the
  owner of every instance below a nested control node (its rows and everything under them).
- `leaving_copy` (`component/presence.rs`) stamps `Common::exit_of = owner` on the row's own elements. It stops at
  an element whose `handlers.instance` (the instance whose output root it is) is in that set, and leaves the
  stamp of a nested row already leaving as its own ledger set it.
- Layout counts only `exit_of == Some(owner)` nodes (`resolved_exit_duration`, `layout/write.rs`). The engine's
  leaving layer (`leave_style`) and motion's exit stages follow `exit_of`, not `held_by`, so a nested branch
  neither plays nor holds. `held_by` still holds every binding of the copy.

## 4. Components that relied on the old rule

Found by a PoC (sonner) and by logging, over the whole shadcn test suite, every element with a fixed exit that a
leaving copy no longer counts: only `navigation-menu-content` and `tooltip-content` (the repro) showed. A restyled
exit, or a component no test closes, is outside what that log saw.

- **sonner.** `toaster_at` showed its stack while `toasts` was non-empty; the toast rows' `each` is nested in it,
  so the last toast dismissed vanished at once (13 frames of exit on the old rule, 0 on the new). Peers keep the
  list mounted until the leaving toast unmounts: React sonner keeps a deleted toast in `toasts` until
  `removeToast` runs `TIME_BEFORE_UNMOUNT` (200ms) after `deleteToast` (`src/index.tsx:43,192-201,657-665`) and
  renders nothing only when `!filteredToasts.length` (`:799`); svelte-sonner renders the list under
  `{#if filteredToasts.length > 0}` (`src/lib/Toaster.svelte:395`) and removes a toast with
  `scheduleRemoval(toast.id, TIME_BEFORE_UNMOUNT)` (`src/lib/Toast.svelte:12,225`). Fix: the stack shows while a
  toast is listed or a toast row is still mounted (`Store::rows`, counted by each row while mounted).
  Test: `the_last_toast_dismissed_plays_its_whole_exit`.
- **navigation menu.** Closing it played the viewport's zoom (100ms) and the panel's fade (300ms, nested
  `dynamic_view`), 310ms in all; now the viewport's zoom, 110ms, with the panel kept in it. This is the reference:
  Radix keeps the last content mounted for the viewport's lifecycle (`navigation-menu.tsx:1141-1144`) and gives it
  no motion when the menu closes ("leaving the list entirely ... should not animate", `:1004-1005`); shadcn fades
  content only on `data-[motion^=to-]` (`new-york-v4/ui/navigation-menu.tsx:92`), the viewport zooms out on close
  (`:114`). No fix. Test: `closing_the_navigation_menu_plays_the_viewport_exit_only`.

## 5. Tests

- Red first, on the old rule and green on the new: the tooltip repro, the sonner test, presence_exit's
  `nested_show_in_leaving_row` (the leaf leaves with the row) and
  `a_nested_branch_neither_plays_nor_extends_its_leaving_row`.
- Generator (`crates/gui/tests/seeded.rs`, `ExitStyle`): `NestedShow` and `NestedLayer` end in the removal frame;
  `Component` (an exit in an ordinary nested component) holds the row.
