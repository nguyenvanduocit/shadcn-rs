# STY-API round 1 · Codex

**FAIL.** Two editable-combobox actions leave the application model holding a value the pinned React control removes. The reference capture discards exterior ring pixels, and the BubbleAlignment floor fails in three styles.

## IMPORTANT 1 · Clearing the single editor leaves its value selected

**Local component behavior.** Select Next.js, select all the text and press Backspace. The native field displays an empty string while its bound model still contains Next.js. Dismissing the list restores the deleted text. An application submitting the model between those actions gets the old selection.

`crates/shadcn/src/combobox.rs:86–99` uses the selected value as the reset text. The inline editor at line 181 has no selection-clear action on an ordinary empty edit. `crates/primitives/src/combobox.rs:395–425` updates the filter, and lines 290–293 restore the display from the model on close. The pinned Base UI implementation clears a single selection on that same transition in `combobox/input/ComboboxInput.mjs:278–283` under the verdict's installed `@base-ui/react`.

Ran the gallery sequence plain and cold. The empty editor should have model `None` and remain empty on dismissal.

```sh
GUI_COLD_CHECK=1 target/release/examples/docs --inspect combobox \
  -e 'click #combobox-editor' -e 'type Next' -e 'press enter' \
  -e 'press cmd+a backspace' -e focus -e 'signal framework' -e 'press esc' -e focus
```

```text
@0/1/0/0/0/0 combobox-editor: Input ""
Some("Next.js")
@0/1/0/0/0/0 combobox-editor: Input "Next.js"
```

On port 5750, I selected Next.js in the mapped React demo, cleared it and clicked outside. Chrome showed `"Next.js"` before clearing and `""` after dismissal.

## IMPORTANT 2 · Backspace in an empty chips editor leaves the last chip selected

**Local keyboard behavior.** The open editor at `crates/shadcn/src/combobox.rs:179–189` delegates list keys to `crates/primitives/src/command.rs:656–684`. Backspace falls through to editing an empty string. Only the chip button at `combobox.rs:221–229` removes a value directly. In the mapped React demo on port 5750, clicking the empty input and pressing Backspace changed the chips container's text from `Next.js` to empty. The pinned implementation removes the final rendered chip at `ComboboxInput.mjs:352–363`.

```rust
use gui::prelude::*;
use gui::{Modifiers, NamedKey, Scenario, ScenarioError, Signal};
use shadcn::{CommandItem, CommandSection, combobox_input, combobox_items, combobox_list};
use std::sync::Arc;

#[test]
fn backspace_in_empty_editor_removes_last_chip() -> Result<(), ScenarioError> {
    let values = Signal::new(vec![String::from("Alpha"), String::from("Beta")]);
    let mut scene = Scenario::measuring(move || {
        let items = Arc::new(vec![CommandSection::group(None, ["Alpha", "Beta"].map(CommandItem::new))]);
        combobox_input(combobox_list("Filter", combobox_items(items, |item, row, indicator| {
            row.child(item.value.clone()).child(indicator)
        }))).model(values).into_element()
    }, 320, 160, 1.0)?;
    scene.settle()?;
    let editor = scene.last().nodes.iter().find(|n| n.name == Some("combobox-editor")).unwrap()
        .bounds(gui::inspect::OUTSIDE);
    scene.click(editor.x + editor.width / 2.0, editor.y + editor.height / 2.0);
    scene.settle()?;
    assert!(scene.last().nodes.iter().any(|n| n.name == Some("combobox-viewport")));
    scene.press(NamedKey::Backspace, Modifiers::default());
    scene.settle()?;
    assert_eq!(scene.read(|| values.get()), ["Alpha"]);
    Ok(())
}
```

Both `cargo test -p shadcn --test repro_api_chip` and its `GUI_COLD_CHECK=1` run produced:

```text
assertion `left == right` failed
  left: ["Alpha", "Beta"]
 right: ["Alpha"]
```

The temporary repro file was deleted. The existing chip-button test passes and covers a different interaction.

