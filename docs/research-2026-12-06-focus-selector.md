# Research: focus tracked per node (FOCUS-SELECTOR, D230)

Contract: a node asking "do I hold focus?" re-runs only when its own answer flips. Focus has one writer
(`set_focus`), which writes it in one commit with the ring (`visible`) and the modality. Before this task,
`FocusHandle::is_focused` read the window's whole focus signal, so every focus move re-ran every reader:
a menu of n items paid n bindings per ArrowDown (issue 594). The selector itself (keyed flags, swept map,
check reads the value) came from ENGINE-COST (`docs/research-2026-12-05-engine-cost.md`, D224-D229). This
note covers how peers notify focus changes and where they break. refx was down, so the citations come from grep.

## Peers

**Flutter `FocusManager`** (`references/flutter/packages/flutter/lib/src/widgets/focus_manager.dart`)
- A focus request only marks the next focus (`_markNextFocus`, :1988-1997) and schedules one microtask
  (`_markNeedsUpdate`, :2015-2019). `applyFocusChangesIfNeeded` (:2039-2108) then works out the dirty set:
  the symmetric difference of the old and new ancestor paths (:2075-2082), plus the old and new primary
  focus (:2087-2094). Only those nodes get `_notify()` (:2095-2097). The rule is to notify the nodes whose
  answer changed, after the commit and never in the middle of it. This is the rule we adopt. The selector
  flips exactly the old key's flag and the new key's flag.
- Teardown: `_markDetached` (:1970-1981) removes a detached node from `_dirtyNodes`, so a node that goes
  away in the same update is never notified. Our version of this is class 3: a reader disposed by the same
  move does not run (`a_reader_disposed_by_the_same_move_runs_no_more`).
- Where it breaks: the microtask puts a gap between the write and the notification. Code in that gap reads
  `primaryFocus` before `hasFocus` is notified. The asserts at :232 and :244 exist because
  `_markedForFocus` and the primary focus can disagree in that gap. We avoid the gap. The flags flip inside
  the commit's batch, and the readers run when the batch ends, together with the ring and the modality.

**Ladybird `Document::set_focused_area`** (`references/ladybird/Libraries/LibWeb/DOM/Document.cpp:4263-4304`,
`Libraries/LibWeb/CSS/Invalidation/PseudoClassInvalidator.cpp:40-104`)
- Style invalidation for `:focus` and `:focus-within` builds the old chain and the new chain. It
  invalidates only the elements in one chain but not the other, and stops at the first element they share
  (:57-100). This is the same rule as Flutter's, applied to style: work proportional to what changed.
- Where it breaks: the comment at :69-71 notes that publishing the move itself for `:focus-visible` "lights
  up every element script focuses". The ring is a separate fact from focus. We keep that split. `visible`
  stays a plain `Owned<bool>` written in the same commit (one reader per ring), and only focus becomes
  keyed.

**GPUI `Window::focus`** (`references/zed/crates/gpui/src/window.rs:2723-2747`, :505-509, :3890-3930)
- One `Option<FocusId>` per window. `is_focused` compares against it (:507-509). A move calls
  `self.refresh()` (:2732), which redraws the whole window. Focus listeners run after the draw, by comparing
  the previous and current focus paths (:3890-3921).
- Where it breaks: every move costs a full redraw (no per-node invalidation). The comment at :3901-3905
  records an infinite loop: a focus-lost fallback that targets an element outside the tree triggered
  focus-lost again on every redraw. A notification derived from a re-render can feed back into itself. Our
  flags are written by the single writer, and no reader's run writes focus through them. A reader that
  moves focus goes back through `set_focus` like any other caller, and an equal `put` writes nothing.

## Rule adopted

- **One source, one writer, flags inside the commit.** `FocusRoot.focused` is an `OwnedSelector<FocusId>`
  (`engine/turn.rs`). Its only write is `put(.., &Commit)` from `set_focus`, in the same commit as
  `visible` and the modality. `Selector::set`'s batch nests inside the commit's batch, so readers see focus,
  ring and modality together (Flutter's dirty-set rule without Flutter's gap).
- **Per-window, detached, ended with the window.** It is made detached (no reader's scope owns it or its
  flags). Both window-end paths (`FocusRoot::end` and `WindowEnd`, through `end_window`) dispose the value,
  the table and every flag (`Selector::dispose_quietly`). That is the class 3/19 counterpart of Flutter's
  `_markDetached`.
- **A check reads the value, not the flags** (already in `Selector::is` via `is_here`). A cold rebuild
  makes no live flag.
- **Scope and layer code stays untracked.** It reads `focused_now()` and moves focus only through
  `set_focus`, so a settle that closes several scopes flips at most two flags per commit
  (`a_return_through_closing_scopes_reruns_two_readers`).
- **Menu.** The level's own highlight is a `Selector<FocusId>` plus a node signal that only `active_node`
  reads (the D229 pattern). An item reads `is_focused()` first, and reads the filter's flag only if it is
  the active key. So only the highlighted item subscribes to the filter's focus.

## Gap prior art misses

None of the three peers gives per-node notification that is ordered inside the write's own commit, with
a cold referee. Flutter and Ladybird notify the changed set, but later (a microtask, or a style pass).
GPUI redraws everything. The selector closes that gap. The seeded generator in
`crates/gui/src/focus_selector_tests.rs` judges every step against a cold rebuild and checks that each node
shows `is_focused == (value == Some(id))`. It also catches a `set` that leaves the old flag on.
