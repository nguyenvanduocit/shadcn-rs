Four IMPORTANT findings from static review. Repro steps are unexecuted, as requested.

1. **Partial drawer snaps hide the footer** — `drawer.rs:250` translates the entire drawer by `snap_offset()`, including the new footer. Repro: open a tall bottom drawer with `SnapPoint::Px(250.0)` active in a 390×844 window. The footer remains below the screen. Scrolling the body cannot reveal it.

2. **Footerless sheets change layout** — `sheet.rs:103,110` applies `max_height(100%)` unconditionally. Repro: open a bottom sheet without a footer containing a nonshrinking 600-point child in a 386-point window. The previously bottom-anchored 600-point panel is now capped at 386 points, changing its bounds and content placement.

3. **Caller visibility overrides are discarded** — `dialog.rs:357–364,399–408` calls `column_of(surface)` after caller styling, forcing `Display::Flex`. Repro: open a dialog with `.display(Display::None).footer(...)`. Its supposedly hidden panel becomes visible. The same path replaces caller `overflow_y` settings.

4. **Small presentation contexts can lose the body** — `dialog.rs:390–395` decides whether to pin using window height. Repro: present an `.in_place()` dialog inside a 120-point-high context in an 844-point window, with a barred footer and several inputs. The footer stays pinned despite insufficient local space, collapsing the body viewport and making inputs inaccessible.

The repository review skill was absent. No builds, tests, or edits were performed.