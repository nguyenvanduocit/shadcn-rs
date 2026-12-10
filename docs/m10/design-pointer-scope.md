# Design: pointer focus scope entry and ancestry (D332, supersedes D331)

Owner: architect (POINTER-SCOPE-DESIGN, 2026-12-10). Issues 817 (class 37) and 818 (class 7). Engine lane:
focus and dispatch contracts in `crates/gui`.

## User-visible goal

An embedded preview (`Div::pointer_focus_scope`, used by chatcn's app-builder device switcher and version
timeline) is a keyboard boundary that only the user can open. A late answer or an app request cannot pull
focus into a preview the user has left. A preview nested in another preview works like the outer preview
for everything inside it: its keys, Tab order and requests.

## Peer evidence

- **HTML user activation, the closest contract.** A press in a nested document notifies that document
  and every ancestor navigable, but only same-origin descendants
  (`references/ladybird/Libraries/LibWeb/HTML/Window.cpp:920-972`, steps 3 and 4;
  `references/chromium/third_party/blink/renderer/core/frame/frame.cc:312-317`, the loop over
  `Tree().Parent()`). Script focus that crosses a fenced-frame boundary needs either focus already in
  the page or transient activation (`frame.cc:773-786`, `dom_window.cc:694-704`). Transient activation
  expires after 5 s (`Window.cpp:830-847`), because a browser cannot tell a user's act from a page's
  later one. We can tell them apart: every press and focus write is an engine event on one thread.
  Our grant therefore ends with the next locating act, not with a timer. That also keeps replay free of
  clock reads.
- **Fuchsia focus chain.** A focus request is allowed only when the requester is on the focus chain
  (root to focused view, every ancestor) and the request is a descendant of the requester
  (`references/fuchsia/src/ui/scenic/lib/focus/focus_manager.cc:79-114`, lines 95 and 100). Being inside
  an inner view means being inside every view above it.
- **Flutter.** `hasFocus` is true for every ancestor of the primary focus
  (`references/flutter/packages/flutter/lib/src/widgets/focus_manager.dart:771-772`). Shortcuts bubble
  the same chain. Traversal is confined to the nearest `FocusScope`
  (`focus_traversal.dart:441-449`, `_getDescendantsWithoutExpandingScope`). Nested scopes trapped Tab,
  so Flutter added `TraversalEdgeBehavior.parentScope` (`focus_traversal.dart:142-150`) to continue in
  the parent scope's order. That is the nearest-scope bug of issue 818, fixed in Flutter by an opt-in.
  We make it the rule.
- **Browser `:focus-within` and the focus chain** (`references/ladybird/Libraries/LibWeb/HTML/Focus.cpp:459`):
  every ancestor of the focused area is in focus. The sequential navigation starting point moves to the
  press (`Page/EventHandler.cpp:3391-3392`), so Tab after a click on a background starts there.
- **Reka FocusScope** (`references/reka-ui/packages/core/src/FocusScope/stack.ts:15-40`) keeps a stack of
  *trapping* scopes and only the top one acts. That is the layer model of ADR-0024, not this gate.
  A pointer focus scope traps nothing: Tab and requests may always leave it. Rejected as the model.
- Compose (`focusProperties { enter/exit }`) is not in `references/`, so it is not cited.

The gap none of them closes: an entry grant with no timer that a late answer cannot revive. HTML uses a
timer. Fuchsia has no pointer grant, because the requester must already hold focus.

## The rule

Definitions. The **scope chain** of a node is the list of `pointer_focus_scope` nodes from it up to the
root, nearest first. It is empty outside every scope. A scope chain is closed under ancestry. **Here**
(`WindowFocus::keyboard_entry`, renamed in the implementation) is the scope chain of the user's latest
*locating act*. The **active chain** is the scope chain of the focused node, or `here` when nothing is
focused.

(a) Lifetime of the grant.
1. A locating act sets `here` to the scope chain of the node it locates:
   - a primary or secondary pointer press: the hit node (an empty chain when it hits outside every
     scope or hits nothing);
   - an assistive-technology `Focus` action on node n: n.
   A press counts as one act. The focus write the press makes itself (`apply_press_focus`) does not
   override the press's `here`. A press inside an inner preview that focuses a focusable ancestor in
   the outer scope therefore still enters the inner preview.
