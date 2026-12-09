# K4d findings for round 5

Merged from round 4: 2 important (repro ran), 0 not fixed, 0 plausible.

## Important (fix at the root cause)

- **A row inside a never-placed layer keeps its scope until the animation deadline** (codex; minor; Nesting and wrappers) crates/gui/src/layout/patch.rs:440
  D058 requires disposal in the removal frame when every output root is offstage. component.rs:2661 expands the deferred content, and component.rs:2636 splices the show output into its ordinary div. component/control.rs:890 starts the timed exit. component/control.rs:1508 and component/presence.rs:86 stamp the exiting row's root inside that div. In layout/patch.rs:432 the hidden declarer has no retained layer node. Line 440 inspects only the layer content root (the unstamped div), then line 444 skips its contents. The owner is absent from layout/write.rs:113's nominees. component/control.rs:1826 takes the empty-report path, so the original deadline at component/control.rs:1884 drives teardown. The branch mounted once and its cleanup count stayed at zero in the removal frame, reaching one only after advancing the clock. The existing k4d_presence.rs:593 places the deferred wrapper directly in the exiting row's output, so its content root carries the stamp and that test passes. The independent nested leave/revival case passed. The failing case enabled cold checks and observed the public cleanup callback independently of layout's index.
  
  Repro file (failing test):
  ```rust
  use gui::app::Scenario;
  use gui::component::show;
  use gui::prelude::*;
  use gui::{Animation, Display, Positioning, Signal, deferred, div, on_cleanup, text};
  use std::cell::Cell;
  use std::rc::Rc;
  
  #[test]
  fn control_inside_never_placed_layer() {
      let open = Signal::new(true);
      let mounted = Rc::new(Cell::new(0));
      let setups = mounted.clone();
      let ended = Rc::new(Cell::new(0));
      let observed = ended.clone();
      let mut s = Scenario::measuring(move || {
          let observed = observed.clone();
          let setups = setups.clone();
          div().child(div().display(Display::None).child(deferred(Positioning::Fill,
              div().child(show(move || open.get(), move || {
                  let observed = observed.clone();
                  setups.set(setups.get() + 1);
                  on_cleanup(move || observed.set(observed.get() + 1));
                  div().duration_ms(200.0).exit_animation(Animation::exit().fade(0.0)).child(text("inside"))
              }))
          ))).into_element()
      }, 600, 400, 1.0).unwrap();
      s.check_cold(true);
      s.play_motion();
      s.settle().unwrap();
      s.act("remove hidden layer child".to_owned(), || open.set(false));
      s.settle().unwrap();
      let at_removal = ended.get();
      s.wait(std::time::Duration::from_millis(400));
      s.settle().unwrap();
  
  Repro output: $ cargo test --locked -p gui --test repro_k4d_codex
  running 2 tests
  test control_inside_never_placed_layer ... FAILED
  test inner_exit_survives_outer_leave_and_revival ... ok
  
  thread 'control_inside_never_placed_layer' (2729338) panicked at crates/gui/tests/repro_k4d_codex.rs:35:5:
  assertion `left == right` failed: mounts, cleanups at removal, cleanups after deadline
    left: (1, 0, 1)
   right: (1, 1, 1)
  
  test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.67s
- **Ending hidden exits is quadratic in leaving rows: clearing 32k rows with exits under a hidden ancestor takes ~950 ms, versus ~42 ms without exits and ~250 ms for the visible case including teardown** (claude; long-term; 13 Growth per frame and quadratic scans) crates/gui/src/component/control.rs:1824
  Workload: a keyed `each` of N rows with exits, inside a container that is display:none (an inactive tab or a collapsed panel), cleared in one write. This is the 'row removed while hidden' path from D046 §4. Each doubling of N costs about 4.3x when the container is hidden. The same N rows without exits (linear, 42 ms at 32k) or with the container visible (linear; 144 ms clear + 105 ms timed teardown at 32k) do not show this. At 100k rows the extrapolation is about 9 s for one frame. The plan targets lists with millions of items.
  
  Code path:
  1. control.rs:1504-1509 resolve_control calls leaving_copy on each of the N leaving rows. presence.rs:84-87 stamps each root's `exit_root`.
  2. layout/patch.rs:237-243 resolve under `hid`: set_exit_root nominates each owner (layout/mod.rs:1233-1255). Because the node is quiet, it nominates again.
  3. layout/write.rs:110-125 report_exit_visibility: no placed root, so it calls leaving_hidden(owner) once per row. control.rs:1808-1818 pushes onto the `HIDDEN` Vec, which now holds N owners and dedupes only against `last()`.
  4. app.rs:938-942 end_hidden_exits (control.rs:1824-1852): for each DUE node, `rows.into_iter().filter(|&r| ... hidden.contains(&owner))` is a linear Vec scan for each of the N leaving rows. That is N*N/2 comparisons on average.
  5. control.rs:1019-1026 `end_now(&offstage)` runs `rows.contains(&e.id)` for each of the N exits against the N offstage ids, another N*N scan.
  Only these steps differ between the hidden-with-exits run and the two linear controls. leaving_copy and the teardown also run in the visible case, which stays linear. The fix is to make `hidden` and `offstage` hash sets, or to sort them once. The K4d class-13 probe (exit_visibility_queries_only_nominated_roots) counts only placed_at queries and never feeds many leaving rows through end_hidden_exits, so it misses this.
  
  Repro code (crates/gui/tests/repro_k4d_claude.rs, deleted):
  ```rust
  fn leaving(d: Div) -> Div { d.duration_ms(200.0).exit_animation(Animation::exit().fade(0.0)) }
  fn clear_rows(n: u32, hidden: bool) -> (Duration, usize) {
      let rows = Signal::new((0..n).collect::<Vec<u32>>());
      let ended: Rc<Cell<usize>> = Rc::default();
      let e = Rc::clone(&ended);
      let mut s = Scenario::measuring(move || {
          let e = Rc::clone(&e);
          div().display(if hidden { Display::None } else { Display::Block })
              .child(each(move || rows.get(), |r| *r, move |row| {
                  let e = Rc::clone(&e);
                  on_cl
  Repro output: cargo test -p gui --release --test repro_k4d_claude clearing_hidden -- --nocapture --test-threads 1 (1-min load ~18, so absolute times are noisy; the scaling is the evidence)
  n=4000: hidden clear 24.154583ms (ended 4000), visible clear 16.318916ms (ended 4000)
    visible n=8000: timed teardown of all rows 23.675334ms (ended 8000)
  n=8000: hidden clear 59.566875ms (ended 8000), visible clear 34.680917ms (ended 8000)
    visible n=16000: timed teardown of all rows 50.927916ms (ended 16000)
  n=16000: hidden clear 220.732208ms (ended 16000), visible clear 68.475667ms (ended 16000)
    visible n=32000: timed teardown of all rows 104.772375ms (ended 32000)
  n=32000: hidden clear 948.574709ms (ended 32000), visible clear 143.856709ms (ended 32000)
  n=8000: hidden clear, no exits 10.858542ms
  n=16000: hidden clear, no exits 21.426833ms
  n=32000: hidden clear, no exits 41.79525ms
  (an earlier run had the same shape: 4000 -> 23 ms, 8000 -> 60 ms, 16000 -> 217 ms, 32000 -> 967 ms)

## Not fixed per the original reviewer

- none

## Plausible (no run repro: first add it as a regression test and show it fails; drop it if it does not)

- none
