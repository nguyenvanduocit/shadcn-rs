# Text selection: how native feels, and where ours does not

Asked by the user on 2026-12-24. Research only; nothing here is built. It covers text inputs, `SelectionArea`
(ADR-0059) and what cove ships today.

## How it was found

- **macOS**: `NSTextView` (macOS 26) driven by a script with real `NSEvent`s, its selection read after each gesture.
- **Ours**: the same gestures through `Scenario` in a throwaway test at `a342859c`, plus the code.
- **Peers**: sources on their main branches, read 2026-12-24. Flutter `selectable_region.dart` and
  `text_selection.dart`, AOSP `Editor.java`, Compose `SelectionAdjustment.kt`, Blink `selection_controller.cc`,
  WebKit `WKTextInteractionWrapper.mm`. Line numbers are of those copies.
- **Apple**: the UIKit headers of the iOS 26.2 SDK, "Adopting system selection UI in custom text views", WWDC23
  session 10058, and the Human Interface Guidelines page on edit menus.
- **Not measured**: a real iPhone. The iOS column comes from Flutter and WebKit, which copy or use UIKit, and from
  Apple's documents. Handle, loupe and haptic timing must be compared by hand on the phone.

## Why it feels bad

1. **Selection has no unit.** Native text remembers whether a selection was made by character, word or paragraph, and
   every later move uses that unit. Ours keeps the first word whole and then moves by character.
2. **A selection cannot be corrected by touch.** There are no handles, so a wrong end means starting again. There is
   no loupe, so the finger hides the text being chosen, and no haptic says that it moved.
3. **The menu is lost.** Any scroll closes it for good, and a tap on the selection clears it.
4. **There are three implementations.** Inputs, areas and cove's `TranscriptSelection` each have their own gestures,
   so each lacks something different. The replies in cove, the text most often selected, use the poorest one.

## Mac: measured side by side

Text: `alpha beta-gamma delta, epsilon`, then a second paragraph.

| Gesture | `NSTextView` | Our area | Our input |
|---|---|---|---|
| Pointer over the text | I-beam | **Arrow** | I-beam |
| Double click `beta` | `beta` | `beta` | **Nothing** |
| Triple click | Paragraph | Line | **Nothing** |
| Double click `beta`, drag into `delta` | `beta-gamma delta` | **`beta-gamma d`** | No word to extend |
| Triple click, drag into paragraph 2 | Both paragraphs | **`… epsilon` + `second`** | As above |
| Double click, then Shift-click in `epsilon` | To the end of `epsilon` | By character (code) | By character (code) |
| Shift+→, ⇧⌥→, ⇧↓, ⇧⌘→ | Extends | **Nothing** (⇧→ run, the rest by code) | Extends |
| Time between two clicks | The system setting | **Fixed, 500 ms** | - |
| Highlight on a line whose end is selected | Fills to the edge | **Stops at the last letter** | Same (code) |
| Blank line, gap between paragraphs | Filled | **1 px sliver, bare gap** | - |
| Window not active | Grey | **Same blue, pixel for pixel** | Not run |

- **The click time matters on this Mac**: its double-click interval is set to 2.0 s. In any native app two slow clicks
  select a word. In ours, clicks 700 ms apart select nothing (`gesture.rs:44`, `MULTI_CLICK`).
- An area's highlight is fixed, `#0366d6` at 30 % (`layout/place.rs:18`), while shadcn's input uses the theme's primary
  colour at 35 % (`shadcn/src/input.rs:188`). So one app shows two selection colours, and neither is the system's.

## iPhone

| Gesture or feedback | iOS | Ours |
|---|---|---|
| Hold before a word is selected | 500 ms (Flutter `constants.dart:29`) | **700 ms**, taken from a web context menu (`gesture.rs:28`). 550 ms selects nothing |
| Haptic as it selects | Yes (`selectable_region.dart:1014`) | **None** anywhere in gui |
| Handles | Shown as the hold begins (`:1022`), before the menu | **None** |
| Moving the finger after the hold | By word (`:1028`) | **By character** |
| Loupe | Above the finger, 80 × 47.5, hidden when the finger goes too far below the line (`magnifier.dart`) | **None** |
| Double tap | Selects the word, menu on lift (`:778`, `:980`) | **Nothing** |
| Tap on the selection | Shows or hides the menu, selection kept (`:943`) | **Clears the selection** |
| Scroll with the menu open | Hidden, then **shown again** (WebKit, `HideEditMenuScope`) | **Closed for good** (D498) |
| Hold in a focused input | Moves the caret, with the loupe | Selects the word |
| Menu | Copy, Select All, Look Up, Translate, Share | Copy, Select all, the app's own |