## IMPORTANT 3 · The capture strips three sides of a real invalid-state ring

**Systemic reference-data issue.** The shared specimen at `crates/shadcn/verdict/main.ts:306–308` clips all demos to protect background samples. In Lyra's NativeSelectInvalidDemo, the control lies against the specimen's top, bottom and left edges. The pinned Lyra sheet at `style-lyra.css:875–876` requests an exterior 1 px invalid ring. Native applies the corresponding ring at `crates/shadcn/src/native_select.rs:248–250`. Inspecting its rendered node returned width 1 and alpha 0.2. The capture now erases that decoration in the full Chrome reference. The judge at `crates/shadcn/examples/docs/verdict.rs:433–452` crops both inputs and fills the later margin from the background. A passing floor can no longer distinguish any errors on those three ring edges. The border-box scoring limitation predates STY-API. The destruction of the original ink in the full reference is new.

I reran Lyra native-select on port 5750. All five demos scored and the invalid demo held 87.4. Compare the old full shot and the fresh shot at 2×, one physical pixel above the top border:

```sh
for f in target/shadcn-verdict/lyra/field+*/native-select/NativeSelectInvalidDemo/ref-full.png \
         target/shadcn-verdict/lyra/native-select/native-select/NativeSelectInvalidDemo/ref-full.png
do
  magick "$f" -crop 260x1+50+63 +repage -format %c histogram:info:
done
```

```text
before: 212 pixels rgb(250,204,206), 48 white
after:  260 white
```

Samples at (63,94) and (100,128) likewise went from pink to white. Comparing the 1536×64 specimen interiors gave zero changed pixels. Preserve the original paint, establish the page background away from the decoration, and include the same exterior region from both backends in the comparison.

## IMPORTANT 4 · BubbleAlignment fails its committed floor

**Floor regression.** The changed Markdown leading at `crates/shadcn/examples/docs/pages/markdown.rs:113–120` applies to the ghost variant constructed at `pages/bubble.rs:252`. That variant sits directly above Alignment at lines 300–301. The paired pre-task and task reports use byte-identical reference crops in Vega, Nova and Maia. In each pair the changed renderer moves from 100.0 to 99.9 with 0.07% differing ink. Issue 321 describes the dependency on the preceding specimen's fractional layout origin. The observed failure is the gate's exit status.

```sh
VERDICT_PORT=5750 crates/shadcn/verdict/run.sh --style vega bubble
```

```text
LOWER-THAN-BASELINE bubble/BubbleAlignmentDemo.vue 100.0 -> 99.9
exit 1
```

Running the baseline comparator on the saved Nova and Maia verify reports gives the same line. The floor remains 100.0 in all three. The 100/100 rounded page summary hides this failure.

## Other requested checks

- **Mira CalendarSystems.** The earlier change made the default calendar header cell-height. A 32 px header in place of the Vue heading's 20 px accounts for the reported 424 → 436 ink height. The current fixture at `examples/docs/pages/calendar.rs:486–494` supplies a custom heading and `src/calendar.rs:599–606` leaves its height intrinsic. I measured a 20 px header, 281 px calendar and 425 px outer layout in native. The pinned Chrome fallback measured 20, 281.1875 and 425.1875 px. This resolves the 12 px geometry regression.
- **Mira FieldSlider.** The title switched to its preset's relaxed leading at `src/field.rs:563–573`. With the old fixed 14 px description, that left a 21 px description line. The current demo at `examples/docs/pages/field.rs:310–316` resolves the 12 px description and its 18 px line, recovering the 3 px in the historical 60 vs 57 ink-height miss. Native inspect shows 20 px rounded title height, 18 px description and 62 px rounded field height. Chrome gave 19.5, 18 and 61.5 px. Neither native geometry comparison is a new Mira pixel score. The shared Mira verdict owns that evidence.
- **D192.** PreviousContext's intermediate scores compare two opening geometries. Chrome initially scrolls to 83 on placeholders and stays there while the measured end grows to 155. Native opens at its measured end. OpeningPosition's placeholder scroll similarly clamps to 262. D192 accepts those differences. The final Vega/Nova PreviousContext reports score 63.8/70.4. Both demos carry D192 BETTER rows and the numeric floors are intact. All eight scroller tests passed plain and cold, including later growth, free-reader scrolling, a preset gap change and prepend anchoring.
- **Style, chart and public API.** All 65 paired Vega reader PNGs were byte-identical. Six style-residual tests, the small-switch test and the existing chip-button test passed plain and cold, including step leading for the code-block title, table cell, empty state and caption. All three chart unit scenarios passed in both modes. Axis clearance, tick margin and horizontal grid are independent. The old axes setter is gone. `python3 tools/public_api.py` exited 0, including STY-MIRA's fields. The shared measure was left to STY-MIRA.
- **Floors.** I matched every changed non-Mira baseline row to a saved score. All 108 are raises (14 Vega, 38 Nova, 12 Maia, 44 Lyra). No established aggregate floor changed. The pre-existing and separately documented misses in issues 321 and 356 still appear in the evidence. The corrected NumberField shadow matches the pinned paint specification despite its smaller ink denominator.

