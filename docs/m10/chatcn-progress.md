# chatcn progress

Order: F, then batches in chatcn-batches.tsv order, at most 3 CHATCN tasks active (D184). Brief for all batches:
[chatcn-batch-brief.md](chatcn-batch-brief.md). Elements committed: 3 + 14 + 9 + 19 + 16 + 29 + 19 + 10 = 119 of 847 (plus the 3 primitives;
thinking-indicator counted once).

| Task | Elements | Status | Commit |
|---|---|---|---|
| CHATCN-F | foundation, gallery, Menu/Popover/Dialog, send-button, thinking-indicator, tool-call | done (3 rounds) | 5357debb |
| CHATCN-B04 | Content (14) | done (2 rounds) | 782e6fc4 |
| CHATCN-B07 | Planning (9) | done (3 rounds, EM +1) | d495fc32 |
| CHATCN-B01 | Conversation 1 (20) | done (2 rounds) | f7e07737 |
| CHATCN-B05 | Agents 1 (16) | done (2 rounds) | 3ddceae1 |
| CHATCN-B03 | Composer (29) | done (2 rounds) | 23aca60f |
| CHATCN-B02 | Conversation 2 (19) | done (2 rounds) | 1a53db93 |
| CHATCN-B06 | Agents 2 (15) | r2 fixing 8 review findings (incl. DST rules for schedule zones) | |
| CHATCN-B08 | Runs (10) | done (2 rounds) | de312467 |
| CHATCN-B09 | Code 1 (17) | r1 engineer running | |
| CHATCN-B11 | Research (8) | starting (before B10, which shares src/code with B09) | |

Follow-ups: the gallery's page frame stays light under `--dark` (foundation gallery code).
