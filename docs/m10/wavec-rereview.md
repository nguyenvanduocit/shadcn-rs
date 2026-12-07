# Codex Astra re-review of the 4 wave C hardening branches (at 2918434) — all FAIL
Sections refer to docs/open-issues-2026-11-23-wave-c.md; "still open" = confirmed still present.

(a) cold check & scroll
- NEW arch: cold paint comparison records only leaf clip + transform; wrong retained rounded parent passes (paint.rs:2597). Root: comparison omits clip ancestry.
- NEW long-term: one compositor delta scans every frame node, S×D key compares (interact.rs:1492).
- still open: §2.1–§2.12 (all).
(b) purity, owner, registration
- NEW arch: retain removes k, scope B re-holds new k, disposing A decrements B → B's identity removed (holder.rs:846). Root: cleanup by key alone.
- NEW long-term: hold publishes inside get's batch, count/cleanup after → panic in flush leaves zero-holder entry (holder.rs:823).
- still open: §3.1–§3.10, §3.12, §3.13; §3.11 partly (tabs/carousel equality-check before clone).
(c) text field
- NEW long-term: selection-only change with AT compares entire value (access.rs:775) — extends §4.3.
- NEW minor: IME preedit with cursor None shows a caret (edit.rs:375, paint.rs:651).
- still open: §4.1–§4.14.
(d) GPU clip tree
- NEW arch: animating a rounded parent's radius over 1,000 child clips → ~2,000 vec allocs per update (clips.rs:256, 389; test gpu/tests.rs:1425 misses CPU allocs). Root: ancestor revision rebuilds each dependent's geometry + dependency list.
- still open: §5.1–§5.7, §5.9, §5.10; §5.8 fixed.
