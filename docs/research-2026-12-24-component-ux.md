# Components: how native behaves, and where ours do not

Asked by the user on 2026-12-24, after the same study of text selection
([research-2026-12-24-text-selection-ux](research-2026-12-24-text-selection-ux.md)). The tables say how it was at
`2a8c5714`.

Built since: iPhone 1 to 4, the carousel's and the slider's swipe across their axis, and sliding over a context menu's
items after the hold (D505, ADR-0024 "Gestures"); iPhone 6 and 7 and Mac 1 and 8 without Page Up and Down (D507);
Mac 2, 5, 6 and 7, and the tooltip that opened as a menu gave focus back (D508); toasts clear of the notch and the
home bar; iPhone 5 and Mac 3 (D510), at once and not yet with the keyboard's own curve.

## How it was found, and how sure it is

Four readers compared our code at `2a8c5714` with the iOS and macOS 26.2 SDK headers, Apple's Human Interface
Guidelines, and the sources of Flutter, Chromium, WebKit and Firefox where Apple publishes nothing. Their main claims
were then checked again. Each row says how:

- **Run**: acted out in a throwaway `Scenario` test on 2026-12-24, with the result given.
- **Code**: the code path was read twice, by the reader and again for this note.
- **Read**: read once, by the reader alone. Check it before building on it.

Nothing was tried on an iPhone, in a live window or beside a native app. Sizes: **S** is one place, **M** several
places or a new rule, **L** a new mechanism. Lines of `interact.rs` are those of `2a8c5714`.

Covered: every component in `crates/shadcn`. Looked at only lightly: navigation menu, command ranking, charts.
Not covered: Windows, Linux, Android (D302).

## The worst, by how often they are met

### On the iPhone

| # | What happens | Native | Cause | Size | Sure |
|---|---|---|---|---|---|
| 1 | **A flick stops dead.** 1,560 px/s: at 300 px as the finger lifts, at 300 px a second later. | Glides on | `contact_up` drops the speed (`interact.rs:4310`); no fling is made for a finger | M | Run |
| 2 | **A page sticks on a wide block.** 120 px up with 10 px sideways over a table or code block: the page moves 0, the block 10. | The main direction wins | `wheel_moves` takes any sideways movement (`compositor/scroll.rs:1648`), and the first box to take it keeps the gesture | S–M | Run |
| 3 | **Taps are lost.** Held 600 ms on a plain button: no click. Slid 12 px inside a 200 px button: no click. | Both click | Every press may become long, handler or not (`gesture.rs`, `due`); 10 px ends a tap for good (`moved`); a second finger ends both (`not_single`) | M | Run |
| 4 | **A held finger picks a menu item by itself.** A hold 10 px from the right edge that drifts 6 px picks the first item; at the bottom edge it picks "Delete". Away from the edges up to 9 px picks nothing. | Nothing is picked before the finger really moves | The lift counts as a release wherever it is (`interact.rs:4345`), and the menu is pushed under the finger (`placement.rs:150`) | S | Run |
| 5 | **The keyboard hides the field.** Field at 540 in a window of 600, keyboard 300: focused, scrolled 0. | Scrolls it into view | Nothing scrolls to what gets focus; only a screen reader and text selection do | M | Run |
| 6 | **Return does nothing in a text area.** | New line | winit sends the character `\n`; `typed` drops control characters, and only the named Enter adds a line | S | Code |
| 7 | **No keyboard for passwords, dates and times.** | Keyboard or wheels | `InputMode::composes` decides both "takes an input method" and "opens the keyboard" (`element.rs:1706`) | S | Code |
| 8 | **Always the plain keyboard.** No email, number or one-time-code keyboard, no label on Return, no autocorrect, perhaps no Telex. | `UITextInputTraits`, `UITextInput` | winit 0.30 has an empty `UITextInputTraits` and only `UIKeyInput` | L | Code |
| 9 | **Nothing shows a press.** | Dims at once, back when the finger leaves | A button's look reads `hovered()` alone (`shadcn/src/button.rs:288`); toggles and accordion rows too, by the reader alone | M | Code |
| 10 | **Send closes the keyboard**, as does any button. | A button leaves the field focused | A press on anything not focusable clears focus (`interact.rs:2623`) | S | Code |

### On the Mac

