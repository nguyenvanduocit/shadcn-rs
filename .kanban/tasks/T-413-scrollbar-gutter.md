# T-413: SCROLLBAR-GUTTER
> A scroller can reserve the width of its scrollbar.

- **priority**: medium
- **effort**: M

## Criteria
- [ ] A scroller can reserve the width of its scrollbar.

## Notes

- lane: normal
- status: parked
- round: 0
- note: Clears the shared MessageScroller misses.

### Open issues

- #172 (open, long-term) · 2026-11-30 · orchestrator · from S9C · owner SCROLLBAR-GUTTER: MessageScroller Visibility/Scrollable/LoadHistory/Commands/GroupChat (76-95): Vue viewport has scrollbar-thin scrollbar-gutter-stable (registry/bases/reka/ui/message-scroller/MessageScrollerViewport.vue:66), so Chrome reserves the thin scrollbar's width and messages wrap ~10 css px narrower; gui has no scrollbar-gutter (message_scroller.rs:786 hides the bar). Needs an engine scrollbar-gutter or a reserved inline-end inset, not a component literal. | 2026-12-26 triage: re-homed S9->SCROLLBAR-GUTTER; read in the code at a96aefa3, still there
- #400 (open, minor) · 2026-12-03 · engineer · from STY-MIRA · owner SCROLLBAR-GUTTER: Mira round-3 verdict, Message scroller. MessageScrollerPreviousContextDemo 89.4, MessageScrollerCommandsDemo 75.5, MessageScrollerLoadHistoryDemo 94.1, MessageScrollerOpeningPositionDemo 62.5, MessageScrollerScrollableDemo 74.4, MessageScrollerVisibilityDemo 70.0, MessageScrollerGroupChatDemo 94.4. Active transcript viewports have matching outer dimensions but position messages differently. #363 owns scrolled content insets, and #172 tracks the scrollbar gutter in the fallback. PreviousContext and OpeningPosition are intentional D192 BETTER results: the native opening uses measured rows; Chrome starts with estimated heights. Repro: final light verdict at 0440f29e, pages message-scroller. | 2026-12-26 triage: re-homed POST-RELEASE->SCROLLBAR-GUTTER; the committed score floor of 2026-12-12 still shows it, no run since
- #464 (open, minor) · 2026-12-04 · orchestrator · from STY-LUMA · owner SCROLLBAR-GUTTER: Existing Vega PreviousContext visual floor mismatch seen while verifying D203. With the same pinned light Chrome reference, MessageScrollerPreviousContextDemo scores 64.4 before and after D203 against the existing 69.5 floor. The two native PNGs are byte-identical and the verdict grades both BETTER under D192. Repro reports target/shadcn-verdict/vega/sty-luma-slider-before and sty-luma-slider. SliderDemo and FieldSliderDemo meet Vega's floors. | 2026-12-26 triage: re-homed POST-RELEASE->SCROLLBAR-GUTTER; the committed score floor of 2026-12-12 still shows it, no run since
- #715 (open, minor) · 2026-12-08 · engineer · from VERDICT-FORMS · owner SCROLLBAR-GUTTER: Unchanged verdict floor miss during VERDICT-FORMS: Sera MessageScrollerOpeningPositionDemo scored 68.7 before and after using the same pinned Chrome capture, below the committed 69.5 floor. This is the D192 measured-opening reference divergence seen on the message-scroller page. The VERDICT-FORMS patch does not change the score. | 2026-12-26 triage: re-homed POST-RELEASE->SCROLLBAR-GUTTER; the committed score floor of 2026-12-12 still shows it, no run since
