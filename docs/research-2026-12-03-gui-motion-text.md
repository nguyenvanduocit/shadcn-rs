# Sampling motion for transformed text

## Round 1 precision investigation

D188 keeps the flight recording fixed. For a single panel between deadlines, both captures reuse its glyph chunks and apply the sampled pose through the same placement code (crates/gui/src/compositor/compose.rs:416–435). The viewport and endpoint research explains how the recording and identity decisions work. Here the matrix remains active throughout the failing samples.

Playback inverted the cubic timing curve in single precision. The independent declaration evaluates it in double precision with De Casteljau interpolation and rounds the ordinate once (crates/gui/src/motion/referee.rs:7–30). At 49 ms in the zoom, the original captures differed by six channel levels at pixel (16, 16). At 35 ms in the turn, they differed by three levels at (55, 14). Both exceeded the two-level tolerance. The original code also failed the seeded transform sequence at its first mid-turn sample.

Stylo uses double precision for inversion and evaluation of CSS timing curves (references/stylo/style/bezier.rs:84–118). Playback now bisects in double precision, evaluates its Bernstein polynomial there and rounds the result to the engine's progress type (crates/gui/src/motion.rs:55–75). This change alone passes the real GPU referee at both zoom samples and all three turn samples. It retains D188's recording grid and the referee's separate timing and interpolation implementation. Failure class 26 covers the two paths to the sampled pose. Class 31 concerns retirement at identity.

## Round 2 inversion rule

The ten-turn repro exposes a stationary point. At input 0.5 the curve with x controls 1 and 0 has the exact solution t = 0.5, but adjacent parameters can yield the same binary64 abscissa. Algebraically equivalent polynomials can therefore select different parameter values.

For normalized binary32 input, return either endpoint verbatim. Widen the input and controls exactly to binary64. Evaluate both coordinates with the Bernstein expression below, rounding each elementary operation to binary64, with no contraction or reassociation.

```text
u = 1 - t
first  = (((3 * u) * u) * t) * p1
second = (((3 * u) * t) * t) * p2
third  = (t * t) * t
coordinate = (first + second) + third
```

Start with bounds [0, 1]. For at most 48 iterations take their binary64 midpoint. On equality with the input, select that midpoint immediately. Otherwise replace the lower bound if the evaluated x is smaller, or the upper bound if it is larger. After 48 unequal comparisons select the midpoint of the final bounds. Evaluate y at the selected parameter and round once to binary32, nearest with ties to even. Playback and the declaration implement this rule separately. An exact hit on the first iteration preserves the mathematically known stationary midpoint.
