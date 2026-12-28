# 0024. The engine keeps the layer stack and the focus scopes

Status: accepted, 2026-11-22; built 2026-11-22 (M10 S6a). Keeps reka-ui's observable guarantees and numbers for
DismissableLayer, FocusScope and Presence, and builds them from what `gui` knows rather than from the DOM. Supersedes
nothing; it replaces the per-component handling in `crates/shadcn` (`dialog::return_focus`, `FocusReturn`,
`MenuState::return_focus_on_close`, an Escape `on_key_down` on each overlay, `set_focus(None)` as a dialog opens) and
`gui`'s `on_click_outside`.

## Context

Before this change, every overlay in `crates/shadcn` handled its own Escape, presses outside and focus return. The
rules disagreed from file to file. A dialog dropped focus to nothing as it opened. Nothing stopped the page under a
modal from taking the pointer or the wheel. Screen readers read the whole page under a dialog.

reka-ui (`references/reka-ui/packages/core/src`) implements these behaviours with DOM mechanisms:

- `DismissableLayer`: a module-level stack of layer elements; `pointer-events: none` on the body; `focusin` and
  `pointerdown` listeners on the document; a branch set for "inside".
- `FocusScope`: a stack of scopes; `focusin`/`focusout` listeners; sentinels for Tab.
- `Presence`: exit animations.
- `hideOthers` (aria-hidden on siblings) for a modal.

`gui` knows everything those mechanisms guess at:

- the tree;
- which deferred layer each node is in, and which node declared it;
- the paint order;
- the focus;
- the input method's state.

`docs/research-2026-11-21-primitives.md` §2 to §5 lists the guarantees to keep and the thresholds.

## Decision

A node declares a layer with `Div::layer(Layer)`. The engine (`gui::layer`, `gui::focus`, `gui::interact`) keeps the
stack and applies every rule below. Components only answer requests.

### The stack

- Each entry is a node with a `Layer` spec, which holds:
  - `modal`;
  - a `DismissPolicy` (Escape, pointer outside, focus outside, scroll);
  - an `on_dismiss` handler;
  - an optional `FocusScope`;
  - an optional `LayerHandle`.
- The entry's owner is the node that declared the deferred layer the entry sits in (the trigger's side of the
  tree).
- **Stack order is opening order, and paint order follows it**, as reka's stack and portals appended to `<body>`
  have it. The main tree comes first, then each deferred layer in the order it opened: layout keeps each layer's place
  in opening order across frames and lays the layers out in that order. Layers that open in the same frame keep the
  order layout finds them in. A layer declared inside another opens after it, so it is above it. Escape, the top
  focus scope and the modal floor all read this one order: the layer opened last is on top, wherever it is declared.
- An entry inside an inert subtree, or inside an invisible one, is not in the stack. This includes a subtree leaving
  under an exit animation, which motion makes inert: a closing layer leaves the stack as its exit begins. Focus is
  given back and the modal lifts at that moment, not when the animation ends, as reka's `Presence` unmounts the
  content's behaviour first.

### Dismiss requests

- Every request goes to `on_dismiss(&DismissReason)` and is answered with `Dismiss::Close` or `Dismiss::Veto`.
  A veto keeps the layer open.
- The reasons are:
  - `Escape`;
  - `PointerOutside { x, y, kind, button, modifiers }`;
  - `FocusOutside`;
  - `Scroll`;
  - `Programmatic`, which `LayerHandle::dismiss` sends. Every policy takes it.
- A component reads the reason to decide. For example, a modal dialog vetoes a secondary press and a Ctrl+press, as
  reka's `DialogContentModal` does.

### Inside

Inside is defined once, in `Stack::inside`, by ownership rather than by DOM order. Node `h` is inside entry `e` when
any of these holds:

- `h` is in `e`'s subtree;
- `h` is in a layer whose owner, followed transitively, is inside `e` (a submenu or a nested popover is inside its
  menu);
- `e` is not modal and `h` is in its owner's subtree (pressing a popover's own trigger is not a press outside it; reka
  excludes the trigger by hand in each component).

