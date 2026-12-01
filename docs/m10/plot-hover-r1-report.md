# PLOT-HOVER r1

The pre-fix `cargo test -p gui --locked --test plot_marks` run passed
eight tests and failed three. On the first generated resize the stationary
plot reported mark 1 at x = 37.5 while the fresh plot reported mark 0 at
x = 34.6875. Appending a bar painted the probe pixel black but left the
hit at None. Narrowing a hovered bar never called the handler that should
receive the transition to None. The removal and late-write control passed.

## Implementation

The window keeps one hovered drawing. On pointer input it uses the local
coordinates from the existing hit test. After layout it checks the mounted
drawing before paint, so a callback can change a sibling tooltip in the same
frame. The hit query reads the resolved mark picture used by paint, including
its content box, device scale and series snapshots. The plot's existing
indexed query handles the points. A stationary frame with the same change
counter, frame epoch, scale and pointer skips that query.

The plot stores the optional hover radius in its picture. A private event
uses the existing hover-listener slot. Its trait-object pointer representation and
the allocation count of ordinary node listeners stay the same. The input
state records its result before user code runs. Real pointer-move handlers
retain their own dispatch.

## Regression coverage

| Failure | Evidence in `plot_marks.rs` |
|---|---|
| Stale geometry or identity after resize and append | The seeded mounted-groups test keeps the pointer stationary across edits, compares a newly hovered independent mount, samples opaque mark and background pixels, and checks node identities and zero steady paint. |
| Hit before picture publication, re-entry from a listener | The enter handler in `pointer_between_write_and_paint_uses_the_mounted_snapshot` changes width and appends a point before the pointer query. |
| A callback write arriving a frame late | The append test samples both the new bar and a separate swatch bound to the reported hit in the first frame. |
| No-hit, leave and panic recovery | The narrowing test forces the no-hit handler to panic, restores the mark, leaves the plot and changes it again. It counts real pointer moves. |
| Disposed plot and late source write | The removal test hovers the plot, removes it, then changes a former dependency. It checks reader and callback counts. |

## Chart integration

The public caller in `crates/shadcn/src/chart.rs` already has the required
registration:

```rust
p = p.on_hover(move |h| active.set(h.and_then(|h| usize::try_from(h.index).ok())));
```

The resize and append regressions now run by default using this caller.

## Local results

| Check | Result |
|---|---|
| GUI `plot_marks` | 11 passed plain and 11 with `GUI_COLD_CHECK=1` |
| GUI unit tests for handler ordering, plot hits and stationary node hover | 3 passed plain and 3 cold |
| shadcn `content_measure` | 9 passed plain and 9 cold, including resize and append |
| shadcn `content_measure` release measurement command from `tools/measures.txt` | Both ignored harnesses passed plain and cold. Point and stream each reported 0 setups, 0 unmounts and 1 binding in both runs. |
| GUI Clippy, all targets, warnings denied | Passed |
| `python3 tools/score.py --measure` | Exit 0, 57 cases, zero regressions and zero failed commands |

The additional workspace source inventories in `kept_closures` and
`process_state` remain red. Their diagnostics include the pre-existing
`plot::Reader`, ported component fields and field-replay statics. The
inventories reported no new hover field. Issue 218 tracks closure inventory
reconciliation. The scoreboard also warned that aggregate engine debt grew
from 22 to 27 open issues.

## Round 2

D149 supersedes round 1's pre-paint timing. The presented frame determines
the hit. A sibling bound to that hit paints on the following frame. The
resize and append chart regressions exercise this presentation boundary.

The window hit test selects the drawing. Its presented picture, content
box and border-box origin travel in a sparse table shared across commits.
The query uses the same drawing and device coordinates that paint used.
The shown transform maps the resulting anchor back to the window. The
compositor compares the interactive picture and its mapping when deciding
whether to wake a window with a resting pointer.

`commit_hover` commits the chain and the plot result together and queues
their notifications before running user code. A plot starts at `None`,
ignores boundary notifications, and delivers distinct results. Removal
clears its state. The layout loop no longer queries a remembered plot.

| Deliberately broken variant | Observed failure (each test exited 101) |
|---|---|
| Query the previous node by ID after an overlay covers it | Seed 3, overlay step, reported a hit at x=69 instead of the leave. |
| Return the laid anchor after scrolling the second plot into view | The anchor was (65, 100). The expected window anchor was (65, 0). |
| Deliver leave from the boundary listener as well as the plot result | The hidden step recorded two consecutive `None` values. |
| Reuse the previous hit when the mounted picture changes | The appended bar painted under the probe, but its callback still reported `None` instead of index 1. |

All four fault injections were removed. Before the redesign, the sibling
swatch also failed the new timing rule: it was black in the append frame.
The timing test now samples a white swatch in that frame and black in the
next. The obstruction generator compares the entire stream to fresh mounts
hovered by real moves. The grouped-bar generator includes moves queued
under an older presentation. The two-plot scroll case compares window
anchors, and the feedback case narrows its own mark and replaces instances
with repeated and changed keys. The steady-frame test counts plot queries
and paint recordings. The presented-frame test checks sparse table size
and sharing.

| Round 2 verification | Plain | `GUI_COLD_CHECK=1` |
|---|---:|---:|
| `gui --test plot_marks` | 14 passed | 14 passed |
| GUI library filter for chunk, resting-pointer boundary and steady-plot tests | 40 passed | 40 passed |
| Presented-picture compositor wake test | 1 passed | 1 passed |
| Queued move under an older presented picture | 1 passed | 1 passed |
| `shadcn --test content_measure` | 9 passed | 9 passed |
| Release `content_measure -- --ignored --nocapture --test-threads=1` | 2 passed | 2 passed |

Both release harnesses reported zero setups, zero unmounts and one
binding in each mode. GUI Clippy passed with `--all-targets -- -D warnings`,
and rustfmt passed on the task's Rust files. `score.py --measure` exited
0 with 57 cases, zero regressions and zero failed commands. Its workspace
engine-debt warning was 22 → 26.

## Round 3

Paint records whether a hit target has `Content::Drawn` when it builds
the hit record. The compositor reads that flag after the window hit test.
An ordinary hit returns before the drawing-table lookup. On arm64 macOS,
`size_of::<Hit>()` measured 120 bytes both before and after adding the flag.

The regression test rests the pointer inside a 32 × 32 ordinary box and
counts table searches while presenting a second frame. Before the guard,
the test failed with two searches against an expected zero. With the guard,
it passed with zero. In the chart scenario, appending a bar triggered two
searches over the plot (one per presented frame), zero over its ordinary
parent and zero with the pointer outside the window. Only the plot woke
the UI.

| Test | Plain | `GUI_COLD_CHECK=1` |
|---|---:|---:|
| `gui --test plot_marks` | 14 passed | 14 passed |
| `gui --lib chunk` | 38 passed | 38 passed |
| `gui --test shown_frames` | 28 passed | 28 passed |
| Resting-pointer boundary, ordinary-node cost and plot wake | 3 passed | 3 passed |
| `shadcn --test content_measure` | 9 passed | 9 passed |
| `shadcn --test content_measure -- --ignored` | 2 passed | 2 passed |

The two release content harnesses each recorded zero setups, zero unmounts
and one binding in both modes. GUI Clippy passed with `--all-targets -- -D warnings`.
Rustfmt passed on the task's Rust files. `score.py --measure` exited 0 with
57 cases, zero regressions and zero failed commands. It also reported the
workspace engine-debt warning (22 → 25).
