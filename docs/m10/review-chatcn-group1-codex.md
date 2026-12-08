VERDICT: FIX

1. **IMPORTANT — The expanded chat sidebar can panic during layout.**
   `crates/chatcn/src/shell/chat_sidebar.rs:134` reads the public reactive
   `min_width` value and keeps it as the lower bound. The expanded width
   binding at line 235 passes that bound to `f32::clamp` at line 140. If
   `min_width` is NaN, computing the upper bound with `max` leaves the lower
   bound NaN, so `clamp` panics.

   **Repro run.** Compiled the sidebar's bound and width expressions on
   standard Rust from stdin with
   `rustc --crate-type lib --emit metadata -o /dev/null -`. The input was

   ```rust
   const MIN: f32 = f32::NAN;
   const MAX: f32 = 288.0_f32.max(MIN);
   const _: f32 = 260.0_f32.clamp(MIN, MAX);
   ```

   The compiler reported E0080 inside `f32::clamp` because a bound was NaN.
   The equivalent component regression mounts an expanded
   `chat_sidebar(ChatSidebarProps::default().min_width(f32::NAN))` and
   settles layout at the default width. The repro exercised the numeric
   expression directly. Cargo and the GUI scenario were not run.
