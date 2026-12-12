# FOLLOW-WITHIN round 2 verification

| Round 1 finding | D436 verdict | Plain and cold results |
| --- | --- | --- |
| Changing tolerance in the same update as an append loses follow | FIXED | With a settled gap of 4 px, changing the tolerance from 5 to 4 px retained the hold. Changing it from 2 to 4 px re-armed the hold. In both cases the first frame after appending two rows showed 240 px, and the published list top agreed. |
| Restarting ANSI streaming pulls the reader to the end | FIXED | The reader moved from 1604 to 1504 px. Pausing and restarting with identical text each presented 1504 px. Enabling follow preserved the reader’s position outside the 2 px tolerance, as class 61 requires. |

I ran the permanent repros below on macOS with `SHADCN_RS_AGENT=FOLLOW-WITHIN`, first with `GUI_COLD_CHECK` unset and then with `GUI_COLD_CHECK=1`. Each mode ran two list tests and one ANSI test. All six executions passed.

```sh
tools/bin/cargo test -p gui --features testing --lib -- follow_within_keep_hold_and_append follow_within_widen_and_append
tools/bin/cargo test -p chatcn --test it follow_within_resume_stream_away
```

PASS
