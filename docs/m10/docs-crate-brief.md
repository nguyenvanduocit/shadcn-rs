# Docs crate brief (architect, 2026-12-04)

Decision: D205 (`docs/decisions.tsv`). Direction approved by the user on 2026-12-04. Lane: port (D112). No gui
contract changes. A port that needs one stops and files it with `guard.py issue`.

## Decision

- **Crate.** `crates/docs`: package `docs`, one bin `docs`, `publish = false`. It depends on `gui` and
  `shadcn` (both with `testing`), `shadcn-blocks`, and `chatcn` with `features = ["gallery"]`, plus the
  external crates the app already uses (for example `pulldown-cmark`). No crate depends on `docs`. Edges
  still point down only (D180), and no reverse dev-dependency is added.
- **What moves.** All of `crates/shadcn/examples/docs/` moves with `git mv` into `crates/docs/src/`.
  Its internal layout stays the same: `main.rs`, `docs/`, `pages/`, `showcase/`, `showcase_tests*`,
  `verdict.rs`, `bench.rs`, `record.rs`, `motion_check.rs`, `text_sample.rs`. The shadcn pages stay pages of the
  docs app. They have no second consumer, so they do not go into shadcn behind a feature.
- **What stays in shadcn.** `crates/shadcn/verdict/` (fixtures, floor, baselines, React refs, scripts)
  and `crates/shadcn/bench.sh`. They are shadcn's fidelity and performance data. Only their build
  and run lines change to `-p docs` and `$CARGO_TARGET_DIR/release/docs`. Output dirs keep
  `target/shadcn-verdict` and `target/shadcn-bench`, so `score.py` history and ages carry over. The
  docs binary reaches shadcn's data through one named constant, `crates/docs/src/main.rs`
  `SHADCN = concat!(env!("CARGO_MANIFEST_DIR"), "/../shadcn")`, used for `verdict/better.tsv`,
  `verdict/text-sample.tsv`, `verdict/.photos`, React avatars, `src/` module docs, `README.md`, `src/theme.rs`,
  `assets/icons` and `tests/support/*.rs`. STY-* claims on `crates/shadcn/verdict/*` stay valid.
- **Blocks group.** The two demos in `crates/shadcn-blocks/examples/blocks.rs` (board and features section,
  with `demo_tasks`) become docs pages `crates/docs/src/blocks/<block>.rs` (`render` plus `script`). The
  example is deleted, so the demo code is moved and never duplicated. Each page's doc is the `//!` of
  `crates/shadcn-blocks/src/<block>.rs`. shadcn-blocks gets no `gallery` feature: its pages have no second
  consumer.
- **chatcn group.** It mounts `chatcn::gallery::PAGES` directly, with no copy of a page. The source tab reads
  `crates/chatcn/src/gallery/<category>/<stem>.rs`, and the doc reads the element module's `//!`. A
  category becomes a sub-heading, and the sidebar lists built pages only (`chatcn-progress.md` tracks
  planned elements). The chatcn theme install and the preset select sit on the chatcn route's mount, not
  at the docs root. That way shadcn pages do not pay for them, and their DOCS-MEASURE does not move. A page
  added by a batch appears with no docs edit.
- **The `gallery` feature stays** (D181 holds, and D181 already names "later the docs crate").
  chatcn's library users do not compile pages, and `chatcn/tests/gallery.rs` keeps playing every page in
  chatcn's own suite.
- **One app.** `crates/chatcn/examples/gallery` is deleted in DOCS-GROUPS. Its two shell tests (sidebar
  lists pages, ⌘K opens an element) are re-expressed as docs tests over the new groups, so the test count
  does not fall. `--shots` is replaced by `docs --shots <dir> chatcn/<name>`.
- **Names.** Routes and shot names for the new groups are prefixed: `blocks/<name>` and `chatcn/<name>`.
  Some names collide (`file-tree`, `message`, `chat`, ...). shadcn names stay unprefixed, so verdict,
  floor and measure keys do not change.

Alternatives rejected:
- Docs inside shadcn as an example. This needs a reverse dev-dependency on chatcn and blocks (a false
  cycle).
- One docs app per crate. The user wants one app and one sidebar.
- Moving `verdict/` into `crates/docs`. That churns every STY claim and many tooling paths. The data is
  shadcn's standard, not the app's.
