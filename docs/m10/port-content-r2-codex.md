# PORT-content round 2 verification

**PASS. Finding 2 is FIXED.** The round-1 repro measured the mounted code body's top padding at 40 px in both builder orders, plain and with `GUI_COLD_CHECK=1`. The independent PoC used one highlighted line, an empty header action list, and the difference between the body's content-box and border-box top. Both runs printed `style_first=true padding_top=40` and `style_first=false padding_top=40`.

All four audit scenarios passed in both modes. The header and footer retained their 8 px defaults on the unconfigured block. On the styled blocks the footer followed the caller's 32 to 36 px update in both builder orders. The floating copy action retained its live fill and fixed ring, and the attachment trigger retained its live fill and ring. The questionnaire respected the caller's display binding on the active item through hide, reveal, navigation away and return.

**Finding 1 remains open under PLOT-HOVER, issue 220.** Both runs reported the resize and append tests ignored with the issue 220 reason. Inspection confirmed both repro bodies retain the scenarios recorded in the issue, including the stationary-versus-fresh tooltip assertions. Neither test was executed during verification.
