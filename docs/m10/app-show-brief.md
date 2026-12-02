# APP-SHOW: the sample app shows much more of shadcn-rs, in a longer video (the user, 2026-12-02)

The user watched the first demo video, a 75 s walk recorded with
`crates/shadcn/examples/app/record.rs` through `--record`. They asked for a longer video and an app that shows off many
more features. The app is in `crates/shadcn/examples/app/`; round 2 notes are in `docs/m10/app-notes.md`.

**Goal**
- Build a real-looking product app (it stays "Acme" and keeps the sidebar shell) that uses most of the 80 shadcn
  components in `crates/shadcn/src/` and the engine's strengths.
- Record a 3–5 minute scripted video of it with chapter captions.

## Lane

Port lane (D112), cap 2. App code only:
- `crates/shadcn/examples/app/**`;
- `docs/m10/app-notes.md`;
- `docs/m10/app-show-brief.md`;
- the APP-MEASURE registration (`tools/measures.txt` and `docs/m10/measures.tsv`), if you add measure cases.

Do not patch `gui`, `primitives` or `shadcn` src. An author's gap is filed with
`python3 .claude/guard/guard.py issue APP-SHOW POST-RELEASE <class> "<file:line in the app, what you had to write instead>"`.
Ask the orchestrator before touching any other path.

## Do

1. **New pages.** Add them to the sidebar, grouped. Each page is a believable product screen, not a component list.
   Suggested pages; adjust them if a component fits better elsewhere:
   - **Inbox (mail).** Resizable panes (`resizable`). The list has avatars, badges, a `toggle_group` filter, a
     `scroll_area` and keyboard navigation. Tooltips on the icon buttons, a `hover_card` on the sender, `kbd` hints,
     and a reply `textarea`.
   - **Assistant (chat).** `message`/`bubble`, a `message_scroller`, `attachment`, `shimmer`/`spinner` while it
     "thinks". A streamed reply built on `gui::clock` timers, not wall time, so the output is deterministic.
     Highlighted code in `code_block`.
   - **Analytics.** Several chart kinds from `chart`, plus one chart over a very large series (≥1,000,000 points)
     that pans and zooms at display rate, if `chart` supports it. If it does not, file the gap.
   - **Settings.**
     - `accordion`/`collapsible` sections, `toggle`, `number_field`, `native_select`, `tags_input`.
     - Two-factor setup with `input_otp`/`pin_input` and a `stepper`.
     - A `range_calendar`.
     - A danger zone with an `alert_dialog`.
     - Appearance: a **dark/light mode switch** and a theme or style switch through `theme`/`design`. The whole app
       restyles live, which is a strong visual moment for the video.
   - **Onboarding or Gallery.** `carousel` with `aspect_ratio`, `progress`, `skeleton` loading, an `empty` state,
     `alert`, `questionnaire`.
   - **Across the app.** A `menubar` or `navigation_menu` where it fits, `pagination` on a list, `breadcrumb`,
     `sheet`/`drawer` (a notifications drawer, a filter sheet), `popover`, `item`, `separator`, `button_group`,
     `input_group`.

   Keep the existing pages and their tests working.
2. **Scenarios.** Each new page needs a Scenario test for its main flows. The tests pass plain and with
   `GUI_COLD_CHECK=1`. Keep the existing 18 tests.
3. **A longer recording.** Extend `record.rs` into a 3–5 minute walk in chapters, one per page. Show:
   - typing, menus, dialogs and the drawer;
   - the dark-mode and theme switch;
   - scrolling 100,000 rows;
   - the big chart;
   - the chat streaming;
   - the OTP entry.

   Add a caption for each chapter: a title and one line on what it shows, such as "100,000 rows, only visible rows
   mounted". This machine's ffmpeg has no drawtext or libass, so draw the captions with the toolkit itself: a
   record-only overlay in the app (for example a `badge`/`card` layer bound to a caption signal that `record.rs`
   sets), or composite them in `record.rs` from a second offscreen scenario. Show a keystroke badge (`kbd`) when the
   walk presses a shortcut. Pace the walk for a viewer, with ease-in-out pointer moves and pauses on each result.
   Use the pointer, click ring and 1920×1200 output already in `record.rs`. Keep the command in its header working:

   ```
   cargo run --release -p shadcn --example app -- --record \
     | ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1200 -r 30 -i - -c:v libx264 -pix_fmt yuv420p -crf 18 app.mp4
   ```

   Render the video to `target/app-video/app.mp4`. Extract a few stills from it with ffmpeg and look at them. Check
   that no debug overlay shows, the captions are readable, the dark mode looks right, and no page is blank.
4. **Notes.** Add a section "APP-SHOW" to `docs/m10/app-notes.md` with:
   - the pages and the components each one uses;
   - the components not used, and why;
   - the issues you filed;
   - the commands you ran.

## Run

- The app's tests, plain and with `GUI_COLD_CHECK=1`.
- `--smoke`.
- `python3 tools/score.py --measure` exits 0.
- `tools/check.sh`.
- The recording, which must exit 0.

**Disk.** `/Volumes/Build` has about 5 GiB free. Check `df -h /Volumes/Build` before heavy builds. Stop and tell the
orchestrator if free space falls below 3 GiB. Don't keep raw frames on disk; pipe them to ffmpeg. Don't commit.
