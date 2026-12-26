# ADR-0059: Text that is no input is selected in an area

Status: accepted 2026-12-24 (the user, cove T-123), Select all being the whole message. Steps 1 to 4 are built in gui and shadcn; cove's text (5 and 6) is not in an area yet.

## Context

gui selects text in text inputs only:
- `TextMenu` holds a `TextField` (`crates/gui/src/text_menu.rs`), and a secondary press looks for a node with a field
  (`interact.rs`, `menu_input`).
- Drag, long press, autoscroll and a screen reader's `SetTextSelection` all go through a field too (`selects_in`,
  `hold_text`, `autoscroll`, `access.rs`).

Issue CHATCN-B02 has recorded this since 2026-12-03. Cove works around it twice:
- **Read-only inputs** (`chat_text::plain`) for thoughts, tool output, sent words and terminal blocks. Each is an
  editor that never edits, and a selection cannot leave it.
- **A selection of its own** (`TranscriptSelection`, `chat_text.rs`) for replies and sent messages: hit testing,
  ordering, highlight, keys, long press and toolbar, in the app. gui cannot see it, so it has no right-click menu, no
  autoscroll and no selection for a screen reader.

What can be built on already exists: `TextRef` geometry and `TextMark` fills (D258), span nodes for links (ADR-0044),
`word_at` and `hit`, rows a list keeps mounted outside its window (`virtual_list.rs`, `pin_rows`), and the menu.

## Decision

1. **An area owns one selection.** Every `text` and `text_spans` under it joins by itself; the nearest area wins.

   ```rust
   let area = SelectionArea::new();                 // Copy, like TextField
   div().selection_area(&area)                      // its text can be selected
   div().selectable(false)                          // a subtree left out: footers, step headers, buttons
   div().selection_group(SelectionGroup::new(key))  // one message
   div().selection_group(SelectionGroup::new(key).copies(typed))

   area.selected() -> Option<Selected>              // tracked
   area.clear(); area.copy();
   ```

   `Selected` has the text, its bounds, the groups it touches in reading order, whether the press has ended, and by
   which pointer. gui knows no message, quote or fork: an app maps a group's key to its own data.
