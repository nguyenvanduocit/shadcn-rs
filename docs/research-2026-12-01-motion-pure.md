# MOTION-PURE research note (2026-12-01)

A hover enter and leave can both reach one overlay trigger before the frame clock advances. D150 assigns the exact sampled value, retained run and scheduling deadline to gui motion. The cold frame must be able to repeat that sample.

- Blink compares iteration and fraction before interpolating, and samples from stored endpoints when either changes. Its reversal uses the previous shortening factor and sampled progress, so an immediate reversal can shorten to zero. See `references/chromium/third_party/blink/renderer/core/animation/transition_interpolation.cc:17-39` and `css/css_animations.cc:2983-3003` in the same directory (Chromium git tree 6b00e735).
- Iced handles duplicate redraw timestamps explicitly. It requests another redraw and only advances the program on a new timestamp. Views can read the stored instant again during diff. See `references/iced/widget/src/transition.rs:183-187,211-239`. Its sampling API takes an immutable animation and an explicit instant in `references/iced/core/src/animation.rs:119-124`.

Blink's interrupt fixture starts a two-second move, reverses with zero duration after 600 ms, and requires exactly the target on the next sample. See `references/chromium/third_party/blink/web_tests/transitions/interrupt-zero-duration.html:22-42`. Our reproduction also examines the reversal frame itself, where a retained expired run changes the next cold sample.

Here the target itself may change at the same timestamp, so caching by time alone would lose a hover event. Sample from retained endpoints, return them directly at the easing boundaries, and retain only runs whose nanosecond end is in the future. Check the new run after shortening and clock conversion. Revisit if a replay of a legal same-clock target sequence changes the track, deadline or frame.

For round 2, Blink's negative-delay branch at lines 2995–3003 multiplies the duration by the reversal factor and applies the same factor to a negative start delay. The peer's sparse checkout keeps this source in Git. Read it locally with `git -C references/chromium show 6b00e735:third_party/blink/renderer/core/animation/css/css_animations.cc`. At a 0.5 reversal factor, a one-second duration and −500 ms delay therefore become 500 ms and −250 ms. The logical start can precede the first application frame.