2. Every committed focus write to `Some(id)` sets `here` to the scope chain of `id`. This covers Tab,
   app requests, `FocusMove::Restore` and layer moves. It does not depend on `from`, so a move from
   no focus ends the grant too (issue 817).
3. A focus write to `None` (blur, a focused node disposed) leaves `here` unchanged. The user has gone
   nowhere. This handles disposal mid-flight: a preview whose field unmounts can focus its new field.
4. No timer and no consumption. An accepted request moves focus into the scope, and by 2 `here` still
   contains it. Stale ids are harmless because `NodeId` carries a generation (`geometry.rs:154-160`), so
   a dead scope matches no live node.
5. **Unjudged focus (D335, replaces the round-2 `late` record).** An app request (`Ordinary`) whose
   target is not yet published still moves focus there at once (callers read `is_focused()` and the
   ring in the same turn), but that focus is *unjudged*. Unjudged is a state of the current focus, not
   a record with a lifetime of its own:
   - It exists exactly while focus rests on a node that was requested before publication and has not
     been judged. It holds no target: the target is always the focused node.
   - It carries the **base**: the last *judged* focus (a node accepted by rule 6 at its write, a
     `Restore`, a press, Tab, or none) with that node's chain. A second unpublished request while one is
     unjudged keeps the base and takes `here` and `located` fresh. An unjudged target is never authority
     for anything (it is never `from`).
   - Every focus write ends or replaces it, in `write_focus`, the only writer of focus
     (`focus.rs:1116`). A write to `None` (blur, `drop_lost`) or to a published node, and every
     `Restore`, ends it. An unpublished `Ordinary` write keeps the base and replaces the rest.
   - The settle judges it when layout publishes the focused node, by rule 6 against the base and
     `here`. Accepted: apply 2, unless a locating act came after the request (`located`). Refused:
     `Restore` to the base, if it is still shown and not under a modal layer, else `None`. The base was
     judged, so this is a genuine restore. While the node is not in the frame nothing happens, and the
     frame's `drop_lost` (`app.rs:1122`) blurs it, which ends it. So it cannot outlive the frame that
     published or dropped its node, and it needs no settle-key cleanup.
   - A run of unpublished requests in one turn is judged as one: the last target against the focus
     before the run. Earlier targets are superseded unjudged; they never hold focus in a settled frame.
     This is Flutter's rule (one `_markedForFocus` slot, last request in a frame wins).

(b) Ancestry.
6. An **app request** (`FocusMove::Ordinary`) to `id` is accepted when the nearest scope T of `id` is
   none, or T is in the chain of `from`, or T is in `here`. Chains are ancestor-closed, so checking T
   covers every scope above it. Entry propagates **up** (an inner press enters the outer scope) and
   never **down**: an entered outer scope does not open a nested preview inside it. This matches
   HTML's ancestor-only notification across origins. `Restore` stays exempt, as it is today.
7. A **Tab stop** with nearest scope S is eligible when S is none or S is in the active chain. Tab from
   an inner scope reaches the outer scope's next stop. Tab after a background press with nothing
   focused enters the pressed preview from the press point.
8. A **window-key listener** with nearest scope S is eligible when S is none or S is in the active chain.
   The other filters are unchanged: shown, not disabled, not below a modal layer.

Rejected alternatives:
- **Outermost scope only.** It is one id, and all four red tests pass. But it erases the inner boundary:
  a press on the outer background would let the app focus into the inner preview and fire its keys.
  This loses the guarantee.
- **Clear on any focus write, including blur.** It is one line, but it refuses a preview's legitimate
  refocus after its focused field unmounts. That is an ordinary failure under the threat model.
- **A 5 s transient timer, as in HTML.** It needs the clock in focus, and replay would depend on wall
  time for no gain. The engine sees every locating act.
- **Parent map in `Focusables`** (nearest scope plus a `NodeId → outer` map). It allocates nothing per
  scope. But the frame fallback path (`focus.rs:1431-1437`) and the dispatch reads (`interact.rs:4062`)
  would need a `NodeId → index` lookup on the frame. The chain is cheaper to read where it is used.

## Mechanism and code owners

