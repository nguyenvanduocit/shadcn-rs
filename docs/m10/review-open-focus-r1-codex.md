**IMPORTANT — Built-in command inputs still raise the keyboard on touch.**

- **Location:** `crates/shadcn/src/command.rs:289`
- **Code path:** `command_input()` unconditionally calls `focus.focus()` on mount. `crates/gui/src/focus.rs:2151` preserves focus already inside the scope, bypassing `AutoFocus::Region`.
- **Repro:** On an iPhone, open the documentation search dialog (`examples/docs/docs/mod.rs:480–490`) or the ComboboxWithListbox popover (`examples/docs/pages/combobox.rs:301–310`). The search field takes focus without the app explicitly requesting it.
- **Fix:** Gate the built-in autofocus on `!touch_primary()`. Preserve explicit app-requested focus.

No other important findings from static review. No builds or tests run, so the repro remains unverified.