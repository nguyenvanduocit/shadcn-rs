# CHATCN-B16 Data handoff

The checkout contains uncommitted B16 work in `crates/chatcn/src/data`,
`crates/chatcn/src/gallery/data` and `crates/chatcn/tests/data.rs`.
All 20 inventory entries have implementations and registered Data gallery pages.
The orchestrator owns the commit.

| Element | Tests | Coverage |
| --- | ---: | --- |
| sankey-chart | 6 | Placement, pointer and keyboard walking, live props, retry, table |
| heatmap-chart | 3 | Reading bins, accessible summary, a large grid in one chunk |
| treemap-chart | 3 | Layout, zoom, and removal of the current group |
| cohort-table | 3 | Averages, comparisons, and denominator switching |
| funnel-chart | 2 | Biggest drop and keyboard walking |
| candlestick-chart | 3 | Range, selected day, and event labels |
| histogram-chart | 1 | Mounted bin width control |
| box-plot | 1 | Outlier calculation |
| chart-annotation | 1 | Moving focus, selecting a callout, and clearing selection |
| forecast-chart | 1 | Selected horizon total |
| data-table | 3 | Windowing, header selection, and keyboard resizing |
| ai-spreadsheet | 1 | Windowing and the active accessible grid cell |
| analysis-notebook | 1 | Staleness propagation and redefinition |
| nl-to-sql | 2 | Applying a repair to the executed statement and rejecting a late repair after edits |
| column-profile | 1 | Null count and conversion threshold |
| pivot-table | 2 | Weighted averages, empty intersections, and field movement by key |
| chart-spec-editor | 3 | Aggregation, scatter walking, and rejection of a late answer |
| insight-card | 1 | Query disclosure |
| notebook-cell | 1 | Joined output chunks and disclosure |
| sql-result | 2 | CSV escaping, mixed record shapes, and full-value disclosure |

Data Table and SQL Result share a virtual table body. AI Spreadsheet builds its
visible window from row ids and sparse cell updates. Pivot Table computes aggregate
records per input snapshot and placement, then passes them to Data Table for
windowed painting. SQL Result and Notebook Cell reuse the shared highlighted
code display. Analysis Notebook composes Notebook Cell.

Issue 525 tracks pinning the logical first column and absolute accessible row
indexes on server pages. Issue 526 tracks a built-in file save dialog for the
SQL CSV action. The application can supply an export callback today. Issue 529
tracks interruptible cross-type mark morphing. Issue 530 tracks locale formatting.
Issues 512 and 527 were closed after implementing callout roving focus and the
grid's active descendant. The earlier shadcn Side import issue 513 is closed.

There is remaining reference parity work. Chart Spec Editor changes marks as
a discrete update. AI Spreadsheet accepts caller-supplied column progress totals
and does not reproduce every reference transition. Some reference examples, styling
and customization hooks still lack equivalent gallery coverage. The screenshot
captures and scenario suite are complementary.

## Verification

The Data-only harness uses the actual Data modules and their shared dependencies,
with a source root supplied on standard input. This avoids editing the shared
checkout while the neighboring batches build. Its output binary is
`target/chatcn-b16-final-scenarios`. It passed all 40 scenarios plain and cold and
played all 20 Data gallery scripts in both modes. Isolated Clippy with workspace
lint flags passed on the Data components, gallery and test file.

| Check | Wall time | Result |
| --- | ---: | --- |
| Isolated data scenarios | 5.946 s | 40 passed |
| Isolated cold data scenarios | 4.696 s | 40 passed |
| Isolated Data gallery | 11.758 s | 20 scripts passed |
| Isolated cold Data gallery | 18.328 s | 20 scripts passed |
| Rustfmt on owned Rust files | 1.901 s | Passed |
| Isolated dark screenshot pass | 26.031 s | Captures for 20 pages |
| cargo test -p chatcn --test data | 20m 06.17s | 40 passed, including shared build-lock wait |
| GUI_COLD_CHECK=1 cargo test -p chatcn --test data | 9m 12.70s | 40 passed, including shared build-lock wait |
| Cold run of the same Cargo-built Data test binary | 4.471 s | 40 passed |
| cargo test -p chatcn --features gallery --test gallery | 13m 06.54s | Failed outside Data in Observability's Trigger Builder with a stale snapshot |
| GUI_COLD_CHECK=1 cargo test -p chatcn --features gallery --test gallery | 3m 45.39s | Same Trigger Builder stale snapshot |
| Isolated Data rerun with the explicit scatter builder | 5.806 s | 40 passed |
| Isolated cold Data rerun with the explicit scatter builder | 4.414 s | 40 passed |
| Rustfmt after the explicit scatter builder | 1.531 s | Passed |
| cargo test -p chatcn --test data after the explicit scatter builder | 13m 23.96s | 40 passed, including lock wait |
| GUI_COLD_CHECK=1 cargo test -p chatcn --test data after the explicit scatter builder | 8m 35.03s | 40 passed, including lock wait |
| Cold run of the refreshed Cargo-built Data test binary | 5.222 s | 40 passed |
| cargo clippy -p chatcn --features gallery --lib --test data --no-deps -- -D warnings | 10m 15.29s | Passed after the scatter-builder edit |
| Targeted cargo Clippy rerun after the cold suite | 9m 47.50s | Passed, including lock wait |
| cargo build -p chatcn --all-targets --locked | 17m 50.64s | Passed, including lock wait |
| Full gallery binary from the locked build after the Trigger Builder fix | 2m 43.59s | Passed |
| Cold run of that full gallery binary | 3m 34.59s | Passed |
| cargo test -p chatcn --features gallery --test gallery (final retry) | 6m 13.34s | Passed, including lock wait |
| GUI_COLD_CHECK=1 cargo test -p chatcn --features gallery --test gallery (final retry) | 6m 52.39s | Passed, including lock wait |

The dark captures in `target/chatcn-b16-shots` predate the last row-gutter
and spacing edits. I compared the AI Spreadsheet and SQL Result captures with
their local reference PNGs. They have the corresponding content and state
structure with different spacing, labels and fixtures. Visual reference parity
has not been verified across all states.

The chart spec exposes an explicit public `ChartSpec::scatter(bool)` builder.
Both Data modes, targeted Clippy and the locked all-target build passed after
the explicit builder edit. The final Cargo gallery runs and direct runs of the
full gallery binary passed in both modes after the neighboring Trigger Builder
changed.

## Follow-up

Question to SQL now records the submitted statement and its editor revision
before invoking the application. A late diagnostic continues to display the
statement it describes. Its repair can only be applied while the editor is on
that revision and has no uncommitted input method composition. Editing back to
the same text creates a new revision.

The regression failed when the repair guard was removed, replacing
`SELECT updated` with `SELECT repaired`. Both focused scenarios passed with
the guard enabled on the final sources, plain in 3.188 s and cold in 0.936 s.
All 41 Data scenarios passed in the isolated harness in 6.536 s plain and
6.100 s cold.

| Follow-up check | Wall time | Result |
| --- | ---: | --- |
| cargo test -p chatcn --test data | 12m 41.22s | 41 passed, including shared build-lock wait |
| GUI_COLD_CHECK=1 cargo test -p chatcn --test data | 17m 47.81s | 41 passed, including shared build-lock wait |
| Cold run of the same Cargo-built Data test binary | 5.82 s | 41 passed |
| cargo clippy -p chatcn --features gallery --lib --test data --no-deps -- -D warnings | 5m 00.11s | Passed, including shared build-lock wait |
| Rustfmt on the follow-up Rust files | 0.149 s | Passed |