- A gallery type in gui. That puts a docs concern in the engine.

Revisit when chatcn or blocks get their own verdict against an upstream reference. The harness then
generalises, and its per-crate fixture dirs may move under `crates/docs/verdict/<crate>/`. Also revisit
if the docs release build or binary size grows past a budget set by performance-dx-lead (consult at
DOCS-GROUPS: the binary now links chatcn).

## Every reference to the docs example path (DOCS-CRATE updates all)

Build and tooling:
- `crates/shadcn/Cargo.toml`: delete `[[example]] docs`. Drop dev-dependencies only the docs app used,
  for example `pulldown-cmark`. Check with grep in `crates/shadcn/{tests,examples/stress}`.
- `Cargo.toml` (workspace): `crates/*` already picks up `crates/docs`. `Cargo.lock`: one new workspace
  entry, no new external package.
- `tools/check.sh:21,24`: `cargo test --locked -p docs motion_check_docs_pages|motion_check_overlay`.
- `tools/measures.txt:22`: `cargo test -q --release --locked -p docs docs_measure -- --ignored ...`.
- `tools/score.py:95`: bucket `"/examples/docs/"` becomes `rel.startswith("crates/docs/")` → `docs-app`.
  Legacy counts per bucket must not move.
- `crates/shadcn/bench.sh:6,40,50`: build `-p docs`, binary `$CARGO_TARGET_DIR/release/docs`.
- `crates/shadcn/verdict/run.sh:68,70`: `-p docs --features tabler,hugeicons,phosphor,remixicon`. The docs
  crate forwards `tabler`, `hugeicons`, `phosphor`, `remixicon` and `dhat-heap` to shadcn. Binary
  `release/docs`.
- `crates/shadcn/verdict/text.sh:26,27`: the same.
- `crates/shadcn/verdict/main.ts:14`: comment path `crates/docs/src/verdict.rs`.
- `crates/shadcn/verdict/react/demo-diff.tsv:2`: "relative to crates/docs/src/pages/".
- `crates/gui/tools/ax_check/run.sh:17,37` and `ax_check.swift:12`: `-p docs`, `target/release/docs`.
- `crates/gui/tests/process_state.rs:58`: `crates/docs/src/docs/mod.rs`.

Manifest-relative paths inside the moved code (all through `SHADCN` or a new relative path):
- `docs/catalog.rs:12,51`: `PAGES_DIR = "src/pages"`, `SRC_DIR` → shadcn `src`.
- `docs/intro.rs:14` (README), `docs/mod.rs:250` (`src/theme.rs`): `include_str!` paths.
- `main.rs:51` and `pages/combobox.rs:66`: `#[path]` to `crates/shadcn/tests/support/*.rs`.
- `main.rs:212` (`verdict/.photos`), `pages/message.rs:30` (React avatars), `verdict.rs:318` (better.tsv),
  `text_sample.rs:22` (text-sample.tsv).
- `pages/button_group.rs:11`, `pages/input_group.rs:425-429`: shadcn `assets/icons/tabler`.
- `verdict.rs:828,855`, `showcase_tests.rs:168`, `docs/fidelity.rs:27`: `../../target` stays the right
  depth (`crates/docs`).
- `main.rs:3`, `record.rs:6`: usage comments.

Docs and role files:
- `README.md:29,30,53`, `crates/shadcn/README.md:105,111,112,130-132,191,207`, `docs/field.md:19`:
  `cargo run -p docs`.
- `.claude/agents/performance-dx-lead.md:10` names `crates/shadcn/bench.sh`. It stays valid.
- `AGENTS.md` links (`bench.sh`, `verdict/run.sh`, `better.tsv`) stay valid.
- Not updated: ADRs, `docs/m10/*` notes, `docs/baseline-*`, `docs/release-notes-0.1.md` (historical).

DOCS-GROUPS adds:
- `crates/chatcn/Cargo.toml`: drop `[[example]] gallery`; the self dev-dependency with `gallery` stays.
- `crates/chatcn/src/gallery/mod.rs:1-2`: doc comment (owner: the next batch touching it).
- `docs/m10/chatcn-batch-guide.md:211-215`: `cargo run -p docs -- --shots target/chatcn-shots chatcn/<name>`.
- `crates/shadcn-blocks/examples/blocks.rs`: deleted. Its `jiff` use moves with the pages.