2. **Order is tree order.** Text of separate paragraphs is joined by a blank line, as cove joins it today. Texts that are
   the lines of one (`selection_lines`, a code block's) are joined by a line break. The cells of a row
   (`selection_cells`) are joined by a tab, and the rows of a table (its `selection_lines`) by a line break, so a table
   pastes into a sheet as one (D539, "A table is copied as rows of cells" below).
3. **Groups.** Select all and ⌘A select the group of the last press, or the whole area when it has none. With
   `copies`, Copy of a whole group writes that text, so a message copies as it was typed.
4. **Gestures** are an input's, by the same functions (`text/unit.rs`). A selection is made by a unit: one press puts
   the caret, two select a word, three a paragraph, and a finger held selects a word. What it was made with stays
   selected whole, and a drag, a Shift press and a moved finger extend it by that unit. Shift with the keys that move
   a caret moves an end, over the ends of the texts too. On macOS and iOS a selection has two ends and no direction:
   a Shift press moves the nearer one, and the first key after a double click the one it points to. Two presses are a
   double click by the time the user set for the system. The pointer is an I-beam over the text and while it selects.
   A press that does not move still opens a link. A control under the press keeps it. A box that takes focus only for
   its keys to scroll it, as a code block's, is no control: its text is selected with the text around it.
   A finger is held 500 ms, and the phone ticks as the word is selected. Its taps count as presses do, so two select a
   word and three a paragraph; a link or a control under them takes them itself. A tap on what is selected keeps it
   and closes or opens the menu, and so does one at an input's caret. The menu is away while the text scrolls and
   comes back once it rests (D504).
5. **The menu is the one that exists.** `TextMenu` is for a field or for an area. An area is never editable, so
   the menu has Copy and Select all (D500). An app adds its commands to the bar of a touch with
   `area.actions(|selected| vec![TextAction::new("Add to chat", run)])`, as UIKit's edit menu and Flutter's
   `contextMenuBuilder` let it, so a phone shows one bar and not two.
6. **Rows stay while they hold selected text.** A list pins them, as it pins the focused row. A drag held past the
   edge scrolls the container the area's text is in.
7. **Text that changes** keeps its selection while the selected bytes are the same, so a reply being written can be
   selected in. Otherwise the selection clears.
8. **A screen reader** gets the selection of each paragraph and may set it. One selection over several paragraphs
   is told as each paragraph's own part. A paragraph holding a link or an inline object is read piece by piece, as
   before, and has no selection told: AccessKit reads one only over the runs of a label. On iOS its adapter sets a
   selection in inputs alone.
9. **After a mouse drag** the app's commands open on the same bar, alone: Copy and Select all are the right click's
   and the keys'. An area says what is painted behind its selection (`area.color`).
10. **It looks as the system's own text does**, in an input of several lines and in an area alike (`text/band.rs`). A
    line the selection goes on past is filled to the edge of its box, so a blank line shows, and so does a line break
    alone. In an area the space between two paragraphs of one group is filled too; between groups it is not, nor
    where the edge of a box lies between them (D531): a box, from either text up to the nearest one that holds both,
    that paints itself or clips, as the frame has it now. So paragraphs, a list's items and the lines of one code block
    join, and a table's cells, a code block and a quote's bar keep the space around their text. What is
    painted is one blue for every text, light under dark text and deep under light text, or the colour the app names.
    In a window without the keyboard it is the grey of that. The accent colour the user set for the system is not read.
    A line's fill ends on a whole device pixel, the one the next line's starts on (D532).
    A window has one selection: a press in an input ends the area's. An input draws no caret while anything in it is
    selected.
11. **What a finger selects has handles**, in an area and in an input alike (`text/handle.rs`, `interact/handle.rs`,
    D513). They are UIKit's: a line at each end, a knob above the first and below the last. A finger that goes down
    within 44 px of one and moves, or holds, moves that end by the character, however the selection was begun. The end
    keeps its distance from the finger, may pass the other end, and never leaves nothing selected. The phone ticks as
    it moves, and the bar waits for the lift. A tap on a knob is a tap on the selection. A mouse or a key that selects
    gives none. The engine paints them with the text, so they move with every scroll of what the text is in; an app
    places nothing. In an input they hang out of its box, and an end scrolled out of it has none. The bar is put
    beside the handles too.
12. **A finger held in an input that takes edits holds the caret** on macOS and iOS (D514), as UIKit's own fields have
    it: the caret goes where the finger is and with it, by the character, and nothing is selected. Its lift opens the
    menu only in an empty input, to paste. Two taps select the word, and a tap at the caret has Select on its bar
    (`TextMenu::select`). Elsewhere, and in text that is only read, a finger held selects the word.
13. **The bar is there while its words are** (D516): none of the selection in sight (scrolled out, in a row no list
    has built, or under what the system draws over the window) puts it away, and it is back once some of it is.
14. **The system magnifies what the finger covers** (D517): iOS's own loupe (`UITextLoupeSession`, iOS 17) is over the
    end that moves, or over the caret an input has instead, as long as a finger selects. The engine says where
    (`interact/loupe.rs`), a value of the frame on screen as the input method's area is, and the platform thread shows
    it. A caret held does not blink. A mouse and a pen have none, nor has any other system.
15. **The system looks the selection up and shares it** (D520), on macOS and iOS: "Look up" and "Share…" end the menu of
    a right click, and the bar of a touch over text that is only read, after the app's own commands. An input's bar has
    neither, to stay on one line, nor has the bar of a mouse drag. A password is never given. Look up gets the text and
    Share what Copy takes. Look up is there though no dictionary has the word: its sheet searches the web too. The
    engine says what is asked and where the text stands (`services.rs`), and the platform thread asks the system.
16. **Selected text goes along with the mouse** (D522), on macOS: out of an area or an input, into any app that takes
    text. One press on the letters of a selection holds it, and what the pointer does next says what the press was
    (`interact/carry.rs`). Moved after 150 ms it takes the text Copy has along, as Blink and WebKit time it there; moved
    sooner it selects from where it went down; let go it is a click, which clears the selection only then. It is always
    a copy: nothing leaves an input. A password is never given, and a node with a drag of its own keeps its press. The
    drag is the system's (`gui_display::services::drag`), which has the pointer from then on, its release too.

## A table is copied as rows of cells (D539)

`Div::selection_cells()` says that each child of a node is one cell of a row, whatever texts it holds. The table is the
node around the rows that has `selection_lines()`; groups of rows between the two change nothing. shadcn's `table`,
`table_virtual` and rows mark themselves.

What Chrome puts on the clipboard for an HTML table is the start (Blink's `text_iterator.cc`,
`ShouldEmitTabBeforeNode` and `ShouldRepresentNodeOffsetZero`, and Chromium 145 run on 2026-12-26). As there: a tab
between cells, a line break between rows, an empty cell inside a row or at its end keeps its tab, a row with no text is
not written, a selection within one row has nothing outside its first and last cell, a header row is a row, and the order
is the tree's, so right to left the first cell comes first.

Where it differs, and why:

| Case | Chrome | Here | Why |
|---|---|---|---|
| A row's first cells are empty, or not selected while other rows are | no tab for them | a tab each | The row would paste a column to the left. HTML's `innerText` writes a tab after every cell but the last, and Firefox's serialiser counts empty cells too |
| A line break, tab or paragraph end in a cell | as it is | one space, once more than the cell is selected | A sheet would begin a new row or cell in the middle of the row |
| A table in a cell | its rows break the outer row | on the one line of its cell; a table of its own when selected alone | The same |
| A cell across several columns | one tab | a tab for each column | The cells after it would paste to the left of their columns |
| A cell left out of the selection | no tab | an empty cell | The same, when only some rows leave it out |
| A caption, the text after a table | one line break | a blank line, as between paragraphs | It would paste as a row |

A selection inside one cell is no table: its paragraphs and line breaks stay. A cell's place is read from the frame as the
selection is made and again as a new frame is laid out, since the texts selected say nothing of a cell without one. Of a
list that builds the rows in view, a drag keeps the rows from its first to its last built, so Copy has them all; Select all
takes the rows that are built. A quote mark in a cell is written as it is, as Chrome writes it.

## Not in it

Rich text on the clipboard, and Translate (its system panel is SwiftUI's alone). Text dragged by a finger: Apple's text
views have it off by default on an iPhone and on on an iPad (from memory, neither checked on a device), so the iPad is an
open gap. Text dropped into an input of ours, from another app or its own window. A drag on Windows and Linux, where a
press on a selection selects anew. The arrow AppKit shows over text that can be dragged: the pointer stays an I-beam.
In an input of several lines the next line's letters are drawn over a knob: it is painted with the input's box, which is
not cut to the field as its text is.

## What stays in cove

The commands themselves (Copy message, Add to chat, Ask in side chat, Ask in fork), and the map from a group's key to its fork point and typed text.

## Order of steps

Each leaves both trees working.

| | Where | Step |
|---|---|---|
| 1 | gui | Area, groups, mouse and keys, highlight, copy |
| 2 | gui, shadcn | Right-click menu, long press, the bar with an app's actions |
| 3 | gui | Pinned rows, autoscroll of the container around |
| 4 | gui | Selection told to and set by a screen reader |
| 5 | cove | Replies, sent messages, recaps and file previews use the area; `TranscriptSelection` goes |
| 6 | cove | Thoughts, tool output and terminal blocks are `text` in an area; `plain` goes |

## What changes for the user in cove

- A right click works on replies, with Copy and Select all.
- Double and triple click select a word and a paragraph.
- Code blocks and tool output can be part of one selection with the text around them.
- ⌘A in a reply selects the whole reply; today it selects one paragraph.
- A selection survives scrolling away; today it clears when its row leaves the list.

## Risks

- **`interact.rs`** is where inputs' gestures live; steps 1 and 2 generalise them. The input tests guard it.
- **Pinned rows cost memory** in proportion to the selection. Flutter accepts this. Measure a selection over 500
  turns in step 3; if it is too slow, keep the text of rows that left and pin the two ends only.
- **Long output.** Tool output is a multiline input today. Measured unoptimised, 700 wide in a box 400 tall:
  up to 1,000 lines a `text` in an area opens, selects and scrolls in the same time as the input. At 5,000 lines a
  drag takes 176 ms against 522 ms and a wheel turn 3 ms against 36 ms, while the first frame takes 16 s against 10 s.

## Peers

- **Flutter** `widgets/selectable_region.dart` (master, read 2026-12-24): `SelectionArea` over a subtree whose `Text`
  joins by itself, `SelectionContainer.disabled` for what does not, nested regions separate; `getSelectableButtonItems`
  offers copy and select all only; `_handleRightClickDown` selects the word on macOS. `widgets/scroll_delegate.dart`,
  `_SelectionKeepAlive`: a list keeps rows that hold a selection. `widgets/scrollable.dart`: the scrollable
  autoscrolls a selection drag.
- **Order differs from Flutter**, which uses screen order by default: our tree is laid out in reading order and pinned
  rows have no place on screen.
- **UIKit**: a non-editable `UITextView` selects within one view only, so it is the model for the menu and the
  gestures, not for the area.

## Alternatives

- **Give `TranscriptSelection` the menu in cove.** Every app writes its own selection again; this is the workaround.
- **One read-only input per reply.** No selection across messages, tables or code, and no links.
- **Opt in per text.** Text forgotten is text that cannot be selected; Flutter opts out for the same reason.