Whether a press is inside is decided by the frame it was hit-tested in, the one on screen (D564). A node removed
since then, by an update that is not on screen yet, was in what it was in then: the presented frame says which nodes
those are (`ShownAbove`), and the press counts as one on the innermost of them that is left. The node itself is not
clicked, nor what took its place, and focus, selection and composed text stay. A finger, which is asked for as it
lifts, is judged by where it went down. Radix (`dismissable-layer.tsx`, a flag set while the event is captured and
`composedPath()`) and Base UI (`useDismiss.ts`, `insideReactTree` and the event's composed path) decide the same way:
once, on the tree the event was dispatched on.

The climb stops at the main tree and at `e`'s own layer. So a dialog's overlay, a sibling of the content in the
content's layer, is outside the content, and a press on it is `PointerOutside`.

This differs from reka. There, every layer after `e` in DOM order counts as inside `e`. Here, an unrelated toast or
panel above a dialog does not count as inside it.

The focus scope uses the same climb without the owner's subtree (`Stack::in_scope`). A popover's trigger is not one
of its Tab stops.

### Escape

- Escape goes first, as any key does, to the focused node's own key handler, then to its text editing, then to its
  ancestors' key handlers. Any of them may consume it, as a filter that clears its text does.
- If none of them consumes it, Escape goes to the **top** live entry whose policy takes Escape, and to no other. The
  entry consumes Escape even when it vetoes.
- Escape is never sent to a layer while an input method is composing (`InputState::composing_now`): the input method
  owns it then.

### Keys no focused node takes (ENGFIX, issue 113, 2026-11-30)

- A key that the focused chain and Escape did not consume goes next to the **floor**: the page's root, or the root of
  the top modal layer's subtree when a modal is open. In the DOM a key goes on to `document`, and everything below a
  modal is inert. It goes there whether nothing is focused or a node inside some layer is focused, as a key from a
  portal bubbles to `document`. A chain that already climbed through the floor does not ask it again. Window
  listeners come after.
- A layer that is not modal and holds no focus (a toaster, a tooltip, a hover card, a popover that focus has left)
  takes no key. Its root is never the target. A layer that wants a hotkey listens on the window, as reka's
  `ToastViewport` listens on `document`. This replaces the earlier rule, under which the top deferred subtree's
  root took the key. That rule let a shown toaster swallow app shortcuts.
- Research: `docs/research-2026-11-30-engfix.md`.

### A key whose focused handler changed the tree or focus (D141, 2026-11-30)

- The focused node and its ancestors are captured by `NodeId` before any user code runs. That is the key's path, as
  the DOM fixes `event.path` at dispatch. After the single refresh, an ancestor on the path is asked only if it is
  live: its `NodeId` is in the refreshed frame, and it is shown, enabled and not below a modal. A removed node's
  handler never runs.
- The target's default actions (text edit, paste, Enter/Space press) run only if the target is still the same,
  focused and reachable node. Escape to the layer, the floor (minus nodes already on the path), window listeners and
  Tab read the refreshed frame and the current focus, as a browser's default actions read the focused area.

### Pointer outside

- A mouse or pen dismisses as the button goes down, on any button, as reka's `pointerdownoutside` does: primary,
  secondary, middle, and the others (`PointerButton::Other(n)`, back and forward being 3 and 4 as the DOM numbers
  them). Only the primary clicks and only the secondary runs `on_secondary_click`.
- A touch dismisses only at a tap (see Gestures), so a pan that starts outside a popover does not close it.
- A press outside is asked of every live entry that takes it, top first. Each one gets its own request.

### Focus outside and scroll

- When focus comes to a node outside an entry whose policy takes focus outside, the entry is asked after the frame
  settles. An entry is not asked in the frame it opened in.
- A wheel, or a pan, that scrolls a container asks every live entry whose owner is inside that container and whose
  policy takes `Scroll`. This is reka's tooltip rule, which closes the tooltip when its trigger scrolls away.

### Modal

- The top modal entry sets the **floor**: the first node of its frame layer. Nodes below the floor take no hit test,
  no hover, no wheel and no press. The compositor also hit-tests a barrier the size of the viewport just below the
  floor. That barrier stops the render thread's wheel scrolling and pointer events too.
- Below the floor, nodes cannot keep focus, and Tab, actions and Escape do not reach them. In AccessKit the modal's
  node is `modal`, and the roots below the floor are `hidden` (reka's `hideOthers`).
- Layers above the modal (its own submenus, or a layer declared after it) stay live.

### Focus scopes

`FocusScope { trapped, cycle, auto_focus, restore, return_to, owner_is_trigger }`. The defaults are not trapped,
cycling, `AutoFocus::First`, restoring, and an owner that is a trigger.

- **Opening.**
  - When a scope opens and focus is not already in it, focus goes to one of:
    - its first Tab stop (`First`);
    - its region (`Region`);
    - a chosen node (`Node`);
    - nowhere new (`Keep`).
  - Engine moves show a focus ring only when the input modality is `Keyboard`.
- **The scope above pauses the one below.** The top live scope is the active one. Tab and the trap apply only to it.
- **Trapped.**
  - Tab and Shift+Tab stay in the scope's stops, cycling at the ends when `cycle` holds and stopping there when it
    does not.
  - A press outside does not move focus out.
  - Focus moved out by code is pulled back to the node inside that held it last, else to the first stop.
- **Not trapped.** A scope that cycles wraps Tab at its ends. One that does not cycle lets Tab go on in the page's
  order.
- **Tab order.** The page's Tab order is tree order, with each deferred layer's nodes placed right after its owner's
  subtree, as a portal placed at the trigger would be.
- **Returning focus.** When a scope closes with `restore` set, focus goes back if the focused node went with the
  scope or is below a modal. It goes back to what held focus as the scope opened, or, if that node is gone, to the
  first focusable node of the owner (its trigger), else to the nearest focusable ancestor. A scope whose owner is no
  trigger (`owner_is_trigger` off: a context menu's area) leaves nothing focused instead. "What held focus as it
  opened" means focus as the previous frame left it whenever the scope's own code moved focus inside it in the frame
  it opened (a menu focuses its content).
- **Focus taken elsewhere is not taken back.** Focus is not returned in these cases:
  - focus moved to another live node since the scope opened;
  - a press on nothing focusable dropped focus;
  - a press outside closed the layer, and it was not a primary press without Control outside a modal layer
    (reka's `hasInteractedOutside`, as its non-modal dialog, popover and dropdown menu set it, and its modal
    popover and dropdown menu for a right click). Focus that went with the layer is then dropped, as a browser
    leaves it on `<body>`.
- A component focuses its trigger itself only where reka does so unconditionally: Escape out of a menu or a
  combobox, and an item chosen. A press or focus outside leaves focus to these rules.
- **Scopes closing together** are handled bottom first, so the outermost one decides where focus goes.

### Input modality

- `gui::focus::modality()` is one engine fact: `Keyboard` after any key, `Pointer` after a pointer move, press or
  touch.
- Every focus move shows a ring exactly when the modality is `Keyboard` as it moves, whoever moves it: the engine,
  a `FocusHandle::focus()`, or `set_focus`. `set_focus(id, true)` says the keyboard moved it, so it makes the
  modality `Keyboard` first. The ring (`focus_visible`) is written only from the modality and cannot disagree
  with it. As `:focus-visible` after a key, code focusing a node while the user is at the keyboard shows the
  ring.

### Focus in view

- What has the focus scrolls into view, by as little as shows it with 4 px around it for its ring (D510):
  - a text field, as it gets the focus, as a phone's keyboard comes up over it, and as it is typed in;
  - any other node, as the focus moves to it with the modality `Keyboard`.
- A field longer than what shows of its page, or typed in, is brought to its caret's line.
- Only what the user can scroll moves: a box that clips stays. While a pointer is down nothing moves, so a mouse
  press on a field that shows in part leaves the page where it is.
- It is asked once per move, keyboard or edit: a user who scrolls away stays there until the next one.

### Gestures

`gui::gesture` holds one state machine per touch or pen contact. A mouse does not go through it: its press is a
click wherever it is released on the same node, as Chrome's `click` is, with no slop; it dismisses as it goes down;
and its secondary button stands for the long press.

- A press released within `SLOP` = **10 px** of where it went down is a tap. 10 px is reka's NumberField distance for
  a touch or pen press.
- A finger's tap beside a control smaller than `TARGET` = **44 px** on screen presses it, to half of what each side is
  short of that; 44 is Apple's figure for a button and WCAG 2.5.5's (D533). The nearest control takes it, and as near
  the one painted last. It is settled as the finger goes down; as it lifts the control has to be there still, shown
  and within that reach, with no layer come over the finger. The tap goes to a point in the control and is one there in
  every way: its focus, its caret, and the word a second one selects. A finger on a control reaches only one next inside
  it, so an action comes before its row. A control reaches no farther than the one it is in: out of a row only the row
  reaches, and its tap goes to what lies in its middle there. A layer's edge, a clip and what covers the control end the
  reach too. A disabled control keeps its place, and one that is not drawn has none. A mouse and a pen point exactly; so
  do a long press, a selection, a pan and a drag.
- A press shows (D534, `interact/look.rs`) at once, but in something that scrolls, where it may be the start of a pan,
  once it has rested for `PRESS_SHOWS` = **100 ms** (Flutter's figure) or lifted as a tap. A tap shows for `PRESS_STAYS`
  = **130 ms** at the least (React Native's), from the frame that first showed it, so a quick one is seen. Its click
  waits for neither. A pan, a long press, a cancel and a control turned off end it at once; a control that moves with the
  finger, a slider's thumb, shows until it is let go. A look that moves the control under the pointer (a button that goes
  down by a pixel) loses no click: let go on its box as it was, it is let go on it, up to `SLOP` away. It
  shows in two flags of the nodes. `Interaction::pressed` is of the node pressed and those above it, as `:active` is.
  `Interaction::hovered` is of the control pressed, and what the finger is on in it, alone: not of the row the control
  is in, nor of what the finger is on beside it. So a control looks under a finger as it looks under a mouse, with
  nothing of its own to say so. No `on_hover` runs. `Interaction::pointed` is a mouse alone, for what a resting pointer
  does and not how a node looks; `Interaction::touched` is a finger alone, for a control that has no look for a mouse.
- A press that moves past `SLOP` is a pan: a drag if a drag handler is under it, otherwise a scroll from where it went
  down. A drag declared along one axis (`Div::drag_along`) leaves a pan across it to what scrolls. What it went down
  on may be made again meanwhile, as an answer being written is: the pan goes on from the nearest node above it. When
  what the screen showed there was already made again as the finger came down, nothing is pressed, and the pan (or the
  wheel) starts from the innermost scroll container it was shown in that is still there.
- A tap is also a drag's start and end where it lifts, so a slider jumps to it; not on a node a finger drags only by
  holding it (`Div::drag_after_long_press`).
- On a control, where nothing scrolls or drags the way the finger goes, it still presses the control: within 70 px of
  it and on no other control, it lifts as a tap. 70 px is Flutter's figure for iOS, not yet tried beside a native app.
- A scroll goes to what scrolls along its larger axis first (`compositor::main_way`), a trackpad's as a finger's.
- A finger that lifts from a scroll while moving leaves it gliding, slowing to 0.998 of its speed each millisecond
  (`UIScrollView`'s normal rate). A touch on what glides stops it and is no tap.
- A touch or pen press held `LONG_PRESS` = **500 ms** within the slop is a long press
  (`UILongPressGestureRecognizer`'s default). It runs `on_long_press`, else the secondary click, and it is no tap;
  where neither is there, it stays a tap. A finger held into one and moved past the slop slides over what opened, as
  a mouse's moves do, and lifts as a release there; one that does not slide picks nothing.
- Two contacts on two controls are each their own; any other second contact ends the tap and the long press of both.
- Moves of `NOISE` = **0.01 px** or less are not moves.

### Inert

- `Div::inert(true)` makes a subtree, and every layer declared in it, take:
  - no hit test;
  - no focus (handles there are not focusable);
  - no Tab stop;
  - no layer entry;
  - no accessibility node.

### Relations

- `Div::node_ref(NodeRef)` names a node.
- `labelled_by`, `described_by`, `controls`, `owns` and `active_descendant` set AccessKit relations by `NodeRef`.
- A relation is sent only to targets present in the tree. When a target appears or goes, the node that points at it
  is sent again.

## Consequences

- Overlays in `crates/shadcn` keep their look and lose their behaviour code:
  - dialog, alert dialog, sheet and drawer: modal, trapped, Escape, and the overlay when allowed;
  - popover: a non-modal scope, with `open_auto_focus(false)` mapped to `Keep`;
  - tooltip: Escape, pointer outside and scroll, never focus outside;
  - hover card;
  - combobox;
  - navigation menu panel;
  - menus: the root's content is the menu's layer, modal except in a menubar; Escape from any level closes the whole
    menu and focuses its trigger; a press or focus outside only closes it.
  - combobox: a scope that does not trap, as its popover's; Escape focuses the trigger.
- A dialog now focuses its first Tab stop as it opens, as reka's `FocusScope` does. Before this change it dropped
  focus to nothing.
- `on_click_outside` is gone. A layer and its dismiss policy replace it.
- `primitives` (S6b) builds reka's parts on these facts and does not reimplement them.

## Revisit when

- The platform reports pen input apart from touch. Today a pen arrives as a touch with an altitude
  (`PointerKind::Pen`), and its barrel button is not reported, so a pen has no secondary press.
- A layer needs to be raised without reopening (a window-like panel brought to the front on a press): opening
  order would then become "last raised" order.
