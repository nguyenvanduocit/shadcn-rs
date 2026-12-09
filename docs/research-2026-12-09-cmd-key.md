# Command and Combobox item identity

D282 issue 759 covers a stateful option moving between groups while it remains
in the window. Primitives owns the declaration-to-row identity mapping. The
target workload includes million-item sources. Filtering counts occurrences
in source order, builds rows for the matches and leaves the window with
constant-time row key lookup.

- **cmdk 1.1.1.** The checked-in React wrapper forwards item props to cmdk
  (`references/shadcn-ui/apps/v4/registry/new-york-v4/ui/command.tsx:142-154`).
  cmdk's item calls `useId`; registration and filtering use that ID and group
  membership stores item IDs. Selection compares the value. Equal values can
  both compare selected, and the selected-item query takes the first match.
  The README asks authors for a React key and a unique value, and points to
  application-side virtualization. [cmdk/src/index.tsx:186-188,280-303,488-490,664-681](https://github.com/dip/cmdk/blob/v1.1.1/cmdk/src/index.tsx#L664-L681)
  [README.md:216,436-448](https://github.com/dip/cmdk/blob/v1.1.1/README.md#L436-L448)
- **Radix Select.** A collection slot represents each mounted item and has its
  own ref and generated text ID. Selection compares the model to the item's
  value, so two equal values both compare selected. The React declaration key
  belongs to the caller and reconciliation scopes it to its parent.
  [select.tsx:1416-1456](https://github.com/radix-ui/primitives/blob/main/packages/react/select/src/select.tsx#L1416-L1456)
- **Reka.** Combobox filters by a mounted item's generated ID and registers
  that ID with its group (`references/reka-ui/packages/core/src/Combobox/ComboboxItem.vue:36-38,48-84`).
  Listbox highlights by element and selects by value
  (`references/reka-ui/packages/core/src/Listbox/ListboxItem.vue:49-57`).
  Its virtualizer keys the rendered row by index, so a moved or replaced
  option can leave a row at its old index and highlight recovery looks up the
  first equal value (`references/reka-ui/packages/core/src/Listbox/ListboxVirtualizer.vue:100-142,351-367`).

Keep the author's identity separate from selection value. D278 places the
group in the accessibility projection, so crossing a heading changes group
membership while the row stays under the same layout parent. The declaration
key can therefore follow the row through the existing keyed window. D283
uses occurrence order among declarations with the same author key or, for
unkeyed declarations, the same value. The allocation of occurrences follows
source order through filtering. Availability can change on a retained
occurrence. Diagnostics point authors to distinct keys for duplicate values.
Revisit if the window changes its rule for a row that leaves the built
range or if field data calls for separate logical selection identities.
