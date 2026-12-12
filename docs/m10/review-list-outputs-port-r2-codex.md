# LIST-OUTPUTS-PORT round 2 verification

I reran the four round-one cases on macOS with `SHADCN_RS_AGENT=LIST-OUTPUTS-PORT` and `GUI_COLD_CHECK` set to 0 and 1. Both runs gave the same results.

| Round-one repro | Verdict | Evidence from the committed frame |
| --- | --- | --- |
| `poc_append_after_return_to_tail` | FIXED | The last row landed at y = 500 px both when the append shared the return-to-tail action and when placement settled first. |
| `poc_disabling_follow_before_handoff` | FIXED | After disabling follow, the anchor stayed at y = 64 px as the reply grew to 700 px and again to 900 px. |
| `poc_rearm_within_edge_threshold` | FIXED | Returning to 4 px from the end re-armed follow with an 8 px threshold. On growth the reply moved to y = 400 px. With a 3 px threshold it stayed at y = 504 px. |
| `poc_frozen_thumb` | FIXED | The production thumb passed. I reran the same assertion with a thumb fixed at 85.4 px. It passed the initial position and failed after end space grew, reporting a committed offset of 85.4 against an expected 42.700108 px. |

All four fixes are port-side. The message scroller tracks its pending command, updates the held row's follow permission when props change, and applies its threshold on return. The primitives test measures the thumb relative to the track in the committed frame. These changes use the existing gui contract. I removed the temporary frozen-thumb fixture.

PASS
