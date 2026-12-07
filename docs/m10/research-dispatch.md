# Research: dispatch transactions, panic isolation, nested dispatch, per-window focus

Written for clip fix round 14, before any code change. The goal is to check
decisions A-E of `/tmp/m10/wavec-d-fix-r14.md` against how the reference
engines handle these problems, where they still fail, and whether a simpler
model exists.

## Sources and what the checkout lacks

- Chromium Blink's `EventDispatcher` and `FireEventListeners` are not in
  `references/`. Ladybird's DOM is a faithful port of the same WHATWG DOM
  algorithm, so it stands in for the spec.
- Compose's `FocusOwnerImpl` and `FocusTransactionManager` are not in the
  checkout. Their behaviour comes only from what `Owner.kt` exposes.

## 1. Web (WHATWG DOM, as Ladybird implements it)

**Problem.** One listener's exception must not stop the others or the event
path. Listeners added or removed during dispatch must not change the
current walk. A listener can dispatch again, re-entering the dispatcher.

**Fix.**
- `DOM/EventDispatcher.cpp:72` is the listener loop. At `:141`
  (`report_exception_for_callback`) the exception is reported, and the
  loop continues to the next listener and then the next phase.
- `:209` walks a clone of the listener list.
- A dispatch flag is set at `:252` and `:597`. Dispatching the same event
  again throws InvalidStateError (`EventTarget.cpp:571-573`). A different
  event can be dispatched nested and runs synchronously.
- The microtask checkpoint runs in `clean_up_after_running_script`
  (`HTML/Scripting/Environments.cpp:229-231`), only when the JS stack is
  empty. Promise reactions queued by a listener therefore run between
  listeners of a native event, but not inside a nested synthetic dispatch.
- Focus belongs to each Document (the focused area of a document), so a
  nested dispatch into another document does not move this one's focus.

**What still breaks.**
- Exceptions are reported, not rethrown. The caller never learns about
  them, and the first-versus-later order is only the console order.
- Focus and blur events fire while the focus state changes. Listeners can
  observe half-moved state (the blur/focusout ordering issues).

## 2. Flutter (GestureBinding, PointerRouter, FocusManager)

**Problem.** The same as the web, plus re-entrant pointer events while the
binding is locked.

**Fix.**
- `pointer_router.dart:93-118` wraps each route call in try/catch and calls
  `FlutterError.reportError`, then continues. `:124-141` iterates a copy of
  the routes.
- `binding.dart:506` wraps each `HitTestEntry` in try/catch.
- While the binding is locked, pointer events are queued in
  `_pendingPointerEvents` (`binding.dart:347-350`) and run when it
  unlocks.
- There is one `FocusManager` per binding (`focus_manager.dart:1728`).
  `_markNeedsUpdate` defers the commit with `scheduleMicrotask`
  (`:2008-2019`).
- `applyFocusChangesIfNeeded` first commits `_primaryFocus` (`:2083`) and
  then notifies (`:2097-2101`). Listeners never see half-moved focus.

**What still breaks.**
- The focus notify loop has no try/catch per node. One throwing listener
  skips the rest.
- Errors are reported, not rethrown to the caller.
- The locked queue reorders input relative to the code that sent it. That
  is acceptable for one binding, but it cannot work across windows that
  each own their state.

## 3. Jetpack Compose (pointer input, focus owner)

**Problem.** Re-entrant pointer events, and hit-path changes during
dispatch.

**Fix.**
- `PointerInputEventProcessor.isProcessing` drops re-entrant events
  (`:50-54`, `:69-76`, reset in `finally` at `:151`).
- `HitPathTracker.dispatchingEvent` defers cancels and removals made during
  dispatch (`:175-207`).
- Focus has one owner per `Owner`, which is per window (`Owner.kt:157-158`).

**What still breaks.**
- Exceptions are not isolated: one modifier's throw ends the dispatch.
- `dispatchingEvent` is not reset in a `finally` (`:188`), so a throw
  leaves it set.
- `:212-214` checks the wrong flag (likely a bug).
- TODO b/158243568 at `:413-418`.
- Dropping re-entrant input loses events.

## Check of the decisions

**A. The gate is the routing primitive, catching at `call_out`.**
- Every engine that isolates errors does it at the listener-call site, for
  each listener: DOM `:141`, Flutter `:93-118` and `:506`. Our one site is
  `call_out`, through which all user code is reached (ADR-0028). Catching
  there inside a dispatch is that rule applied once.
- Wrapping each public entry instead left the devtools path bare. That was
  review r14 I2, so the transaction belongs to `Pipeline::input_on`.
- A panicking dismiss answer counts as no answer. In the DOM, a listener
  that throws has not called `preventDefault`, so the default action runs.

**B. One arbiter ordered by time.**
- The references only report errors and never rethrow, so none of them has
  this problem. We rethrow (a test or a caller must see the panic), so the
  first panic must be the first in time.
- The flush must report each panic when it catches it. Reporting after the
  drain let a nested dispatch run by a later effect report first.
- A nested dispatch shares the outer arbiter, as nested DOM dispatch shares
  the one JS stack and its reporting.

**C. Per-window ambient state is scoped.**
- Focus belongs to each Document, binding or Owner in all three. Ours is
  per window too (`FocusRoot`), but "current" is ambient. Entering another
  window must restore the previous one on return or unwind, which is a
  scope guard. Flutter's lock-and-queue was rejected: it reorders input,
  and the other window's state is independent anyway.

**D. Commit-then-notify in one batch.**
- This is Flutter's `applyFocusChangesIfNeeded` order. One
  `reactive::batch` per commit gives the same guarantee for every
  multi-signal commit (focus with its ring, press, hover, layers).
- The DOM's focus-event ordering trouble is the failure this avoids.

**E. Effects queued when a batch unwinds.**
- In the DOM, the microtask checkpoint runs after the script whatever its
  outcome, so queued reactions are not lost when a listener throws. Our
  equivalent is to flush what a panicking batch left queued before the
  dispatch ends.

**Simpler model?**
- Dropping re-entrant input (Compose) loses events. Queueing it while
  locked (Flutter) reorders it and does not fit multiple windows.
- Reporting without rethrowing (DOM, Flutter) would hide panics from tests.
- No simpler model meets the guarantees, so the plan goes ahead as briefed.
