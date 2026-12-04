# GUI-TEXTCASE: an inherited text case in the content style (engine lane, cap 3, 2026-12-03)

**Why.** The sera style sets `uppercase` (and wide tracking) on text roles: field titles, small toggles, labels and
others (see `crates/shadcn/src/design/residual.tsv` rows whose sera cell says uppercase). Today shadcn uppercases
strings it owns itself (`crates/shadcn/src/label.rs:28`, `theme/handle.rs:432`). That cannot reach text that the
app passes as a child (a `gui::text(...)` inside a field title), and it copies the string. CSS
`text-transform: uppercase` is inherited and applies at shaping time to every descendant text run. STY-SERA cannot
start until gui owns this.

**Goal.** `gui::ContentStyle` (`crates/gui/src/style.rs`) gains an inherited text case
(`None | Upper | Lower | Capitalize`). Every descendant text run, whether app-owned or component-owned, is shaped in
that case. A change of case invalidates only the shaping and layout of the affected text nodes (a read invalidates
one phase of one node). Selection, caret, hit testing, IME and accessibility keep the source string, as Chrome
does: the accessible name is the source text, and copy gives the source text. The shadcn call sites that uppercase
strings themselves move to the content style.

## Deliver
1. **Research.** CSS Text 3 §2.1 `text-transform`: inheritance, language-sensitive mappings (Turkish i, German ß →
   SS changes length), `capitalize` word boundaries, and its interaction with `letter-spacing`. Then how 2 peers keep
   source offsets when the transformed string differs in length (refx: `text-transform` in Chromium/Blink LayoutNG
   offset mapping, and one of Servo, Taffy/Parley or Xilem). Note: `docs/research-2026-12-03-gui-textcase.md`, with
   file:line citations.
2. **Red tests first** (failure classes in `docs/failure-classes.md` that this touches: inheritance across a
   boundary, invalidation scope, source-offset mapping). Cases to cover:
   - an app-owned text child under an uppercase parent;
   - a switch at run time that reshapes only the affected nodes, with 0 renders and setups;
   - ß → SS keeps caret and selection offsets in source space;
   - the accessible name and copied text keep the source;
   - plain and `GUI_COLD_CHECK=1`.
3. **Generator.** Extend the seeded layout/text generator to toggle case on random subtrees. Its referee compares
   every step with a cold rebuild.
4. **The fix** in gui, then move shadcn's own uppercasing (`label.rs`, `theme/handle.rs` and any other
   `to_uppercase` on display text) to the content style. Vega pixels stay byte-identical on the touched pages.
5. `score.py --measure` once at the end, after asking the orchestrator for the window. No binding or setup rise.

**Lane: engine.** Codex and Claude review; round 1 hunts and later rounds verify. Claims: `crates/gui/src/style.rs`,
`crates/gui/src/text`, `crates/gui/src/element.rs`, `crates/gui/src/layout` (text measure only),
`crates/gui/src/access.rs`, `crates/gui/tests/text_case.rs` (new), `crates/shadcn/src/label.rs`,
`crates/shadcn/src/theme/handle.rs`, `docs/failure-classes.md`, this brief and the research note. Another session
is editing `crates/gui/src/app.rs`, `observe.rs`, `layout/frame.rs` and `compositor/` right now (not in the guard).
Don't touch those files. If you need them, tell the orchestrator. Keep the tree compiling. Test narrowly (D106).
Don't commit.

## Round 1 engineering evidence

The research note is [Inherited display case](../research-2026-12-03-gui-textcase.md). The initial tests failed against the pre-change gui library with E0432 and E0609 for the missing case type and field. In a second run, a deliberately broken provider always returned the source spelling. The runtime scenario failed with zero shaped pieces where it expected one.

