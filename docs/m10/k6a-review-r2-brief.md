# K6a review, round 2 of 3

Read /tmp/m10/k6a-review-brief.md for the rules. They are unchanged: STRICTLY READ-ONLY. Note that `gui/src/window.rs` and `crates/shadcn/tests/caret_blink.rs` belong to another agent, and their clippy failures are not K6a's.

## Round 1
- Codex: FAIL.
- Sonnet: PASS, with reporting issues.

## Fixes made since
- `sidebar_menu_button` moved back to class (a).
- Part constructors are `#[track_caller]`, and the user's location travels in `PartProps::at` or in the props.
- `use_root_at(part, root, at)` dedups on (part, root, at).
- `take_missing_roots()` drains.
- A `MenuFamily` enum gives the dropdown, context and menubar parts their own names.
- Tests drain first and assert the exact list. Inner-root cases mount only the outer parent. Two-orphan and three-mount cases were added.
- 3 more places were revert-proved.
- `avatar_image`, `avatar_fallback` and `trace_collapsible_content` are kept as "look without behaviour", with a comment.
- Older parts outside K6a (tabs, dialog and others) still use `use_root` with a library location. This is a deliberate limit until K6.

## This round
1. Check that each round-1 finding is resolved correctly.
2. Look for new important problems the fixes introduced. For example:
   - Does `#[track_caller]` actually reach the user's call through builder chains and `Part` wrappers?
   - Did any public signature change break the docs examples? Run `cargo build -p shadcn --examples` if it builds.
   - Does `MenuFamily` leak into the public API?
3. Do not re-raise resolved items.

Final: PASS or FAIL, then findings with file:line. Be concise.

