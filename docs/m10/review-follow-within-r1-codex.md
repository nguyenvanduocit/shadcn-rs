# FOLLOW-WITHIN round 1 Codex review

## IMPORTANT — Changing list tolerance in the same update as growth loses follow

At `crates/gui/src/list/virtual_list.rs:2391`, changing the tolerance releases any near-end hold, even when the last settled position satisfies both tolerances. If the list was already free, the setter updates the tolerance without re-evaluating follow. In both cases the next opportunity to re-arm is at line 3267, against the **grown** range. MessageScroller calls this setter for a mounted threshold change at `crates/shadcn/src/message_scroller.rs:608`.

Repros `follow_within_keep_hold_and_append` and `follow_within_widen_and_append` used a 100 px viewport and fifteen 20 px rows. Wheel up 4 px and present a frame at 196. In one action set the tolerance to 4 px and append two rows. With an initial tolerance of 5 px the reader was already following. With an initial tolerance of 2 px the new tolerance admits the reader at the inclusive boundary. In both cases the first frame after growth published top **196**, expected **240**. The existing seeded threshold test presents a frame between changing tolerance and appending, which gives the list time to re-arm.

## IMPORTANT — Resuming a stream pulls a reader back to the bottom

At `crates/chatcn/src/research/research_progress.rs:948`, a transition back to live calls `follow_end_within(2.0)`. The disabled-to-enabled branch at `crates/gui/src/scroll.rs:734` requests an unconditional end jump. ANSI Output uses that helper at `crates/chatcn/src/content/ansi_output.rs:618`.

Repro `follow_within_resume_stream_away` mounted a live 100-line ANSI Output, wheeled up 100 px from 1604 to 1504, then stopped and restarted streaming in separate frames with identical text. The stopped frame presented **1504**. The restart frame presented **1604**, expected **1504**. The reader was still 100 px outside the end when streaming resumed.

## Repro commands for both findings

Both macOS invocations ran all three reviewer assertions and exited 101 with the offsets above. The temporary repro file was removed after the cold run.

```sh
SHADCN_RS_AGENT=FOLLOW-WITHIN tools/bin/cargo test -p chatcn --test poc_follow_within_codex follow_within_
SHADCN_RS_AGENT=FOLLOW-WITHIN GUI_COLD_CHECK=1 tools/bin/cargo test -p chatcn --test poc_follow_within_codex follow_within_
```

FAIL
