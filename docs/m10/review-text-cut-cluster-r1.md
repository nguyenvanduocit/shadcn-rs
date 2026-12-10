You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates gui ← primitives ← shadcn). You review the uncommitted working tree. Read AGENTS.md first.

READ-ONLY, with one exception for repro tests (below).
- Edit no other file, change no git state, run no cargo clean, create no extra target dirs.
- Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-TEXT-CUT-<you>, where <you> is codex or claude.
- Never write to /tmp, and never run a full suite.
- Other agents are editing crates/gui/src/canvas, gpu/path*, interact.rs, clip.rs and layout/patch.rs right now. Ignore their diffs.

EVIDENCE. Every IMPORTANT finding needs:
1. the code path (file:line);
2. a repro test, in full;
3. its run output, pasted.
Text internals are crate-private. You may add a temporary repro at the END of crates/gui/src/text/tests/cluster.rs inside a marked block `// REVIEW-REPRO <tag> BEGIN ... END`. Run only that test, then REMOVE the block with Edit before you finish. Without a run repro, a finding is at most PLAUSIBLE.

SCOPE. Task TEXT-CUT-CLUSTER. Decision D334 (docs/decisions.tsv). Design: docs/research-2026-12-10-gpui-layout-cache-truncation.md (the truncation part; peer GPUI's grapheme-safe truncation). Truncation (text-overflow ellipsis) and line clamp must never cut inside a grapheme, including when a shaping style run (size, letter-spacing, tabular-nums) splits the grapheme, so that Parley shapes it as several clusters. A grapheme is drawn, hit, caret-placed and selected whole or not at all.

IMPORTANT means a real bug inside that scope:
- a cut inside a grapheme;
- draw, hit, caret or selection disagreeing about what was kept;
- a panic;
- a wrong ellipsis width or position;
- a referee that shares the code it judges;
- per-frame work or allocation added on a steady frame;
- a regression in truncation or clamp of plain text, bidi text or ligatures.
Problems outside the scope are OUT-OF-SCOPE, one line each. Minor ones are NIT. Verdict is PASS when there is no IMPORTANT finding.

Already filed (not findings unless the fix made them worse):
- issue 933: an emergency line break inside an emoji modifier whose style run starts there. This is Parley's wrapping, not the cut.
- issue 935: a grapheme that bidi draws in two places cannot be kept or dropped whole by a single x-range.

Files: crates/gui/src/text/{mod.rs, ranges.rs, tests.rs} and the new crates/gui/src/text/tests/cluster.rs (see `git diff crates/gui/src/text`).

Engineer's claims:
1. `units` joins a cluster that starts inside a grapheme to the unit before it. The grapheme check runs only at style-run starts. `Packer` makes one keep decision per unit. Draw, hit, caret and selection all read that decision. A reused draw buffer is filled once per truncated line.
2. The ellipsis keeps the line's style, as in Chrome.
3. Seeded test `a_cut_never_falls_inside_a_grapheme_a_style_run_splits`. It covers six cluster kinds: combining mark, kana voicing mark, skin-tone modifier, flag, ZWJ sequence, and a prepended mark (U+0600 plus a digit). Each is split at every char, with size, letter-spacing or tabular-nums. It runs under truncate, one-line clamp and two-line clamp, LTR and RTL: 48 cases. It uses seeds 1, 0x5eed and 0xc1<<32, with about 3,000 cuts each. The referee takes graphemes from `icu_segmenter`.
4. Broken variant: a cfg(test) switch restores the old ligature-only joining. The referee then reports 4,942 wrong of 3,176 cuts, across all 6 kinds (`the_cluster_referee_catches_a_cut_that_joins_only_ligatures`).
5. All text tests pass plain and with GUI_COLD_CHECK=1: 186 passed, 3 ignored. check.sh PASS (docs/m10/text-cut-cluster-check.log).

Look for:
- Is the referee independent? It uses ICU for graphemes, but does it read the kept range from the same `Packer` decision it judges? Would a draw/hit split (draw keeps, hit drops) be caught?
- Hit, caret and selection at the cut, with hand cases:
  - a click just past the ellipsis;
  - Shift+End selection;
  - a caret at the boundary of a joined unit;
  - an a11y text range (crates/gui/src/text/ranges.rs) for a truncated grapheme.
- RTL and bidi: an RTL line truncated where the joined unit sits at the visual start.
- Ligatures (fi, ffi) still join as before. Is a ligature that crosses a style run handled?
- Cost: `units` and `Packer` on long single-run text. Is the grapheme check truly only at run starts? Any allocation per frame on a steady truncated label?
- Failure classes in docs/failure-classes.md you probed: at least 32, 26, 11, 13 and 5 (odd input: empty string, lone combining mark at the start, width 0, width NaN).

You may run filtered `cargo test -p gui --lib text` (plain and with GUI_COLD_CHECK=1) and your repro.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding needs class, code path, repro code and repro output. Confirm the repro block is removed. Be concise. Also write the report to docs/m10/review-text-cut-cluster-r1-<you>.md.
