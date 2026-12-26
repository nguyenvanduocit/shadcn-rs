# Mobile layout

Start with a full-window background. Keep important text and controls clear of system
overlays. Treat the remaining space as usable on all four sides.

## Give each inset one owner

- Read `gui::environment::safe_area().unwrap_or_default()` and
  `gui::environment::window_size()` in tracked layout closures. Use logical points.
  Recompute when the window, orientation or keyboard changes. The reported bottom
  inset already accounts for the keyboard.
- Let the header own the top inset and the footer own the bottom inset. Paint their
  backgrounds to the screen edges. Count each inset once when sizing the body.
  If a parent already provides the safe content rectangle, use its dimensions directly.
- Check left and right independently, including landscape cutouts. A full-width
  carousel can accidentally repeat its parent's padding on each slide. Keep touch
  targets generous while removing duplicate wrappers and unnecessary visual padding.

## Budget the whole page

For a dense dashboard, a useful starting point is 2 pt of page padding plus 2 pt on
each side of a tile. That makes a 4 pt visible outer margin and a 4 pt gap between
tiles. Count both layers. Keep card interiors readable. Use spacing appropriate to
the app rather than making these numbers toolkit defaults.

For a fixed header and footer, subtract their measured outer heights from the
window height. With equal grid rows, divide the remaining height by the number of
rows and clamp to the minimum readable row height. Allow scrolling only when the
content needs it. Use the same dimensions for positioning, drawing and previews.
Avoid an extra bottom spacer when the footer already reserves the home indicator.

## Draw small controls at their own size

For a finger's tap a control is at least 44 by 44 pt around its middle, whatever
size it is drawn at, so a 24 pt icon button needs no padding and no larger box for
it. Leave room instead: the reach ends half way to the next control, at the edge of
the row it lies in, at a dialog's edge and where its container clips. In a pressable
row an action takes the taps within its 44 pt and the row takes the rest, so keep
two actions 44 pt apart from middle to middle where the row has the width. A link
in a paragraph, a slider's thumb and a splitter get no such reach: give those a
taller line, or a larger box of their own.

## Show what is pressed by its hover look

A finger's press shows by itself: `Interaction::hovered()` is on for the control it
presses, so what you draw for a mouse is what a finger sees. It comes at once, or
after 100 ms in something that scrolls, and a quick tap shows for 130 ms. Let a look
change colour, opacity or a transform only, never a size or what is mounted: the
finger is on it. For what a resting pointer does (a timer that stops, a stack that
spreads) read `pointed()`, which no finger turns on. A control of your own that has no
hover look reads `touched()` for one that only a finger sees. A row is not `hovered()`
while an action in it is pressed, but it is `pressed()`, as `:active` is.

## Verify on a phone

Inspect the narrowest supported phone and a taller phone. Compare the first and
last visible pixels of content against each edge, then test the first, middle and
last pages, empty states, scrolling lists and the keyboard where applicable.
Check text, taps and system gestures near the notch and home indicator. A headless
render with zero insets cannot establish device clearance.

In CarInsight, 12 pt at the page plus 5 pt per tile produced a 17 pt side margin.
Extra header padding, fixed-height rows and an end spacer also left unused space.
The revised dashboard uses a 4 pt side margin, a 40 pt title row and a 45 pt
navigation row, with flexible grid rows. Keep device-specific inset adjustments
local to the app.
