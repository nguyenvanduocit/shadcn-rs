# APP-SHOW r1 review brief (port lane, one Codex review, IMPORTANT findings only, cap 2)

**Scope.** The engineer's uncommitted APP-SHOW work:
- `crates/shadcn/examples/app/**`;
- `docs/m10/app-notes.md` (section APP-SHOW);
- issues 259 and 260 in `docs/issues.tsv`.

The task is in `docs/m10/app-show-brief.md`. The video is `target/app-video/app.mp4` (3:04). The stills are `target/app-video/app-show-stills.jpg` and `target/app-video/app-show-detail.jpg`.

**Rules**
- Read-only: never edit a file in scope.
- No shell rewrites. No stash, restore, reset, clean, branch, worktree, /tmp or other target dir.
- A PoC goes in a new `crates/shadcn/examples/app/poc_<tag>.rs` and is deleted before you report.
- Narrow tests only.
- Check `df -h /Volumes/Build` before building, and stop if free space is below 3 GiB.

**IMPORTANT findings only.** Each needs a code path and a repro you ran; otherwise mark it PLAUSIBLE. Probe:

1. **The video is a showcase, so a visibly broken screen counts as IMPORTANT.** Extract stills with `ffmpeg -ss <t> -i target/app-video/app.mp4 -frames:v 1 target/app-video/rv-<t>.png`, about one every 5 s, and look at them. The orchestrator saw these in the chapter stills; confirm or rule out each:
   - the Onboarding carousel area shows a large empty panel with only the arrows (light and dark);
   - the Inbox list has only two items and a stray "↑↓" header;
   - the Analytics chart is a single flat grey area.

   Look for blank panels, clipped text, overlapping captions, controls that did not react, and a dark mode that left parts light. Name the time in the video and the app code that causes each one.
2. **Tests.** Does each new page's scenario check its behaviour, and pass plain and with `GUI_COLD_CHECK=1`? Run the app's tests both ways.
3. **Determinism.** Are the record-only overlay (captions and key badges) and the streaming chat deterministic, with no wall time? Does the overlay leak into normal `cargo run` or `--smoke`?
4. **Measures.** Do the APP-MEASURE assertions still lock what they locked (class 28)?
5. **Issues.** Are issues 259 and 260 real gaps, and are any gaps the engineer hit left unfiled?

**Verdict:** PASS or a list of IMPORTANT findings. Write it to `docs/m10/app-show-review-codex.md`. Delete your extracted PNGs.
