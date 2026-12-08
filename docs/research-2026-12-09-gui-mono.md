# Research: erasing at gui's generic edge (GUI-MONO)

Task GUI-MONO, phase 2. Decision D262 (owner): erase at the API edge, GPUI-style, in one build mode. A Leptos-style
second mode is rejected. Brief: [brief-gui-mono.md](m10/brief-gui-mono.md). Measurements:
[measure-gui-mono.md](m10/measure-gui-mono.md).

## Goal, invariant, workload

- **User-visible goal.** An edit to a chatcn file should cost seconds of codegen, not about 7 CPU-minutes. A chatcn
  test binary should link without about 4 GB of objects.
- **Invariant (owner: architect, D262).** A gui, primitives or shadcn fn that takes a closure or an element boxes it
  at once and hands it to a non-generic inner fn. Only the box and the call are instantiated per caller type.
- **Workload.** The chatcn lib, `--features gallery`, debug. It has 2,851,775 instantiations of 94,366 items, with a
  size estimate of 41.5M. chatcn's own code is about 4% of that. gui-defined items are 46.6%, and std, core,
  hashbrown and gui_tls items are about 47%, almost all instantiated through gui generics.
- **What would change the decision.** If phase 4 erases groups A, B and D and the size estimate drops less than 15%,
  the cost is somewhere else and the architect revisits (D262's revisit clause).

## Peers: how each takes handlers and children, and what compile-time evidence exists

### GPUI (zed): erase at the edge, no second mode

- **Handlers.** `on_click` is one line, `self.click_listeners.push(Rc::new(listener))`
  (`references/zed/crates/gpui/src/elements/div.rs:614-619`; it is `#[inline(always)]`, so only the `Rc::new` is
  per caller). Window-level registration boxes once into a `dyn Any` event closure
  (`references/zed/crates/gpui/src/window.rs:5904-5917`, `:5927-5940`).
- **Calling back into an entity.** `cx.listener` wraps the user closure, then calls the non-generic
  `invoke_listener(.., listener: &dyn Fn(&mut T, &mut Window, &mut Context<T>))`
  (`references/zed/crates/gpui/src/app/context.rs:241-251`, `:931-938`). This is the "inner fn taking `&dyn`" form:
  the inner fn is generic only over the entity type `T`, never over the closure.
- **Children.** `child`/`children` call `into_any_element()` at once
  (`references/zed/crates/gpui/src/element.rs:202-217`). `AnyElement` is an arena-allocated
  `&mut dyn ElementObject` (`element.rs:666-674`).
- **Evidence.** No monomorphization bug in the tree. Zed is one of the largest GPUI apps and builds with this shape;
  it is the shape the user approved.

### Floem: generic sugar, boxed inner

- `on_click` → `on_event` → `on_event_with_config`, which are generic sugar
  (`references/floem/src/views/decorator.rs:325-334`, `:400-405`). The store is non-generic:
  `ViewId::add_event_listener(.., action: Box<EventCallback>, ..)` (`references/floem/src/view/id.rs:1023-1033`) →
  `ViewState::add_event_listener` (`references/floem/src/view/state.rs:602-612`), which pushes
  `Rc<RefCell<Box<..>>>`.
- **Evidence.** `references/floem/src/event/mod.rs:95` and `:1658` note one listener per monomorphization of the
  event type, that is per event type and not per closure. That is the per-(E, R) cost we also accept.

### iced: messages instead of closures

- `Button::on_press(Message)` stores a value. `on_press_with(impl Fn() -> Message)` boxes at once
  (`references/iced/widget/src/button.rs:138-154`). `Element` is `Box<dyn Widget<..>>`
  (`references/iced/core/src/widget/element.rs:16-26`).
- **Evidence.** None needed. iced has no per-closure engine path, because user code returns data and the runtime
  runs one non-generic `update`. For us, the lesson is that a handler's engine side must not depend on the closure
  type.

### Dioxus: the counter-example

- `Callback::new(f: impl FnMut(Args) -> MaybeAsync)` does real work inside the generic body: `Runtime::current()`,
  `current_scope_id()`, `current_owner()`, `owner.insert_rc(..)`, and a nested boxed closure
  (`references/dioxus/packages/vdom/src/events.rs:491-502`). The same holds for `ListenerCallback::new`
  (`events.rs:643-660`). Each closure type gets that body. This is our `in_owner` today.
- **Evidence.** Dioxus's router macro "makes up nearly 30-40% of the binary size in the dioxus docsite"
  (`references/dioxus/packages/router-macro/src/route.rs:285`). That is codegen per generated type, the same class
  of cost.

### Xilem: rustc collapses on a static tree

- `AnyView` erases a subtree behind `dyn` (`references/xilem/xilem_core/src/views/any_view.rs:29`, `:66-90`).
- **Evidence.** `xilem_web` erases sequences because "a completely static view tree ... brings rustc
  (type-checking) down to its knees and results in long compile-times"
  (`references/xilem/xilem_web/src/elements.rs:18-21`). An attribute helper is kept out of line "to avoid
  unnecessary monomorphization" (`references/xilem/xilem_web/src/svg/common_attrs.rs:192`).

### Leptos: why it needed a second mode, and why we do not

- Leptos's view is a nested generic type: `HtmlElement<E, At, Ch>` with tuple children and attribute tuples that
  grow with each step. Erasing changes that public type, so it can only be done in a separate mode:
  `#[cfg(erase_components)]` replaces `child` with one that pushes `AnyView` into a `StaticVec`
  (`references/leptos/tachys/src/html/element/mod.rs:100-140`). Handlers go through `on_erased` with
  `Box<dyn FnMut>` (`references/leptos/tachys/src/html/event.rs:120-174`). The view macro wraps every reactive child
  in `Arc<Mutex<dyn FnMut>>` so that "downstream Render/Effect machinery monomorphizes per output type T rather than
  per closure F" (`references/leptos/leptos/src/lib.rs:258-279`).
- **The failure evidence.** Without erasure, `AnyView`'s `add_any_attr` would give "an unbounded
  T -> T::Output<AnyAttribute> monomorphization chain, since attribute tuple types grow on each step"
  (`references/leptos/tachys/src/view/any_view.rs:79-83`, `:413-437`). The type-erased store is unsafe and unchecked
  in erased mode "to minimise codegen" (`references/leptos/tachys/src/erased.rs:1-60`).
- **The cost of two modes, in their own tree.** The proc-macro crate needs a feature as a workaround, because proc
  macros ignore RUSTFLAGS under `--target` (cargo#4423, `references/leptos/leptos/Cargo.toml:138-146`). CI runs a
  separate nextest profile with `RUSTFLAGS = "--cfg erase_components"`
  (`references/leptos/.config/nextest.toml:55-63`), which is the "every check twice" cost the brief rejects. Every
  erased site carries `cfg` pairs (about 100 sites, from a grep of `erase_components` over `*.rs`).
- **Why one mode works for us.** Our `Element` is already erased (`IntoElement::into_element() -> Element`,
  `crates/gui/src/element.rs:1994-2009`), so no public type changes. Our cost is generic *bodies* behind already-erased
  types, which can be thinned in place. The gap Leptos leaves open: one build mode that is both tested and shipped,
  and that is cheap to compile.

### std: the inner-fn pattern

- `fs::read<P: AsRef<Path>>` holds all its logic in a nested `fn inner(path: &Path)` and calls
  `inner(path.as_ref())` (nightly-2026-09-07 `library/std/src/fs.rs:346-355`). This is the rule we adopt: the generic
  shell does the conversion, and the inner fn is compiled once.

## Rule adopted

- **Thin shim plus non-generic inner.** The shim does only the conversion (box, `&mut dyn`, or `into_element`) and the
  call. This is GPUI's edge (div.rs:614) with std's inner fn (fs.rs:346). It avoids the Dioxus failure
  (events.rs:491), where generic bodies do engine work.
- **Erase closures, not value types.** An inner fn may stay generic over a small closed set: the event type `E`, the
  answer `R`, the value type `T` of a signal or setter, the engine-local type. It must not be generic over the
  caller's closure type. Floem accepts the same per-event-type cost (event/mod.rs:95).
- **Prior art does not cover our deepest cost.** None of the peers has an engine-local access chain like ours:
  `EngineKey::with` → `access` → `gui_tls::with` → `LocalKey` → `Held::read`, about 170 statements per closure type.
  That chain exists for fork isolation and the cold check (ADR-0028, ADR-0034). The erasure there is our own: a
  non-generic `access_dyn(&self, check, &mut dyn FnMut(&T))`, with the answer passed back through an
  `Option<R>` out-slot in a one-line generic shell.

## Ranked fns to thin, with the erasure each gets

The order comes from the measured share (measure doc, "Grouped by the gui fn they come from"). Gains are size-estimate
shares of the total, net of what stays per caller: the box and one closure.

| Rank | Fn(s) | Measured share | Erasure | Expected saving |
|---|---|---|---|---|
| 1 | `EngineKey::with`/`with_arena`/`try_with`/`try_access`/`access` `crates/gui/src/engine.rs:615-640`, `Held::read` `:364,:372`, `gui_tls::with`/`try_with` `crates/gui-tls/src/lib.rs:154-164`, and their main callers `reactive::runtime::with`/`try_with` `crates/gui/src/reactive/runtime.rs:624,631`, `engine::allocating` `engine.rs:3537`, `component::with_tree` `component.rs:983` | 23.0% | Inner fn taking `&mut dyn FnMut(&T)` (and `&mut dyn FnMut(&mut Runtime)`). The generic shell is `let mut out = None; inner(&mut \|x\| out = Some(f(x))); out.unwrap_or_else(..)`. Generic over `T` (engine-local type) only. | about 18–20% (about 140 of 170 statements per instance go) |
| 2 | Bound style values: `value::set` `crates/gui/src/value.rs:1414`, `setting` `:91`, `BoundWrite<R,W>` `:988`, `Mount<R,W>` `:1025`, `IntoValue::into_setting` for closures `:149-185`, `source::watch` `value/source.rs:1109`, `Read for Closure<F>` `source.rs:469` | 11.0% | `Closure<F>` → `Closure<Rc<dyn Fn() -> T>>` at `into_setting`, and `W` → `fn(&mut Style, T)` (or `Rc<dyn Fn>` where a write captures). `BoundWrite`/`Mount` then exist per `T` and per source kind, not per closure × setter. | about 9–10% |
| 3 | Handler gate: `in_owner` `crates/gui/src/element.rs:142`, `Node::owned`/`answered` `:2600,:2606`, `Div::on_click` and its siblings `:2624ff`, `SpanActs::on_click`/`on_hover` `:976-1013`, `Kept::call` `engine/turn.rs:541`, `call_out_of` `:568`, `reach_owned` `:591`, `in_turn` `:133`, `dispatch` `:180`, `dispatch_own` `:202`, `attempt` `:792`, `reached` `:605`, `engine::lend` `engine.rs:3663` | 6.7% | `Rc<dyn Fn(&E) -> R>` made in the public shim, then `in_owner(site, owner, Rc<dyn Fn(&E) -> R>, fork)`, non-generic over the closure. The gate fns (`call_out_of`, `reach_owned`, `dispatch`, `reached`, `lend`) get an inner fn over `&mut dyn FnMut()` with an out-slot, which also serves every other gate caller (timers, effects, callbacks). | about 5–6% |
| 4 | Reactive reads and constructors: `Computed::new`/`with`/`with_borrow` `reactive/computed.rs:71,148,172`, `Signal::with`/`with_untracked`/`update` `reactive/signal.rs:234,248,349`, `Effect::new` `reactive/effect.rs:24`, `watch` `effect.rs:98`, `untracked` `reactive/mod.rs:135`, `run_owned` `:174`, `outside_body` `runtime.rs:2467`, `bind_getter` `:2474` | 8.5% | Reads: inner fn over `&mut dyn FnOnce`-via-`FnMut` out-slot, generic over `T` only. Constructors: `Rc<dyn Fn() -> T>` at entry. | about 5% |
| 5 | Keyed controls: `Rows<T,K>: State` `crates/gui/src/component/control.rs:767-1100` (commit, referee, cold, placement, end_exits), `mount_row` `:1321` | 5.1% (only 615 instances, but about 1,300 statements each) | Move the bodies onto a `Rows` over `Rc<dyn Any>` rows, with key/view/eq as `Rc<dyn Fn>`. The typed part keeps only key extraction and the view call. Larger change; architect to confirm. | about 4% |

**Recommended first batch:** ranks 1, 2 and 3. They are mechanical, local to gui (plus gui-tls for rank 1), and
together about 41% of the measured total. The **expected reduction** after overlap is about **30–35%** of the size
estimate. LLVM lines, codegen CPU and rlib size scale with it: rlib about 3.2 GB → about 2.1–2.3 GB, per-edit
codegen about 7 → about 4.5–5 CPU-min. With ranks 4 and 5 it is about 40–45%. Nothing in primitives or shadcn
needs thinning for this gain: their direct share is 0.15%, and the rest lands through gui's generics.

## Generic-edge scan (D262 phase 5): what it would flag

- **As specified** (`pub fn`s of gui, primitives and shadcn with `impl Fn*`, `impl IntoElement` or a generic
  parameter, a body longer than a few statements, and no immediate forward to a non-generic fn), a crude line scan
  finds **754** such `pub fn`s (gui 298, primitives 125, shadcn 331). **161** have more than 3 statements (gui 57,
  primitives 56, shadcn 48). Top hits: `layout/engine/leaf.rs:64 compute`, `primitives/src/carousel.rs:744 new`,
  `gui/src/text/mod.rs:2166`, `gui/src/list/view.rs:598 new`, `primitives/src/tooltip.rs:378 new`,
  `primitives/src/combobox.rs:220 new`. The count includes lifetime-only generics, which the real `syn` scan must
  skip.
- Of the measured costs it **would flag:** `EngineKey::with` (pub, forwards to the generic `access`),
  `Computed::new`/`with`, `Signal::with`/`with_untracked`/`update`, `Effect::new`, `watch`, `untracked`, `show`,
  `text_bound`, `text_spans`, `Div::on_click` and its siblings, and the `Styled` setters.
- It **would miss** the largest ones, because they are not `pub`: `reactive::runtime::with` (pub(crate)),
  `value::set`/`setting` (pub(crate), private), `in_owner`, `Node::answered`/`attr`, `Kept::call`, `call_out_of`,
  `reach_owned`, `dispatch`, `lend`, `allocating`, `bind_getter`, the trait impls `Mount<R,W>: Mounted` and
  `Rows<T,K>: State`, and `gui_tls::with`, which is in a crate outside the scan.
- **Recommendation for phase 5.** Scan fns of every visibility. Include gui-tls. Treat as a type parameter to erase
  any generic parameter bounded by `Fn*`/`FnOnce`/`FnMut` or `IntoElement`. Fail a short forwarder whose callee is
  itself generic over that parameter: `EngineKey::with` → `access` is short, but the call is still per closure. The
  `score.py` llvm-lines ratchet should use the mono-stats total (`-Zdump-mono-stats`). On this machine it finishes in
  about 5 min with no IR, while `cargo llvm-lines` was killed twice under swap.

## Risks

1. **Hot-path indirect call.** Rank 1 sits on every signal read and every engine-local access. One indirect call plus
   an out-slot per access costs about 1–2 ns. A frame doing 10^4–10^5 accesses spends up to about 0.1 ms. Keep the
   shell `#[inline]` so the closure body inlines into the `dyn` thunk. Measure with the bench on a quiet machine
   (D114 records, does not gate). Measure counts (setups, unmounts, bindings) cannot rise from this change; any rise
   in `score.py --measure` is a bug. Handlers (rank 3) already end in `Rc<dyn Fn>`, so they add no new indirection.
   **This is the main risk.**
2. **`'static` and borrows.** `&mut dyn FnMut` inners take borrowed closures with no `'static` bound, so `with`-style
   APIs keep their signatures. Rank 2 and 3 boxes already require `'static` today (`F: Fn() -> T + 'static`), so
   nothing tightens. `FnOnce` callers need the `Option<F>` take-in-`FnMut` idiom, which the shell does.
3. **`#[track_caller]` and lint sites.** `Computed::with` (`#[cfg_attr(debug_assertions, track_caller)]`,
   `computed.rs:146-148`) and `into_setting` (`#[track_caller]`, `value.rs:74,154,180`) read `Location::caller()`.
   The shell must keep `#[track_caller]` and pass the `Location` into the inner fn as an argument: `track_caller`
   does not cross a `dyn` call. Component lints and `Site` tags stay on the shell. `Site` is a value parameter, so
   it is unaffected.
4. **Cold check and replay unchanged.** Erasure changes no order, owner or gate: the same closure runs through the
   same `Kept` gate with the same `Site` and owner. One behaviour edge needs review: `Mount::rebind`
   (`value.rs:1041`) reuses a cell only when `downcast::<BoundWrite<R, W>>` matches. Once `R` and `W` are erased, two
   different closures, or two setters of the same `T`, match where they used to remount. `rebind` clears `last` and
   takes the new def's write, so the result should equal a cold build (`layout/binding.rs:578-586`), but the binding
   counts in `score.py --measure` can change. A drop in remounts is fine, a rise blocks. Run the touched value and
   binding tests with `GUI_COLD_CHECK=1`.
5. **`unsafe`.** None. Leptos's `ErasedBox` is unsafe (erased.rs). We use `Rc<dyn>`/`&mut dyn` only, inside
   `forbid(unsafe_code)`.

## Failure classes touched (for phase 4)

Panic in user code through the gate (reached/catch_unwind ordering), re-entry (an engine-local access nested in the
`dyn` thunk), disposal mid-flight (an owner gone while the boxed handler runs), and cold-check equality of bound
setters after rebind. Phase 4 writes these tests against `docs/failure-classes.md` before the change.
