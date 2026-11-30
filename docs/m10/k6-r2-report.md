# K6 round 2

| Finding | Failure and fix | Evidence |
| --- | --- | --- |
| A · placement | A part's public conversion to Element discarded its parent, and a copied context could escape setup. Each root, list, group and keyed row now introduces a fresh invariant lifetime. Only its parent's slot can consume a completed description. Ordinary children implement PartContent. | All six new placement programs compiled against the round-one library. The compile-fail fixtures now diagnose nested parts, a panel beside triggers, an escaped list context, and the lifetime mismatch between two instances. The original three fixtures remain. |
| B · retained names | Row setup froze the label. A text trigger now accepts fixed or bound text, and a custom trigger binds its accessible name. | The review's retained-key rename repro left “First” on screen. The seeded scenario now changes row data through 24 permutations and compares visible text, accessible names, selection, order and widths. It includes a custom icon trigger. |
| C · focus colour | The tab captured the scheme when it mounted. Tabs and select capture the installed theme handle and read its ring colour in a focused binding. Legacy callers keep their snapshot helper per issue 137. | Round one's focused light-to-dark border differed from an independently focused dark mount. The new comparator drives keyboard focus, verifies a visible ring, and compares the painted ring and border. |
| M2/M3 · groups | Group labels used an optional, repeatable constructor. The group now takes the label as a required parameter and creates one label node. Groups and viewports use the same typed column slots. | A label-less group compiled against round one. The new fixture requires its label argument. The group scenario inserts a keyed fruit and checks its text, separators and the two groups' accessible label targets. |
| Empty names | The caller must provide nonempty text even when the label comes from a translation or editable signal. Rust's String and closure return types do not establish that property. | The constructor docs state the runtime obligation. The missing-argument fixture enforces the positional requirement. |
| Tabs core | Generic tabs code used to own slot placement and list styling. Both now operate on an erased Element or Div with the width mode. | Compact label widths and equal full-width slots are checked by the slice scenarios. |

Static callback bodies return vectors of branded siblings. Deferred builders retain a primitive handle and introduce a new brand at the time of each invocation. The research note cites the GhostCell constructor and the standard library thread scope. Call sites using custom trigger displays, tab panels, and calendar groups were migrated together.

The first measurement run exposed a conditional-mount unmount and two extra binding runs per tab switch. Restoring the show branch keeps the mount workload comparable. In a light scheme neither the resting border nor the text colour depends on selection, so those bindings read the scheme first. The final measurement run passed all eight cases with zero regressions. The slice stays at 13 legacy sites.

The visual verdict for tabs, select, calendar and message-scroller covered 24 demos. It scored 93 overall with zero failures. Tabs scored 97 and the three select demos scored 98, 98 and 99. The GATE timing remains the one observation requested for K6. The incremental docs example build took 20.79 seconds with other builds running. [Round-one measurement](k6-r1-report.md)

The normal trybuild run matched all ten recorded diagnostics. All 23 shadcn and seven primitives slice scenarios passed both plain and with `GUI_COLD_CHECK=1`. The focused comparator compares painted output, and the single-key rename repro checks the old text disappears, the new text appears, and the selected tab reports its new accessible name. The tabs and select unit tests, 32 initially-open scenarios and the retained-closure audit also passed. Shadcn passed all-target Clippy with warnings denied.

`tools/check.sh` exited 1 on S9B formatting in `crates/gui/src/styled.rs:14` and `crates/gui/tests/decoration.rs:159`. The locked all-target workspace build, Clippy, bans and scoreboard passed. The final measurement run recorded eight cases, zero regressions and zero failed commands.

## Round 3

Issue 139 covers select option and group labels. Both constructors now accept a required fixed or bound string. An option uses its label for visible text, its AccessKit name and the primitive's collection entry, which supplies typeahead and the selected value on the trigger. A group keeps one `labelled_by` target on its visible text node.

Before the implementation, a keyed rename from “Pear” to “Poire” failed the painted-option assertion. The standalone retained-row scenario now verifies the new text and accessible name. The M3 slice scenario inserts “Apple” before “Pear” inside a group and verifies that both options and both separators are visible.

Before LAYFIX, `kept_select_option_and_group_follow_label_edits` hit the layout assertion at `crates/gui/src/layout/engine/mod.rs:926` when it renamed a selected option and its group in an open popup (issue 143). With LAYFIX’s working-tree fix in review, the same scenario passed plain and cold. The option retained its node ID, the popup showed the new text, AccessKit reported the new option and group names, and the closed trigger displayed “Poire”.

On the LAYFIX rerun, all 26 shadcn slice scenarios passed both plain and with `GUI_COLD_CHECK=1`. All ten trybuild diagnostics matched. The slice stayed at 13 legacy sites and all eight interaction measures passed with zero regressions and zero failed commands. Guard issue 139 was resolved as fixed.

The earlier round-three checks also passed all seven primitives slice scenarios and all three select unit tests in both modes. The locked workspace build, Clippy and bans passed at that time. The shared check exited 1 on formatting in `crates/gui/src/styled.rs`, `crates/gui/tests/decoration.rs` and `crates/gui/tests/field_replay.rs`.