## Proposed ledger tasks (engineering-manager adds; port lane, wave 4)

### DOCS-CRATE: move the docs example into `crates/docs`, behaviour unchanged. Cap 2.
- Starts after STY-LUMA commits. STY-LUMA claims `examples/docs/main.rs` and `pages/{input,sidebar,textarea}.rs`.
  No other task may hold a claim under `crates/shadcn/examples/docs` while it runs. The EM does not start
  the next STY-* task until it commits.
- Claims (pre-move): `crates/shadcn/examples/docs`, `crates/shadcn/Cargo.toml`, `crates/shadcn/bench.sh`,
  `crates/shadcn/verdict/run.sh`, `crates/shadcn/verdict/text.sh`, `crates/shadcn/verdict/main.ts`,
  `crates/shadcn/verdict/react/demo-diff.tsv`, `crates/shadcn/README.md`, `crates/gui/tools/ax_check`,
  `crates/gui/tests/process_state.rs`, `tools/check.sh`, `tools/measures.txt`, `tools/score.py`,
  `README.md`, `docs/field.md`, `Cargo.lock`. Then `crates/docs` once it exists (claim needs an existing
  path).
- Acceptance:
  1. `crates/shadcn/examples/docs` is gone, and `git log --follow` works on moved files (`git mv`).
     The shadcn manifest has no docs example. No crate depends on `docs`.
  2. Before the move, take `docs --shots` of `button`, `sidebar` and `data-table` (light) into
     `target/docs-crate/before`. After the move, the same shots are byte-identical.
  3. `cargo test -p docs` passes plain and with `GUI_COLD_CHECK=1`. This is the suite the example ran
     with `test = true`.
  4. `score.py --measure`: DOCS-MEASURE lines are identical, and there is no REGRESS. `score.py`: the
     `docs-app` legacy count is unchanged, and the test count is not lower.
  5. `crates/shadcn/verdict/run.sh` on the three demos above gives the same scores.
     `crates/shadcn/bench.sh button` runs.
  6. `rg 'examples/docs|--example docs'` outside the historical docs listed above returns nothing.
     `tools/check.sh` is green.

### DOCS-GROUPS: Blocks and chatcn sections in the docs sidebar. Cap 2.
- Starts after DOCS-CRATE commits and after CHATCN-B09, B11 and B12 commit, because they edit
  `chatcn/src/gallery/*`, which the docs build compiles. It edits no `chatcn/src` path, so later batches
  run alongside it.
- Claims: `crates/docs`, `crates/chatcn/examples`, `crates/chatcn/Cargo.toml`,
  `crates/shadcn-blocks/examples`, `crates/shadcn-blocks/Cargo.toml`, `docs/m10/chatcn-batch-guide.md`,
  `README.md`, `Cargo.lock`.
- Acceptance:
  1. The sidebar shows Getting Started, Components, Blocks and chatcn, in that order. chatcn has one
     sub-heading per `chatcn::gallery::PAGES` category. ⌘K finds pages in all groups. A new chatcn page
     registered in `PAGES` appears with no docs edit.
  2. Each new page shows its preview, its Code tab (from the page's source file) and its doc (from the
     module `//!`).
  3. `docs --shots <dir> chatcn/<name>` and `blocks/<name>` play the page script. For three chatcn pages
     and both blocks, the shots match those of the old gallery and blocks examples, taken before deletion.
  4. `crates/chatcn/examples/gallery` and `crates/shadcn-blocks/examples/blocks.rs` are deleted. Their
     shell tests are re-expressed in `crates/docs`, and the test count is not lower. `cargo test -p chatcn
     --test gallery` still passes plain and cold.
  5. `cargo test -p docs` passes plain and with `GUI_COLD_CHECK=1`. The shadcn-page DOCS-MEASURE lines are
     unchanged. New measure cases cover opening one chatcn page and one blocks page.
  6. The docs release build time and binary size are recorded before and after in this brief.
     performance-dx-lead is consulted on the delta. `tools/check.sh` is green.
