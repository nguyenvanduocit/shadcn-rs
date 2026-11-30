# Changing the mode of a focused input

Blink updates the existing input view when readonly changes
(`references/chromium/third_party/blink/renderer/core/html/forms/html_input_element.cc:1023`).
Changing type can recreate the shadow editor. Blink detects the still-focused host and
restores selection after layout. It resets the selection to zero only when moving
from a type without the selection API to one with it. Text and password both
support selection (same file, lines 512, 641–661). Recreating our public field
would discard the identity Blink preserves on its host.

Blink's regression test types one character and verifies that changing to
password leaves the caret at offset one. Going through button and back to
text puts it at zero (`third_party/blink/web_tests/fast/forms/text/text-selection-after-type-change.html:14`).
Its readonly focus test requires a focus event on the readonly input
(`third_party/blink/web_tests/fast/forms/text/input-readonly-focus.html:12`).

Masonry shares the editor and selection implementation across editable and
read-only text, but encodes editability in the widget type
(`references/xilem/masonry/src/widgets/text_area.rs:34`). Its text reset
explicitly discards selection and warns about preedit returning on a later IME
update (line 330). For gui the field must survive a mode change, including
its committed selection. Ending composition is a separate operation from
resetting the text.

Use a node-local tracked property, as in D134. The resolved read-only bit
feeds both dispatch and accessibility. A focused-field scenario with unrelated
siblings checks whether the change costs additional setup or binding work.
