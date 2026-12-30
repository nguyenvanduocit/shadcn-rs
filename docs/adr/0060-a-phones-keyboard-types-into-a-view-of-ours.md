# 0060. A phone's keyboard types into a view of ours

Accepted 2026-12-25 (agent, D518, cove T-149; the view's place D525, cove T-161). Built. Adds sites to [0029](0029-one-crate-holds-the-os-display-boundary.md).

## Problem

Holding delete on an iPhone took one character and stopped. winit's iOS view is a `UIKeyInput` alone. UIKit gives such
a view one `deleteBackward` however long the key is held. A comparison app with both kinds of view, driven by real
touches on a Simulator (iOS 26.3), showed it: `UIKeyInput` got one delete in three seconds; `UITextInput`, over a real
text, got a character every 0.1 s and then whole words.

## Decision

1. **`gui-display` owns the view the keyboard types into** (`uitext.rs`), a `UITextInput` of its own in the window,
   beside winit's view, as Flutter has one beside its drawing view. It draws nothing, takes no touch and lies at the
   caret. It is the first responder while an input has the focus. winit is not patched.
   - It is not inside winit's view (D525). UIKit gives the focus a view lets go of to the nearest view around it that
     takes keys. winit's does, so the keyboard stayed up for it after the input had gone.
2. **It edits a copy of the text** (`typing.rs`, `Doc`, no UIKit in it). What the keyboard does to the copy goes to the
   app as what a keyboard has always sent: characters, Backspace, the left and right arrows, and composed text. So
   `on_key_down`, undo and a terminal work as before, and the engine has no new input.
   - UIKit selects what it is about to replace, then deletes it: such a selection is told only as the Backspaces that
     delete it. Telex on the plain Vietnamese keyboard retypes the end of a word this way.
   - A caret UIKit moves goes there by arrows. They are visual and UIKit's offsets logical, so in right-to-left text
     it moves the other way, and the next step corrects the copy.
3. **The app's text corrects the copy.** After each frame and input the UI tells the text typed into, with the number
   of the last thing typed that is in it (`InputState::typed_into`, `Told::Typed`). An answer older than the last thing
   typed is passed over: another follows it. Where it differs (a message sent, a word completed by the app), the
   keyboard is told that the text changed.
4. **Where the text is not known** (a terminal's `on_ime`), the copy holds what was typed since the last Return after a
   character that shows nothing, U+200B or U+2060, one for the other with each delete: UIKit stops where there is
   nothing to take, or where nothing changes.
5. **What the keyboard offers is as it was**: no autocorrection, no capital at the start of a sentence, no smart quotes.
   A password is `isSecureTextEntry`.

6. **In a browser the view is a textarea of the page** (D585, `web.rs`, `web/host.js`). It holds the same copy. A page is
   not told what was put where: iOS's correction comes as `insertReplacementText` with no range. So the copy is compared
   with what the textarea became (`Doc::became`), up to the caret, where an edit ends. Unlike point 5, the page's keyboard
   corrects and suggests.

## Rejected

- **A patched winit**: a fork to publish and to carry, for what a view of our own does.
- **A timer of ours while the key is held**: UIKit does not say that the key is held.
- **Only the blank characters of point 4, everywhere**: UIKit could not go on by words, and Telex could not read the word.

## Not in it

Autocorrection and suggestions, the keyboard's kinds (email, number), moving the caret by a hold on the space bar
beyond what UIKit does with one place for every point, and iOS's own selection view. The Mac's keyboard is winit's.
