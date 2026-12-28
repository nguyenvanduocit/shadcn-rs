# How a shrunk layer is read

#1262, D566 · 28 December 2026 · measured on a MacBook Air, base a8ff794a

A layer's composite took one bilinear tap for each pixel. It now takes the mean of `n` taps along each axis, `n` the
texels a pixel spans, rounded up, 16 at most, spread over `min(1, 3 (span - 1) / span)` of the span.

## Against the layer's own pixels averaged

Mean (largest) difference in levels of 255. A photo of noise in blocks of 4 px, lines a pixel wide, text of 16 px.

| Scale | Photo before | after | Lines before | after | Text before | after |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 0 | 0, same bits | 0 | 0, same bits | 0 | 0, same bits |
| 2 | 9.99 (108) | same bits | 6.90 (64) | same bits | 16.17 (94) | same bits |
| .95 | 3.52 (48) | 3.59 (48) | 0.96 (16) | 0.91 (16) | 5.07 (41) | 5.09 (41) |
| .3 | 18.16 (81) | 3.36 (14) | 2.82 (30) | 0.11 (1) | 33.25 (115) | 2.01 (8) |
| .06 | 54.53 (147) | 0.87 (6) | 13.36 (49) | 0.23 (0) | 56.47 (169) | 1.15 (4) |
| .3 turned 30° | 19.02 (103) | 1.13 (9) | 10.65 (167) | 0.50 (10) | 25.77 (143) | 1.51 (11) |
| .06 turned 30° | 54.69 (166) | 0.29 (1) | 21.20 (233) | 0.24 (1) | 53.83 (197) | 0.35 (1) |

At scale 1 turned 30° the mean and the largest difference are the same and the bits are not: the texture is larger
than the layer, and its right and bottom edges were read into the empty part and then cut by coverage again. A tap now
stays within the layer's own texels, so all four edges are alike. A scale factor of 2 gives the same figures as 1.

## The ink a line of one texel keeps

The least and the most over 400 places it can fall in, 1 being its share. By arithmetic (bilinear taps), not read back.

| Scale | One tap | Spread over span - 1 | As built |
| --- | --- | --- | --- |
| .9 | .99 to 1.11 | .99 to 1.08 | .99 to 1.05 |
| .7 | .82 to 1.43 | .82 to 1.28 | .87 to 1.12 |
| .5 | 0 to 2.00 | .50 to 1.50 | 1.00 |
| .3 | 0 to 3.33 | .35 to 1.53 | .97 to 1.11 |
| .06 | 0 to 16.67 | .02 to 1.07 | 1.00 to 1.02 |
| .05 | 0 to 20.00 | 0 to 1.24 | .94 to 1.22 |
| .04 | 0 to 25.00 | 0 to 1.56 | .68 to 1.51 |
| 1/32 | 0 to 32.00 | 0 to 2.00 | 0 to 1.92 |

Below about .05 the 16 taps lie more than a texel apart and thin lines begin to come and go again.

## In a live window

A board of 10,400 physical px (676 icons, 676 labels, 52 lines) in a window, release build, GPU time a frame, median of
each run. Before: 21.7, 25.3, 24.2 ms; the third run stopped presenting after its first row.

| | Before | After |
| --- | --- | --- |
| pan at .06 | 22 to 25 ms | 36 to 37 ms |
| pan at .1 | 26 to 28 ms | 24 to 26 ms |
| pan at .3 | 21 ms | 18 to 19 ms |
| pan at .9 | 8 to 13 ms | 9 ms |
| zoom .06 to .3 | 23 ms | 27 to 28 ms |

Frames reached the screen 33 to 83 ms apart both before and after. Other builds ran on the machine during the first
run of each.

## Across the texture limit

A group past the limit draws its images straight (D563). The step on crossing it, at .1, mean levels, with the first
form of the read: photo 3.9, lines 3.5, text 19.9, touching images 15.5. Drawn straight, items that touch let what is
behind show between them: at .1 a grid of touching boxes is 16.7 off its average (80 at most) against 0.4 through the
layer, and one cut by its own clip 36.5 (159) against 0.7.
