# DOCS-REACT round 1

**Verdict — IMPORTANT findings**

1. **The API Key label fails to focus its input.** `crates/shadcn/examples/docs/pages/input.rs:28` creates the label and password input as independent siblings. The pinned `input-demo.tsx` connects them using matching `htmlFor` and `id`. I mounted the actual native fixture in a 480 × 800 scenario, settled it and called `click_text("API Key")`. Both plain and cold runs returned `Unhandled("click on \"API Key\" reached no handler")`. The page script clicks the placeholder directly, so it misses this interaction.

2. **SidebarDemo hardcodes the capture viewport height.** `crates/shadcn/examples/docs/pages/sidebar.rs:101` assigns the layout exactly 900 px. The pinned `sidebar-demo.tsx:489` mounts a default SidebarProvider, whose wrapper has `min-h-svh`. I loaded the mapped example on port 5360 and read the sidebar wrapper’s bounding rectangle at two viewport sizes. At 1280 × 900 it was 900 px tall. At 1280 × 720 it was 720 px tall. The native fixture requests 900 px in both cases. The verdict shooter’s fixed 900 px viewport hides that 180 px discrepancy.

3. **ButtonSize loses its small-screen layout.** `crates/shadcn/examples/docs/pages/button.rs:149` puts all four size groups in an unconditional row. The mapped `button-size.tsx:7` stacks the groups vertically below the `sm` breakpoint. I mounted the migrated fixture at 480 px wide and read the native text bounds. Extra Small, Small and Large began at (9, 308), (157, 310) and (434, 314) respectively. They occupy the same horizontal band in both plain and cold runs. The desktop score of 100 misses the narrow layout.

4. **Three form libraries differ from the versions used by the pinned React app.** I compared the verdict lockfile with the `apps/v4` dependencies and the resolved importer in `git -C crates/shadcn/verdict/react/.shadcn-ui show HEAD:pnpm-lock.yaml`. The manifest ranges match, but `crates/shadcn/verdict/package-lock.json` resolves Formisch to 0.4.6 at line 466 (upstream 0.4.4), TanStack React Form to 1.33.6 at line 3804 (upstream 1.20.0), and React Hook Form to 7.92.0 at line 8014 (upstream 7.62.0). The runner’s `npm ci` therefore reproduces a different dependency set for the reference forms. Hook Form Resolvers matches at 3.10.0.

I sampled the mapped carousel, separator, sidebar, slider, button, select, checkbox, date-picker and input fixtures. Two seven-demo Vega runs met their floors. CarouselPlugin’s native and reference PNGs each matched byte for byte across runs, and the native scenario advanced to slide 2 after 2.5 seconds. The showcase tests passed plain and cold, all five motion labels matched their pages, and the measured navigate/sort/filter binding counts were 388/406/1197. All six mapping tests passed. The eight SVGs matched the official Tabler v3.55.0 files byte for byte and the bundled notice contained the release’s MIT licence.

## Round 2

**Verdict — PASS.** The independent repros produced the same observations plain and with `GUI_COLD_CHECK=1`.

| Round-one finding | Result | Observed in both modes |
| --- | --- | --- |
| 1. API Key label | FIXED | At 480 × 800, clicking “API Key” set the password editor’s focused flag. Typing `abc` replaced its `sk-...` placeholder. |
| 2. Sidebar height and capture viewport | FIXED | At 1280 px wide, the same mounted sidebar wrapper measured 900 px tall and then 720 px after resize. The native verdict scenario reported a logical viewport of 1280 × 900. |
| 3. ButtonSize breakpoint | FIXED | At 480 px wide, the four label tops were 308, 366, 432 and 502 px. At 639 px all four still stacked. At 640 px all four shared a row, with left edges at 9, 157, 288 and 434 px rounded. |
| 4. Form dependency pins | FIXED | The manifest pins, npm lockfile and installed packages matched the pinned upstream app’s resolved versions for Formisch (0.4.4), TanStack React Form (1.20.0) and React Hook Form (7.62.0). |

A separate Vega capture on port 5360 measured SidebarDemo at 275 × 900 on both backends and passed. All four round-one findings are closed.