## Android and Windows, where they add a rule

- **Word when growing, character when shrinking.** Android and Compose grow a handle's selection by word and shrink it
  by character, and snap to words on a new line (`Editor.java:6230-6402`, `SelectionAdjustment.kt`,
  `CharacterWithWordAccelerate`). It is fast one way and exact the other. Best rule found for handles.
- **The lifting finger is ignored.** Android goes back to where the handle rested if it moved in the last 150 ms
  (`Editor.java:5172`, `filterOnTouchUp`). Without it the end jumps a letter as the finger leaves.
- **Lines are sticky.** The finger must pass a line by a margin before the handle changes line (`:6247`).
- **The toolbar hides while a handle moves** and returns after (`:1810`). A haptic ticks at each new position (`:5346`).
- **Windows hides its grippers while one is dragged** and shows text commands by a tap on the selection.

## SwiftUI is not the model

`Text(…).textSelection(.enabled)` on iOS offers only the whole text, with no range. UIKit's `UITextView` and Safari are
the bar. HIG: prefer the system's edit menu, let people select text that is not editable but not control labels, put an
app's commands after the system's, and avoid other controls that do the same.

## Cove today

Replies do not use `SelectionArea` yet (T-123 steps 5 and 6). `chat_text.rs`, `formatted`, never reads the click count,
so replies have no double or triple click. They also have no right click, no scroll while dragging and no Shift-click.
Steps 5 and 6 fix the last three and give a word on double click. They fix nothing in the iPhone table except the
menu's place, because the area lacks the rest too.

## Proposal

**One selection engine for inputs and areas.** A pure function takes the anchor's range, the unit (character, word,
paragraph), the point and the rule (fixed unit, or word growing and character shrinking) and returns the range. Mouse,
finger, handles, Shift-click and keys all call it. Inputs and areas differ in where the range is stored, not in how it
is made.

| Step | What the user notices | Size |
|---|---|---|
| **1. Mac basics** | I-beam; double and triple click in inputs; drags and Shift-click by unit; Shift with the arrows in an area; the system's click time | M |
| **2. Look** | Lines filled to the edge, blank lines and gaps filled, the accent colour, grey when inactive | S |
| **3. Touch basics** | 500 ms, a haptic, by word, double tap, tap on the selection toggles the menu, the menu returns after a scroll | M |
| **4. Handles and loupe** | Both ends can be corrected, with the text under the finger in sight | L |
| **5. System commands** | Look Up, Translate, Share; dragging selected text out | M |

### Decisions it needs

- **ADR-0059 lists handles and the magnifier as "Not in it".** Step 4 reverses that. Recommended: without them touch
  selection stays unusable for anything but one word.
- **D498 changes**: a hold extends by word, and the menu returns after a scroll.
- **System UI or our own in step 4.** Recommended: draw the handles ourselves and use the system's loupe and haptics.
  - `UITextLoupeSession` works on any view and needs no `UITextInput` (WWDC23). Whether it magnifies Metal content is
    not documented (LOW): try it on the phone first. If it does not, draw the loupe in the compositor.
  - `UITextInteraction` brings every gesture, but needs `UITextInput` over our text and its own recognizers beside our
    render-thread scrolling, and replay could not reproduce it.

### Traps others hit

- **Double tap and drag blocked scrolling** in Flutter (#152420, #150897): after a tap that stopped a fling, the next
  swipe was taken as a selection. A second tap may claim a drag only when it lands on the first and the list is still.
- **Handles missing on a long press on iOS** in Flutter (#59600, fixed in #63994): a platform special case, which many
  tests had asserted. Compare with the phone, not with a test written from memory.
- **Words across a line break** (hyphens, CJK): snap within the line touched (Compose, `snapToWordBoundary`).

### How each step is checked

The two tables are the acceptance list. The Mac rows become scenario tests with the values measured above. The iPhone
rows are compared by hand with Safari on the same phone, side by side.