| # | What happens | Native | Cause | Size | Sure |
|---|---|---|---|---|---|
| 1 | **An unfinished Telex word is lost.** `toi la ` + `việt` being typed, then a click in another field or Tab: `toi la `. A click elsewhere in the same field moves the word there: `tviệtoi la `. | The word is kept where it is | `end_composition` types nothing (`edit.rs:779`). The right-click menu already commits it (`interact.rs:3174`) | S | Run |
| 2 | **Enter runs another row than the one expected.** In a command list with the mouse at rest on it, typing `new` and Enter ran `newer`, the row that came under the mouse, not `new file`, the first. | A mouse at rest chooses nothing | Hover runs again when rows move (`interact.rs:2266`), and `command`, `select` and `listbox` highlight on hover. Menus are guarded (`menu.rs:1071`) | S | Run |
| 3 | **Tab goes out of sight.** Focus on a button 1,500 px down: scrolled 0. | Scrolls to it | As iPhone 5 | M | Run |
| 4 | **The emoji picker and dictation insert nothing.** | Inserted | winit's `insertText:` sends text only when some is marked (`macos/view.rs:410`) | M | Code |
| 5 | **Tooltips flash** as the mouse crosses a toolbar. | About half a second | The delay is 0, as in shadcn's web version (`tooltip.rs:21`). cove has 21 tooltips and sets none | S | Code |
| 6 | **A menu takes two clicks.** | Opens as the button goes down; drag to an item, let go | It opens on the click (`dropdown_menu.rs:118`). Select and the menubar already do as native | S | Code |
| 7 | **A focused number changes while scrolling.** 20 trackpad events of 2 px took 5 to 25. | Not checked | One step per event, on by default (`number_field.rs:641`) | S | Run |
| 8 | **The editing keys of every Mac field are missing**: ⌃A, ⌃E, ⌃K and the others, Page Up and Down; Tab into a field does not select it. | `StandardKeyBinding.dict` | Not in the key table (`interact.rs:5449`) | S | Code |
| 9 | **Native select shows no list.** On an iPhone without a keyboard its value cannot be changed. cove uses it on the plan approval card. | Opens a menu | `gui` cannot show the system's list (`native_select.rs:1`) | M, or S by using `select` in cove | Code |
| 10 | **The first key after a Telex word may be lost**: Return, Tab or an arrow that ends it. | Ends the word and acts | winit returns early after a commit (`macos/view.rs:426`; winit #4478 reports it for Korean) | M | Code; Telex not tried |

## What most of them share

1. **A touch is handled as a mouse with a slop.** iPhone 1 to 4 and 9 are one missing piece: a rule for what a finger
   means over time (speed as it lifts, the main direction, a margin around what was pressed, a hold only where
   something waits for one).
2. **Nothing brings focus into view.** One rule in the engine closes iPhone 5 and Mac 3.
3. **Values came from the web libraries.** The 0 ms tooltip, opening on click, one step per wheel event and the 40 px
   drawer are shadcn's or reka's. They are right for a browser page and wrong in an app. Changing them departs from
   the port, so each needs a row in `docs/decisions.tsv`.
4. **winit's text input is thin.** iPhone 8 and Mac 4 and 10 cannot be fixed above it. On iOS `gui-display` now has a
   text input view of its own (ADR-0060), which the rest of iPhone 8 can build on.

## The rest, by component

| Component | Gap | Size | Sure |
|---|---|---|---|
| Scrolling | No rubber band at an edge | L | Read |
| Scrolling | Rows show as pressed as soon as a scroll touches them; native waits a moment | M | Read |
| Scrolling, iPhone | No tap on the status bar to go to the top, no pull to refresh, no drag to dismiss the keyboard | M | Read |
| Scrollbar, Mac | "Always show", "jump to the spot" and Option in the track are ignored; the thumb of a plain scroller cannot be grabbed; 10 px, never wider | M | Read |
| Keyboard, iPhone | The page jumps in one step; the notification's duration and curve are not read | M | Code |
| Carousel, iPhone | A vertical swipe on a slide does not scroll the page | S | Code |
| Carousel, Mac | Two fingers jump a slide after 30 px and do not carry it | M | Read |
| Drawer | Closes after 40 px or 0.3 px/ms, whatever its height; native asks for about half | S | Code |
| Drawer | A list that reaches its top mid-pull does not hand over to the drawer | M | Code |
| Drawer | Opening by its edge does not follow the finger; a tap on the grabber does nothing | M | Read |
| Dialog, sheet, drawer | One closed or grabbed halfway through opening jumps to its end first | M | Read |
| Sheet at the bottom, iPhone | Cannot be swiped down | S | Read |
| Popover, date picker, iPhone | A small panel where native has a sheet; a tap outside also presses what is there | M | Read |
| Popups, iPhone | Can sit under the notch or the home bar: no component reads the safe area, toasts included | S | Code |
| Menu rows, iPhone | 28 to 32 px high; Apple asks for 44 | S | Read |
| Checkbox, radio, switch | The target is as small as the drawing (16 px, 18 px); only the slider has more | S | Code |
| Switch, tabs | Cannot be slid | M | Read |
| Slider | A finger scrolling the page over it changes it, and it jumps to the finger | M | Code |
| Context menu, iPhone | Sliding after the hold lights up no item; nothing shows which item the menu is for | M | Code |
| Context menu, Mac | A right press dragged to an item and let go does nothing | S–M | Code |
| Menus, tooltip | May stay open after Cmd-Tab | S | Code, needs a live check |
| Submenu, menubar panel | Taller than the window: its last items cannot be reached | S | Code |
| Dropdown, context menu | Arrow keys do not scroll a long menu | S | Read |
| Tooltip | Opens as focus comes back to its trigger from a menu | S | Code |
| One-time code | Paste only with ⌘V, so not at all on an iPhone | S | Code |
| Combobox, command | The list waits for the end of a word being composed | S | Read |
| Date field | `1/2/2025` does not move on at the slash; the month becomes 12 | S | Read |
| Calendar | First weekday, language and 12 or 24 hours are not the system's; three languages | M | Code |
| Listbox | A click toggles; no ⌘-click, no Shift-click for a range | M | Code |
| Lists | Page Up and Down go to the first and the last row | S | Code |
| Tree | A folder cannot be selected without opening or closing it | S | Code |
| Table | No sorting, resizing or selection | L | Read |
| Rows | No swipe actions, no reordering | L | Read |
| Dragging | Files can be dropped in; text cannot, and nothing can be dragged out | L | Read |
| Spelling, replacements | None | L | Read |
| Alert, Mac | Return cancels, as Cancel has focus; ⌘. does nothing | S | Code |
| Progress | No bar for an unknown duration | S | Code |
| Sidebar rail | Shows the resize pointer and cannot be dragged | S | Read |
| All motion | The system's "Reduce motion" is not read; only the app's own setting is | S | Code |
| Caret | 1 px and square; blinks beside a selection | S | Read |
| Tab, Mac | Stops at every button; native does so only when the user asks for it | M | Read |
| Right to left | Menu side, toggle group corners, pagination arrows | S | Read |
| VoiceOver | A context menu cannot be asked for | S | Read |

**Haptics** (`crates/gui/src/haptic.rs` has the selection tick since D504): a switch, the ends of a slider, a step of a
number or of tabs, a context menu opening, a drawer's stop.

## As good as native already

- **Mac trackpad**: the system's own momentum; fingers put down stop a glide.
- **Select and menubar**: press, drag and release; the diagonal way to a submenu; typing to find a row.
- **Closing**: Escape, a press outside a modal menu does nothing else, focus returns.
- **Placement**: popups turn over when there is no room, and stay above the iPhone's keyboard.
- **Splitter**: a wide target, collapsing, keys.
- **Edge swipe back**, by finger and by trackpad.
- **A drawer** pulled from a list at its top; one swiped away leaves from where it was let go.
- **Undo** in groups; ⌘ and ⌥ with the arrows and Backspace; the input method's window follows the caret.
- **Buttons**: letting go outside cancels; no hover stays after a touch; the focus ring shows for the keyboard only.

## Open questions

- **For the user**
  - Should a press on a button or on empty space leave the text field focused? iOS and macOS do; the web does not. It
    keeps the keyboard up after Send.
  - Should the project carry a patched winit, as it carries a patched wgpu? Mac 4 and 10 need it (winit #4478 and
    #4749).
- **To try on an iPhone**: how far from a button a finger may be let go (Flutter has 70 px), the rate a glide slows
  at (Flutter has 0.998 per ms), when a native sheet closes, whether Telex types at all, haptic strengths.
- **To try on a Mac**: whether Return is lost after a Telex word; whether menus stay open after Cmd-Tab; how native
  number fields take a scroll.

## Suggested order

1. **Touch** (iPhone 1 to 4): the most often met, and one rule. Each has a result above to test against.
2. **Small and certain**: Mac 1, 2, 5, 6 and 7, iPhone 6 and 7.
3. **Focus in view** (iPhone 5, Mac 3), with the keyboard's own curve.
4. **Presses that show** (iPhone 9), larger targets, and focus kept by buttons if the user agrees.
5. **Text input below winit** (iPhone 8, Mac 4 and 10), if the user agrees.