| Contract | Evidence |
|---|---|
| Nested provider, mixed setters, live invalidation (classes 6, 7, 9) | `parent_case_reaches_app_text_and_preserves_source` checks one new shape and zero setups, the source locator, and the accessible name. |
| Independent geometry and source offsets (class 11) | `expansion_geometry_and_caret_stops` compares to a separately shaped literal and checks source caret, selection, hit and accessible character boundaries. The keyboard/IME scenario reads the selected substring used by Copy and commits a ligature in source space. |
| Retained layout after random subtree edits | The layout generator toggles the provider and compares each step with a fresh layout, including uppercase, mixed-case and expanding letters. |
| STY-FIELDS consumer paths | The card scenario switches the roles on app-owned button, badge, navigation trigger, card body and header title children and checks their original strings and resolved case. |
| Vega appearance | 44 scripted frame PNGs across nine affected pages matched the pre-change release binary byte for byte. The Chrome verdict scored 100/100 across 40 demos. |

The four GUI scenarios passed plain and cold. Both seeded layout tests, the inline run/box test, the label test, the app-owned shadcn case-switch scenario (plain and cold) and Mira’s nine-label design tracking test passed. The focused Clippy run passed. All 60 text-case signatures matched pinned rustdoc. The coordinated measure run exited 0 with 75 cases, zero regressions and zero failed commands. Its aggregate engine-debt warning was 20 → 38 open issues.

GUI all-target Clippy, the eight overlay motion checks and the documentation fixtures passed. The shared pre-commit check reported pending observer and shadcn design API snapshots, formatting differences in concurrent edits and a chatcn build failure. The orchestrator is coordinating those paths. Guard issue 265 has its regression coverage in the shadcn role-switch scenarios and is ready for review.

## Round 2 engineering evidence

Both permanent regressions failed against round 1 in `cargo test --locked -p gui --test text_case expansion_keeps`. Forward Delete from byte 0 in `ß\u{301}z` stopped at byte 2. The source reference stopped at byte 4. Following 254 x characters, the accessible width of uppercase ß was 10.21875 px. The same letter alone measured 20.4375 px.

The case map now records the Parley source grapheme boundaries of changed multi-scalar graphemes. Hit testing and visual movement use those boundaries, while scalar backspace and inline style ranges keep their original precision. Accessibility combines display fragments in line coordinates before packing up to 255 source entries per run. It assigns the ellipsis box after packing.

The seeded regression places ß and ﬃ with zero to three acute accents around the 255th and 510th entries. It compares live output with a fresh text system, forward deletion with the source spelling, and accessible screen positions with an independently shaped display literal. The seeded layout generator also includes ß plus an acute accent. The existing long-grapheme check now exercises uppercase text with 33,000 marks, both visible and hidden. [Failure class 32](../failure-classes.md)

All seven `text_case` tests passed plain and with `GUI_COLD_CHECK=1`. Both seeded retained-layout tests and the long-grapheme test passed. Focused gui Clippy with warnings denied and rustfmt on the touched Rust files passed. Codex verification and independent Claude review are pending.

## Round 3 engineering evidence

Before the provider change, `ordinary_roles_inherit_and_explicit_case_resets_survive` failed at mount. Under `div().text_case(Upper)`, the plain sibling resolved to `Upper`, while default Button, Badge and Label each resolved to `None`. The scenario reads the resolved style of each label by its exact source string.

An ordinary shadcn text role now leaves the case declaration unset. An uppercase role supplies `Upper` when the node has no local declaration. The scenario switches all three roles to uppercase under a lowercase ancestor, then back to ordinary. It also exercises 16 seeded combinations of ancestor and role case, checks explicit GUI resets on a badge child and a caller-supplied card title, and checks component counts against their values at mount. The seeded layout generator now includes an explicit reset among its random subtree edits.

The new shadcn scenario and all seven GUI `text_case` tests passed plain and with `GUI_COLD_CHECK=1`, including both round 2 regressions. Both seeded retained-layout tests, the app-owned role-switch scenario, Mira’s nine-label tracking test and rustfmt on the three touched Rust files passed.

Both original reviewers passed final verification. Codex measured DeleteForward at source byte 4 and the accessible width at 20.4375 px both across the run split and in isolation. Claude switched the ancestor Upper → Lower → Upper. Plain text, Button, Badge and Label followed every switch, the explicitly reset child retained None, and setup counts held. The inheritance repro passed plain and cold.