## Round 2

**FAIL on floor verification.** All four original repros are fixed. The outstanding acceptance check is the same-binary evidence for the broader set of floor resets.

| Round-1 finding | Result | Observed plain and with `GUI_COLD_CHECK=1` |
|---|---|---|
| 1. Clear the selected value | FIXED | The gallery sequence selected Next.js. After Cmd+A and Backspace the bound model was `None`, and the editor stayed empty after Escape. |
| 2. Backspace in the empty chips editor | FIXED | The original two-chip repro left only Alpha. The mounted regression also kept both chips when Backspace deleted the last search character. |
| 3. Lyra invalid-select ring | FIXED | The 260-pixel strip in the full reference contained 212 pink pixels and 48 white. The left and bottom probes were pink. Both scored crops measured 244×100 and contained the same pink at (20,16), (16,36) and (30,82). The demo scored 90.7. |
| 4. BubbleAlignment depends on preceding height | FIXED | Prepending each of the four quarter-pixel offsets produced identical native pixels. Vega scored 99.9 and passed its authorized 99.9 floor. The saved Nova and Maia reports also match that floor. |

The two verdict pages were Vega bubble and Lyra native-select on port 5750. The judge uses the same 16-logical-pixel exterior crop for both backends and trims both to their union of ink bounds (`examples/docs/verdict.rs:460–485`). The Chrome sibling-mask test passed in both runs. Masking the neighbour preserved the screenshot, adding the selected badge's ring changed it, and unmasking the neighbour changed it again. The native overlap regression passed in both modes too.

Popup search retained its selected model after an empty edit and restored its label on dismissal. Autocomplete continued to publish the editor text. The temporary single-select repro confirmed an active IME preedit over the selected text while the model still held Alpha. The primitive chips test preserved both chips during composition. The temporary repro file was removed.

**Outstanding floor evidence.** I checked every cell in the brief against the final per-demo report and baseline TSV. All 65 final numbers match, including the three ordinary Vega combobox raises. For the other 62 rows, the four established-style `target/sty-api-r2-before-*` directories contain only Chrome references and rectangles. The round-one `sty-api-verify-*` reports provide earlier scores from a different build. The supplied reports do not establish an old-harness and isolated-harness score from one executable for every reset.

One consequential case is `CodeBlockDestructiveDemo`. Its floor fell from 100.0 to 99.3 in all four established styles. The fixture at `crates/shadcn/examples/docs/pages/code_block.rs:533` calls `titled`, whose header uses the title leading changed at `crates/shadcn/src/code_block.rs:312`. I ran the baseline comparator against the incoming Vega floor and the saved final report. It returned `LOWER-THAN-BASELINE code-block/CodeBlockDestructiveDemo.vue 100.0 -> 99.3`. The earlier Vega report scores 100.0. This establishes the floor reduction on a fixture that exercises changed component code. Attribution of that reduction to the harness alone remains unverified.