- `ScopeChain`, a crate-private type: `Option<Rc<[NodeId]>>` with the nearest scope first, plus
  `nearest()` and `contains(NodeId)`. It is the same size as today's `Option<NodeId>` (16 bytes).
  Depth is unbounded and nothing is capped, because a cap would silently change a value.
  - `layout/frame.rs:902` `Behaviour::keyboard_scope`: change it to `ScopeChain`.
  - `layout/mod.rs:629,646,659` `Inherit::keyboard_scope`: an Rc clone per node, with no allocation.
  - `layout/patch.rs:1718-1722`: a scope node prepends `ex.id` to the inherited chain. It reuses
    `ex.behaviour`'s chain when the chain's tail is equal, so a re-patch does not allocate. Lines 1741,
    1751 and 1801 compare and store the chain.
  - `layout/write.rs:480,606`: these copy the chain.
- `focus.rs`:
  - `:564`: `keyboard_entry` becomes `here: ScopeChain`. The `Parts` drain (`:580-588`) and
    `fork_clone` (`:595-600`) stay O(1), since an Rc clone is an immutable share.
  - `:1136,1194,1270-1275`: `Focusables::keyboard_scopes` is a `Map<FocusId, ScopeChain>`.
  - `:1040-1092` `write_focus`: the gate at `:1050-1061` becomes rule 6. The clear at `:1076-1081`
    becomes rules 2, 3 and 5.
  - `:1095-1099` `pointer_entry(ScopeChain)`: rule 1.
  - `:1431-1443`: `keyboard_scope` and `tab_focus` return the active chain (rule 7).
  - `:1450-1464` `is_tab_stop`: rule 7.
  - `:1834-1846` `guard_keyboard_entry` (as built: `guard_unjudged_focus`; state `Unjudged` in
    `WindowFocus`, set and ended only in `write_focus`, base read through `judged_focus`): rules 5 and 6,
    judging the unjudged focus (D335).
  - Rule 7, background press: `pointer_entry(chain, at)` also records the hit node as the navigation
    start when the press focuses nothing, so the first Tab goes on from the press point.
- `interact.rs`:
  - `:2372-2378` `apply_press_focus`: call `pointer_entry` after the focus write. Call it on the refused
    path too.
  - `:2780` `secondary_at`: unchanged in shape, chain-valued.
  - `:4062-4074` window keys: rule 8.
  - `:4194-4197` the AT `Focus` action calls `pointer_entry` before `set_focus` (rule 1).
- `element.rs:2365-2368` (`pointer_focus_scope`) and `:2854` (`on_window_key`): document rules 1-8 in
  one paragraph. The public signatures do not change.

Cost: no per-frame work. The input path does O(depth) compares per candidate stop or listener, and
depth is 1-2 in practice. Patch does an Rc clone per node inside a scope, and only a scope node whose
outer chain changed allocates. This is not a hot path, so no performance-dx-lead budget applies. The
`score.py --measure` counts must stay flat.

## Tests

The four `#[ignore]`d tests in `crates/gui/tests/pointer_scope_entry.rs` turn green with the ignore
removed: `a_preview_pressed_on_its_background_is_left_by_moving_focus_out` (rule 2),
`an_outer_scopes_window_key_listener_hears_focus_in_the_inner_scope` (rule 8),
`tab_from_the_inner_scope_reaches_the_outer_scopes_next_stop` (rule 7) and
`a_request_into_the_outer_scope_after_a_press_in_the_inner_one_is_accepted` (rule 6). The existing
`a_request_into_a_never_entered_preview_is_refused` stays green.

New tests in the same file, written red first where today's code differs:
- `a_preview_whose_field_blurs_can_focus_its_field_again`: press a field in S, then
  `gui::focus::set_focus(None, false)`, then a request into S is accepted (rule 3; guards against the
  "clear on blur" variant).
- `an_entered_outer_scope_does_not_open_an_inner_preview`: a press on the outer background, then a
  request into the inner scope, is refused (rule 6, no downward entry).
- `with_nothing_focused_a_pressed_preview_hears_its_key_and_tab_enters_it`: a background press, then
  F2 fires S's listener and Tab focuses S's field (rules 7 and 8; red today).
- `an_assistive_focus_action_enters_a_preview`: an accesskit `Focus` on a field in an unentered S
  focuses it (rule 1; red today, the action goes through the gated `set_focus`).
