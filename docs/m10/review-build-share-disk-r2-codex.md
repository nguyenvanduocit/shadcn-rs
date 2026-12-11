# BUILD-SHARE-DISK round 2 verification

- **S1 — CHANGED.** Both nightly entry points now refresh `.used` at startup. An active engineer can still lose the directory after 26 hours without another Cargo invocation. Reading an existing binary or writing below an existing `nightly/<host>/doc` directory does not refresh a top-level mtime. With all top-level entries stale, the next sweep removes the directory. The prune test confirmed this deletion for its two-day-old control. (`tools/bin/cargo:54`)
- **S2 — FIXED.** The sweep compares physical parent paths and skips symlinked children. The sandbox retained both the sibling of an explicit external target and the marker inside the symlink destination. (`tools/bin/cargo:47`, `tools/bin/cargo:52`)
- **S3 — CHANGED.** The selftest preserved `REVIEW-FIELD-x` and the truncated keys. It also confirmed that finishing `FIELD` deletes `REVIEW-FIELD-Codex`. If an active task is named `REVIEW-FIELD-Codex`, B2 assigns it that exact directory. Cleanup still selects it by name alone. (`.claude/guard/guard.py:595`)
- **S4 — FIXED for new requests.** The selftest round-tripped `crates/gui/src/a b.rs` from queue serialization through gate parsing as one argument. Legacy rows stored without quoting cannot recover a lost path boundary. (`.claude/guard/guard.py:664`, `.claude/guard/guard.py:685`)
- **Issue 982 — FIXED.** The Bash rule checks both `CARGO_BUILD_TARGET_DIR` and `CARGO_BUILD_BUILD_DIR`. The guard selftest passed its foreign-directory denial and allowed-command cases. (`.claude/guard/guard.py:442`)

Both authorized checks exited 0. S1 and S3 still permit deletion of an active task’s directory.

FAIL
