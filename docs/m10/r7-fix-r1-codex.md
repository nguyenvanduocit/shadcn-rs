# R7-FIX round 1 Codex review

**FAIL.** Tab can lose its position after removal (197), and a focusable label’s own click callback observes different focus under assistive technology (206). All three regression cases failed in both normal and cold runs.

### IMPORTANT · Issue 197 · Architectural · Classes 8, 9 and 24

1. **Focus moves, blurs, and its enclosing parent disappears before settle.** With stops A–D, focus A, then focus C, blur C and remove its enclosing parent in one callback. Forward Tab selects A. D is the next stop after the gap. `focus.rs:1008–1018` saves C's node ID on blur, but `focus.rs:1832–1847` captures ancestor positions only for a node that still has focus at settle. At `focus.rs:1895–1908`, C's ID is already absent and the boundaries still describe A.
2. **The focused row and the preceding keyed row are both removed.** From rows 0–3 with focus on 2, removing rows 1 and 2 leaves the gap between 0 and 3. Forward Tab selects 0. At `focus.rs:1840–1846` the manager records only the immediate preceding sibling at each level. At `focus.rs:1903–1908`, the parent survives but that sibling has gone. At `focus.rs:1500–1504` the traversal therefore inserts the marker before the parent's first child.

Both failures come from representing the removed node's position with a snapshot that can become stale. Blink's `Document::SetSequentialFocusNavigationStartingPoint` selects the node contents in a live range, and `Document::SequentialFocusNavigationStartingPoint` resolves the updated boundary by direction after removal (`document.cc:6346–6357,6424–6442`). Ladybird applies the HTML starting-point containment test in `EventHandler.cpp:3393–3401`. The current focus generator toggles the middle of three stops with stable neighbours. Extend it with both edit sequences and compare the resulting focused handle with the surviving neighbour.

#### Runnable regression cases

```rust
use gui::{FocusHandle, Scenario, ScenarioError, Signal, NamedKey, Modifiers, div};
use gui::component::{each,show};
use gui::prelude::*;

#[test]
fn moved_blurred_and_removed() -> Result<(), ScenarioError> {
    let [a,b,c,d] = [();4].map(|_| FocusHandle::new());
    let present = Signal::new(true);
    let stop = |h| div().track_focus(h).tab_stop(true);
    let mut s = Scenario::measuring(move || div().child(stop(a)).child(stop(b))
        .child(show(move || present.get(), move || div().child(stop(c))))
        .child(stop(d)).into_element(), 200, 100, 1.0)?;
    s.settle()?;
    s.act("focus A", || a.focus());
    s.settle()?;
    s.act("move, blur and remove", || { c.focus(); c.blur(); present.set(false); });
    s.settle()?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), Some(d.id()));
    Ok(())
}

#[test]
fn two_rows_removed() -> Result<(), ScenarioError> {
    let handles = [();4].map(|_| FocusHandle::new());
    let rows = Signal::new(vec![0usize,1,2,3]);
    let mut s = Scenario::measuring(move || div().child(each(move || rows.get(), |i| *i,
        move |row| div().track_focus(handles[row.key()]).tab_stop(true))).into_element(),
        200,100,1.0)?;
    s.settle()?;
    s.act("focus third", || handles[2].focus());
    s.settle()?;
    s.act("delete middle two", || rows.set(vec![0,3]));
    s.settle()?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), Some(handles[3].id()));
    Ok(())
}
```

The plain and cold runs both reported

```text
---- moved_blurred_and_removed stdout ----
assertion `left == right` failed
  left: Some(FocusId(131072))
 right: Some(FocusId(131075))

---- two_rows_removed stdout ----
assertion `left == right` failed
  left: Some(FocusId(65536))
 right: Some(FocusId(65539))
```

### IMPORTANT · Issue 206 · Local dispatch ordering · Classes 2 and 26

A focusable label records whether it holds focus in its own callback. A pointer click records true, then invokes the control once. An AccessKit Click records false, then invokes the control once. App code that chooses the control or enables it based on focus can observe this difference before forwarding.

On pointer down, `interact.rs:2376–2381,2454–2455` resolves the label's focus handle and focuses it. Pointer release runs its callback at `interact.rs:2611`. The AT path calls `press` at `interact.rs:4095–4101`, which invokes the callback at line 4066 without the label focus transition. Both paths then share post-callback forwarding at `app.rs:862–869`. The generator's direct-control comparison omits the focusable label's own callback. Compare pointer and AT activation of the same label for this case.

```rust
use gui::{FocusHandle, Scenario, ScenarioError, Signal, div, text};
use gui::prelude::*;

#[test]
fn focusable_label() -> Result<(), ScenarioError> {
    use accesskit::{Action,ActionRequest,Role,TreeId};
    let mut results = Vec::new();
    for pointer in [true,false] {
        let target = gui::NodeRef::new();
        let label = FocusHandle::new();
        let calls = Signal::new(Vec::new());
        let mut s = Scenario::measuring(move || div()
            .child(div().role(Role::Label).aria_label("Name").track_focus(label)
                .label_for(target).on_click(move |_| calls.update(|v| v.push(label.is_focused())))
                .child(text("Name")))
            .child(div().node_ref(target).on_click(move |_| calls.update(|v| v.push(true))))
            .into_element(),200,100,1.0)?;
        s.settle()?;
        if pointer { s.click_text("Name")?; } else {
            let tree = gui::access::tree(s.last(),None,1.0,"test",&mut gui::text::TextSystem::new());
            let id = tree.nodes.iter().find(|(_,n)| n.label()==Some("Name")).unwrap().0;
            s.send(gui::window::Input::Act(ActionRequest {action:Action::Click,
                target_tree:TreeId::ROOT,target_node:id,data:None}));
        }
        s.settle()?;
        results.push(calls.get_untracked());
    }
    assert_eq!(results[1],results[0]);
    Ok(())
}
```

Both runs reported

```text
---- focusable_label stdout ----
assertion `left == right` failed
  left: [false, true]
 right: [true, true]
```

### Checks

- `python3 tools/score.py --measure` reported 57 cases, zero regressions and one failed command. The summary does not name the command. The implementation report separately reproduced API's known D164 `content_measure` failure. The reviewer’s temporary test file was deleted.
- All 23 existing tests in `r7_fix`, `attr_label`, and `focus_chain` passed in both modes, including the disabled and nested control cases (classes 2, 7, 15 and 26).
- Additional traces passed in both modes for removal then reinsertion at a different keyed index, Tab inside a trap and after restoration, and interleaved Tab in two windows with a speculative focus/blur in a fork. Window ownership and teardown are explicit in `interact.rs:1096` and `focus.rs:559,707,770`. The remembered boundaries contain node IDs, with one reusable buffer per manager.
- For issue 37 (classes 3, 11 and 19), disposal in an outer batch followed by pointer movement, wheel input and resize kept all 100 rows absent in both modes. As a separate probe, a direct application call to `list.scroll_to_row(50)` after disposal produced the documented debug fault at `virtual_list.rs:2002` in both modes. This is the explicit stale-handle check in `engine.rs:2770`. Window input did not trigger it.
- The focus oracle reads the actual focused handle against a fixed expected neighbour. The label oracle uses a separate scene and a direct control click. The list test checks the resulting frame for every possible row and also runs the structural cold check. The implementer's report records failures against the pre-fix implementation for all three. This review left production source read-only and independently ran the additional traces above.
