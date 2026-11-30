# LAYER-POLICY round 2 · Codex

**PASS.** Items 1, 4 and 5 reproduced the expected behavior both plain and with `GUI_COLD_CHECK=1`.

**1. FIXED — compositor wheel routing (classes 9 and 11).** With the pointer over the page scroller and the mounted region away from the pointer, the 40 px wheel input produced the following output in both runs.

```text
initial=false toggle=true scrolled=false
initial=true toggle=true scrolled=true
initial=true toggle=false scrolled=false
```

The cold paint check in `app.rs` passes the actual retained and independently recorded scenes to `paint::scene_differs`. A stale floor from either toggle changes the blocker position or presence. The check also compares the keys of blocked hits and scrollers. The engineer's round-2 report records that this check caught both stale tables on frame two before the invalidation fix. I verified the comparison in source and reran the fixed wheel cases. The separate broken untracked-read generator also passed its rejection test in both modes.

**4. FIXED — accessibility budget (class 13).** In each direction the delta contained the toggled dialog and exactly the parentless roots whose hidden state changed. The check asserted the modal and hidden flags as well as the counts.

| Page siblings | Earlier deferred roots | Visited / sent on enable | Visited / sent on disable |
|---:|---:|---:|---:|
| 4 | 0 | 2 / 2 | 2 / 2 |
| 1,024 | 0 | 2 / 2 | 2 / 2 |
| 4 | 8 | 10 / 10 | 10 / 10 |
| 1,024 | 8 | 10 / 10 | 10 / 10 |

**5. FIXED — first policy evaluation panics (classes 1 and 11).** The check used a closure that would succeed on a second call. After the expected panic, the next settle with cold checking enabled produced `calls=1 layers=0` in both runs. The held empty policy survived replay.

| Cargo test target | Plain | Cold |
|---|---|---|
| `--test qa_layerpolicy_codex` | 5 passed, 0 failed | 5 passed, 0 failed |
| `--test layer_policy` | 9 passed, 0 failed | 9 passed, 0 failed |
| `--lib layout::referee` | 13 passed, 0 failed, 1 ignored | 13 passed, 0 failed, 1 ignored |

The ignored referee test is the existing K4GREEN case. Deleted the temporary Codex check after both runs. Items 2 and 3 belong to FOCUS-CHAIN round 2.
