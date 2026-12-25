# T-406: RETENTION
> Nothing in the engine grows without a bound over the life of a process.

- **priority**: medium
- **effort**: M

## Criteria
- [ ] Nothing in the engine grows without a bound over the life of a process.

## Notes

- lane: normal
- status: parked
- round: 0

### Open issues

- #125 (open, long-term) · 2026-11-30 · orchestrator · from ENGFIX · owner RETENTION: Timestamp lease (chunk/timing.rs TIMED_AT_ONCE): a rebuilt renderer is made while the old one still holds its lease, so with 8 taken it comes back untimed for good; an untimed renderer is silent (no log/counter); the lease is given back when QuerySet drops, possibly before the driver frees the Metal counter buffer (16-set headroom). Reviewer cl, ENGFIX r1 NIT/PLAUSIBLE. | 2026-12-26 triage: re-homed K4f->RETENTION; read in the code at a96aefa3, still there
- #651 (open, long-term) · 2026-12-07 · orchestrator · from GUI-A11Y-SET · owner RETENTION: access.rs interns every distinct lang tag in Accessibility.langs/lang_ids for the life of the Accessibility with no eviction; an app cycling many tags grows without bound (GUI-A11Y-SET r1 Claude review) | 2026-12-26 triage: re-homed RELEASE->RETENTION; read in the code at a96aefa3, still there
- #780 (open, long-term) · 2026-12-09 · orchestrator · from TREE-GREEN · owner RETENTION: CodeBlock uses the locked irosashi 0.3.1 Highlighter::session store to meet the highlighted sibling mount budget. It strongly retains one source and compiled regex (or cached compilation error) per distinct expanded pattern for the process lifetime. In the unquoted Bash heredoc repro, each distinct delimiter contributes one entry, with about 636–670 KB retained Rust heap per batch of 256 fixed-length delimiters (~2.5–2.6 KB each in that fixture, not a universal byte cap). The growth has no document-count bound. The private RegexStore has no public count, eviction or routing API. Provide upstream separation of fixed patterns from document-derived end/while patterns, or an equivalent bounded dynamic cache, while preserving fixed regex sharing. Repro: SHADCN_RS_AGENT=TREE-GREEN cargo test --locked -p shadcn --test code_block_assets document_patterns_are_released_with_the_code_block -- --ignored --exact. Re-enable that test after fixing retention and keep the release highlighted_siblings_share_grammar_assets budget passing. | 2026-12-26 triage: re-homed POST-RELEASE->RETENTION; read in the code at a96aefa3, still there