- `a_press_in_an_inner_preview_that_focuses_an_outer_control_enters_the_inner_one`: the inner preview
  sits inside a focusable outer card with no focusable between the hit and the card. After the press, a
  request into the inner scope is accepted (rule 1's ordering).

Generator (the reactive area's generators do not cover focus, and `dispatch_kinds.rs` compares two
input paths with no focus model):
- Add `seeded_pointer_scope_moves_match_the_entry_model` to `pointer_scope_entry.rs`. The fixture is a
  host field, an outer scope with a field and an inner scope with a field. One window-key listener sits
  on the host, the outer scope and the inner scope, each on its own key (F2, F3, F4), so delivery order
  cannot mask a result. Seeds 1..=32 run 16 steps each, drawn from: press on each field or background,
  an app request to each field, blur, Tab, and each key.
- The referee is a model about 40 lines long. It holds `focused` and `here` over the three known
  chains, implements rules 1-8 directly, and does not read engine state. After each step it compares
  the focused name and the three key counters.
- Show that it is red on the current tree before the fix. That demonstrates the referee catches the
  nearest-only and from-only variants. Run it plain and with `GUI_COLD_CHECK=1`.

## Round-2 redesign: why unjudged focus, not a `late` record (D335)

Two rounds found five class-37 and class-3 bugs in one place: a pending request kept as a record with
its own lifetime (`Late`), beside the focus it described. Round 2's two bugs come from that split. A
second request read the first, unjudged target as its `from` and then restored to it, past the gate.
A blur left the record alive, a matching settle key skipped its cleanup, and a later mount judged it.
Each fix added another clear path to the record. The class goes away when the record has no lifetime of
its own. Make it a state of the current focus, written only where focus is written, and judge it only
against focus that was judged.

Pre-publication requests are the normal path, not an edge. `w.focusables` is refreshed only at the
settle, so every focus request made in an `on_mounted` or `after_layout` hook, or in the same turn as a
mount, takes it. That covers primitives' menu open (`menu.rs:784,788,1186`), select and listbox content
(`select.rs:521`, `listbox.rs:1315`), combobox fields, shadcn `combobox.rs:146` and `command.rs:289`,
and 32 `on_mounted`/`after_layout` focus calls in chatcn.

Rejected:
- **Drop a request for an unpublished target (HTML `focus()` on a disconnected element, Compose's
  uninitialised `FocusRequester`).** It has no state at all. But it refuses every call site above,
  because they request before the settle publishes. The fix would push each of them into a later
  hook, and that is a change of API across three crates, in the last round.
- **An ordered queue judged at the next settle, with no provisional focus.** It matches eager judgement
  exactly. But `is_focused()` and the ring would read false right after a request
  (`menu.rs:783` tests it), which changes behaviour for every target, scoped or not. A queue also has
  its own lifetime, so class 37 comes back in another form.
- **Flutter's `_requestFocusWhenReparented` flag** (`references/flutter/packages/flutter/lib/src/widgets/focus_manager.dart:1181-1186`).
  A request for a detached node waits on the node until it is reparented, with no time limit. That is
  the latch of round 2's second bug. Our `drop_lost` ends that wait at the end of the frame.

What is lost: in a run like "request unscoped A, then request B in an unentered preview, both
unpublished", focus ends at the focus before the run, not at A. A, B and the base are never all live in
one frame, so the user sees no wrong focus. If it matters, the app requests A after mount.

## Verdict

This needs an engine-lane implementation task (gui focus and dispatch contracts) with cap 3. The
engineering-manager should create `POINTER-SCOPE` and re-home issues 817 and 818 to it.

## Revisit when

- A scope that must be enterable by keyboard (Tab into an unentered preview) is requested. That makes
  the gate a policy per scope, not a new rule.
- Field data shows a legitimate app request refused after a blur-free detour. For example, a host
  toast takes focus without a layer, so `Restore` does not apply.
- Scopes nest deeper than about 4 in real apps, or a list renders scopes per row. The Rc chain then
  needs a measure harness.
- (D335) A focus target that takes more than one frame to publish (async mount) must keep a request.
  `drop_lost` blurs it today for every target, so this would be a general focus contract, not a scope
  rule. Or a real caller needs the earlier target of a refused run.
