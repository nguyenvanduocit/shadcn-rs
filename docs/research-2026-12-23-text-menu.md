# Selecting in a text input by touch (cove T-098)

Contract: a finger held on a text input selects the word there, its moves extend the selection, and a menu for the
selection opens as it lifts (`crates/gui/src/text_menu.rs`, `InputState::hold_text`). No handles and no magnifier.

The peer index and `references/` were not on this machine, so the peer below was read from its public `master` on
2026-12-23, by method name rather than line.

## Flutter

`packages/flutter/lib/src/widgets/text_selection.dart`, `TextSelectionGestureDetectorBuilder`, and
`editable_text.dart`:

| Question | Flutter | Here |
|---|---|---|
| What a long press selects | Android: the word. iOS: the word when unfocused or read-only; a focused editable field gets a caret that follows the finger | The word, always: there is no magnifier to place a caret with |
| How a move extends | By words, from the first word | By characters, the first word kept whole |
| When the toolbar opens | `onSingleLongTapEnd` | As the finger lifts |
| What closes it | Changed text (#108673), a scroll's start, blur, cut, copy, paste | The same, by one rule: the menu is for one revision and one selection of a focused input |
| After a scroll | It opens again if the value is unchanged (#179164 was a bug in that) | It stays closed |
| Password | Selected as one word; not cut nor copied; pasted into | The same |
| Read-only | Copied, not cut nor pasted into | The same |
| Cancelled press | Cleans up only | The same |

Cancelling after unmounting crashed there (b/425840577): failure class 3 here.

## Decisions the peer does not settle

- **The keyboard waits for the lift.** Focus moves at the long press, so a phone would raise its keyboard under the
  finger and move the text being selected. `ime_target` keeps its last answer while a contact is held on an input.
- **Where the menu is** comes from the frame laid out, in the layout's settle: an input that moves (the keyboard, a line
  added above) moves the menu in the same frame.
- **The nearest rule wins**: `on_long_press` or `drag_after_long_press` on the input or inside it comes before selecting;
  one around it comes after.

## Tests

`crates/gui/tests/text_menu.rs`, plain and with `GUI_COLD_CHECK=1`: the gesture, what closes the menu, the modes, an
input that goes while held or while its menu is open (class 3), and scrolling past the edge.
