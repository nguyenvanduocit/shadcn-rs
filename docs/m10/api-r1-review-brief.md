# API round 1 review (engine lane, cap 3)

The task freezes the public API for the first release (R8 in `docs/release-standard.md`).

Read first:
- `docs/m10/api-r1-brief.md`;
- `docs/m10/api-r1-report.md`;
- `docs/research-2026-12-01-api.md`;
- `docs/api/README.md`;
- D163 and D164 in `docs/decisions.tsv`.

Changes are uncommitted in the working tree; see `git diff --stat`.
- The snapshot tooling is in `tools/public_api.py` and `tools/test_public_api.py`, and the snapshots are in `docs/api/*.txt`.
- The code changes touch many gui, primitives and shadcn files: visibility, doc comments, the `testing` feature, CodeBlock (D164), and the fixes for issues 226, 236, 241 and 242.

Round 1 hunts. Later rounds verify only.

## Check

1. **The snapshot gate.**
   - `python3 tools/public_api.py` passes on the tree, and is deterministic: two runs give the same bytes.
   - Adding a `pub fn` to a crate makes it fail.
   - Is the gate wired into `tools/check.sh` or a test, so R8 can't pass with a stale snapshot? If it isn't, that is a finding.
   - Does it need network or a pinned nightly at check time, and is that documented?
2. **Visibility.**
   - Is anything still public only for tests or for the legacy path? Sample `docs/api/gui.txt` for `testing`, `inject`, `probe`, `cold`, `fork`, `debug` and `measure`.
   - Is `testing` reachable from any production path?
   - Does `cargo build -p gui` without the feature work with no warnings?
   - Do integration tests that need `testing` get it only through the dev-dependency?
3. **D164 CodeBlock streaming.**
   - The contract matches D164: `code_block(.., code)`, `.language`, `.mark`.
   - The incremental re-tokenization stops at a state match, and an edit in the middle is correct (class 11: the referee is a fresh whole-source tokenization).
   - Appends don't remount.
   - The 999→1000 gutter is handled.
   - The `CODE-MEASURE` cases are real ratchets (class 28: each fails if the change is reverted).
   - Markdown streams without `dynamic_view` remounts.
4. **Issues.**
   - 226: getter forms reach the shadcn wrappers.
   - 236: a restyle on a bare control faults with its name before rows run.
   - 241: the trybuild expected output was refreshed, and the error classes are unchanged.
   - 242: `Presence::render` and `Present::render` are removed, and `Present::view` covers open, kept and gone.
5. **Docs.**
   - Sample 20 newly documented items across the three crates. Is each doc accurate against the code, and specific? A doc that is wrong, or that only restates the name, is a finding (NIT unless it misstates a contract).
   - `cargo doc` with `-D rustdoc::broken_intra_doc_links` and `missing_docs` is clean.
   - The 69 shadcn doctests run headless.
6. **The scoreboard and measures don't regress.**

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying. No Bash file writes, no logs.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a repro that was run.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/api-r1-codex.md`. Claude replies in text.
