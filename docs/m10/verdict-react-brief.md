# VERDICT-REACT: verdict judges against shadcn React (the user, 2026-12-03, D185)

**Why.** Verdict renders shadcn-vue (pin d1bf1b3) in Chrome and scores our native render against it. The Vue port has
its own bugs, and verdict rewards copying them: its command sheet targets `[cmdk-group-heading]` while Reka renders
`data-slot=command-group-heading`, so the group headings come out unstyled. The value we port is shadcn's design, and
React is where it comes from. The user decided: verdict compares with shadcn React.

**Reference.** shadcn-ui/ui `apps/v4`, the radix base (`registry/bases/radix`, `examples/radix`, 582 examples), every
style (vega, nova, maia, lyra, mira, luma, rhea, sera), light and dark, rendered in Chrome the way verdict renders Vue
today. Pin a commit in `fetch.sh` (`references/shadcn-ui` is at 45bbf9ba; pin that or the newest commit that builds).
shadcn-vue stays only as the fallback for components React does not have: tags-input, number-field, pin-input,
range-calendar (check the full list and record it).

## Deliver
1. **The React harness.** `fetch.sh` fetches the pinned React sources (sparse, like Vue) and builds a page that mounts
   one React example by name, with a chosen style and theme. `shoot.mjs` shoots it like the Vue page. Keep the rest of
   the pipeline (compare, ratchet, report, better.tsv, floor.tsv) as is: one pipeline, two reference sources.
2. **The demo map.** Each native gallery demo maps to its React example (`accordion-demo.tsx` …). Write the map as data
   (a tsv), generated where names line up and hand-written where they don't. A demo with no React twin falls back to
   Vue and the report says so. A React example with no native demo is listed as missing (a coverage gap to file).
3. **Rebaseline.** Run vega against React over every page and write `baseline/vega.tsv` and the vega floor at the score
   reached. A demo that drops is either a real gap (file it with its cause) or a React/Vue difference; say which.
   Prune `better.tsv` rows that only excused a Vue bug, and keep rows that are real improvements over React.
4. **Docs.** Update the verdict README/comments, `AGENTS.md`'s verdict bullet and any doc that says "shadcn-vue in
   Chrome" (`docs/release-standard.md`, ADRs only by a note pointing at D185).

The style tasks (STY-NOVA, STY-MAIA, STY-LYRA) are running against Vue now. Their component work carries over. When the
React harness works, tell the orchestrator. Those styles then rebaseline against React, and their ≥ 99 target counts
against React.

**Lane.** Port lane (tooling, D112), cap 2, one Codex review. Claims: `crates/shadcn/verdict/fetch.sh`, `run.sh`,
`shoot.mjs`, `main.ts`, `index.html`, `vite.config.ts`, `package.json`, `package-lock.json`, `styles.mjs`,
`design-system.ts`, a new `crates/shadcn/verdict/react/` dir, `baseline/vega.tsv`, and this brief. `floor.tsv` and
`better.tsv` are shared with the style tasks, so use small Edit hunks only. Use `VERDICT_PORT=5500`. Check
`df -h /Volumes/Build` before full runs, and delete PNGs after recording scores. Don't commit.

## Vega result, 2026-12-03

The corrected light Vega baseline is **74/100 across 389 demos** (mean 73.85). It has
263 PASS, 15 WARN, 109 FAIL, two BETTER and zero unjudged. The map selects 323 React
examples and 66 Vue fallbacks. The round-two run recaptured all 42 demos on the nine
affected pages. Combining those scores with the other 347 from the full run passes the
389-row baseline comparison. The archived Vue control scored 99/100.

Of the 168 original drops, one recovered its floor after correcting its mapping, 146 have
authored demo differences and 21 have component differences. Three component rows scored
below PASS. Checkout field labels measure 19px in native and 14px in React. The outline
and disabled toggle groups have an 8px gap in React and zero in native.
[Per-demo comparison](../../crates/shadcn/verdict/react/vega-drops.tsv)

The docs migration inventory covers 164 fixtures, including 15 whose scores held and three
whose resting drops come from a component. For example, the native and React command palettes
are both 311px tall, but the native demo fills the 768px frame and React caps it at 384px.
Several React message-scroller examples request 24px of content padding in Vega, changing
line breaks and the final scroll position. The two intentional scroll-position differences
are recorded in `better.tsv`. The 261 unrepresented Radix examples are listed in `react/missing.tsv`.
[Docs migration inventory](../../crates/shadcn/verdict/react/demo-diff.tsv)

### Round-two verification

- **Chart.** Applying the width rule from upstream `radix/chart.mdx` takes the interactive card
  from 48px to 768px and the plot from zero to 720px. Chrome draws all 30 bars. Each of the four
  other chart examples draws 12 bars in a 768px plot. The opened drawer draws 13 bars at 352px.
  Each of the 323 mapped React fixtures rendered a visible root with positive width and height.
  The carousel fixtures measured 320–384px wide, Resizable 384px, Sidebar 768px and Progress 461px.
  The interactive chart still scores zero against the native 449px-wide monthly grouped chart.
  The outer frame measures 768px for every native fixture and every whole-demo reference.
- **Toggle group.** `ToggleGroupDemo.vue` uses React `toggle-group-demo.tsx`, with three enabled
  outline items and 1px borders. The pin has no horizontal, enabled default-variant equivalent.
  `ToggleGroupDefaultDemo.vue` uses the same-named Vue fallback, with three enabled items and 0px
  borders. Its score recovered from 0 to 100. The disabled example uses React
  `toggle-group-disabled.tsx`, with three disabled default items and 0px borders.
- **Images.** The aspect-ratio PNG is fetched locally and verified by SHA-256. Chrome reports
  an intrinsic width of 120px. Blocking that local URL caused `shoot.mjs` to name the failed
  image, exit 1 and write no reference screenshot. Readiness checks both DOM images and the
  detached preloads Radix avatars use.
- **Lyra mappings.** The secondary, destructive and outline selectors each match one labeled
  badge in `badge-variants.tsx`. All eight Marker rows select their corresponding individual
  examples. Progress, PromptInput, ModelSelector and Suggestion use their same-named React
  examples. PinInput uses its Vue fallback. Chrome measured progress at 461px wide, both prompt
  fixtures at 512px, and PinInput at 256px in Lyra. The Suggestion demo copy difference is in
  the migration inventory.

The map, ratchet and browser regression tests exercise duplicate mappings, toggle variants,
chart marks and blocked photos. The active milestone criterion and native gallery module
comments refer to the D185 React and Vue mapping.
