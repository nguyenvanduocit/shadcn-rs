# Research note: ENGINE-BUGS (2026-12-07)

Short peer check for the two items of ENGINE-BUGS that touch a contract: the equality of a `Bind` that
carries a handler (issue 559) and a teardown read that cannot reach its value (issue 623). The other items
are local defects; their root cause and test are in the task report.

## 559: a value holding a handler is equal only when the handler is the same one

**Peers.**
- Dioxus compares a `Callback` by the identity of its slot and its origin scope:
  `references/dioxus/packages/vdom/src/events.rs:476-480` (`self.callback.ptr_eq(&other.callback) &&
  self.origin == other.origin`). Props that hold one are therefore unequal when the parent passes a new
  closure. To avoid re-running the child for every new closure, its `rsx!` diff calls `__point_to`
  (`events.rs:557-560`), which points the old slot at the new closure. A memoised child keeps its handle,
  and the handle now calls the new code.
- Leptos `Callback::matches` is `Rc::ptr_eq` / `Arc::ptr_eq` on the boxed closure
  (`references/leptos/reactive_graph/src/callback.rs:79-84`, `:221-226`), and its tests pin both directions
  (`callback_matches_same`, `callback_matches_different`, `:379-396`).

**Rule adopted.** D220 already makes `Callback::eq` identity (`Rc::ptr_eq`, `crates/gui/src/component.rs:96`).
A value that holds a callback must include it in its own equality. If it does not, a dedup by `PartialEq` (a
signal's `set`, a computed's cutoff, a component's equal-props skip) keeps a stale handler. Dioxus avoids
that through `__point_to`. We have no such rebinding, and adding one would be a new mechanism, so `Bind::eq`
compares `on_change` by D220 identity. A clone of the same handler stays equal, so a parent that keeps
its handler re-runs nothing.

**Failure avoided.** The issue-288 shape one level up: `Signal<Bind<T>>` set to a `Bind` that differs only in its
handler re-ran nothing, and later writes called the old handler.

## 623: a teardown read that cannot reach the value says so

**Peers.** Leptos' owner cleanup takes everything it must release out under the lock first
(`mem::take` of cleanups, nodes and children, `references/leptos/reactive_graph/src/owner.rs:631-638`), then
runs it outside the lock. A poisoned lock fails loudly (`or_poisoned()`), and nothing is skipped silently.

**Rule adopted.** `Signal::get_quietly` stays quiet only for the ends that are expected: the runtime gone,
the signal gone, or its value already taken by a check's stand-in. A slot that is held by a write under
way is not one of them. A selector's table signal is never written after it is made, so no live path
reaches that case. If one ever did, the selector's flags would stay held without anyone seeing it
(class 13). The engine now raises it through the arbiter (`crate::engine::raise`), as a named fault: "the
signal made at X was read for its teardown while a write of it is under way; what it holds was not released".
While the thread unwinds, the arbiter drops it, so a teardown never aborts.

## 384: a tracked reader of a handle not yet bound is woken when it is bound

**Root cause.** `Interaction::lookup` (`crates/gui/src/interact.rs`) returned "off, nothing to subscribe" for
every read in the render phase made before the node was bound. That rule protected the legacy re-running
render, which made a new handle on every run and would have woken itself without end. K8 deleted that
path. A run-once control node's source (`show(move || look.focus_visible(), ..)`) is still evaluated in
the render phase, before layout builds the node and binds the handle. So the source read "off", subscribed
to nothing, and never ran again. The cold build is made over the bound handle and read "on", and the
structural referee failed ("key true is in the source and not mounted").

**Moved.** Round-1 review found the round-1 fix incomplete. It relied on the shared early-read history,
which is capped at 64 entries and wakes every early reader through one signal. The item moved to task
GUI-EARLY-READ, which replaces that history with a waiter per handle (the pattern of `Selector::is`).
ENGINE-BUGS commits nothing for 384.
