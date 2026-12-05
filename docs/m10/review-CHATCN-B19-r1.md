# CHATCN-B19 r1 QA (Claude): FAIL, 16 IMPORTANT

Each IMPORTANT finding had a repro that failed plain and with `GUI_COLD_CHECK=1` (the PoC file was deleted). Line numbers
are as of the review.

## IMPORTANT (fix all in r2, each with a test that fails without the fix)

Ingest group
1. chunking_config: reordering `strategies` while mounted panics ("stale snapshot in 'each'", chunking_config.rs:538,
   `handles.get(*k)` read once at setup by index). Arrow targets are by index; the pool has 8 handles, so a 9th strategy
   cannot take focus by arrow. Fix: one FocusHandle made in each row's setup; arrow targets found by strategy.
2. file_library: a drawer opened by the app (`open_id` set to "3") does not take focus; focus stays on the previous row
   and Escape (:888) does not close it. Focus is moved only in the click/Enter handlers (:315-318). Fix: one watch on
   `open` moves focus.
3. chunking_config: a double press on Apply calls `on_apply` twice (:834-843, no in-flight guard). Fix: remember the value
   reported; clear it when `applying`, `applied_value` or the value changes.
4. ingestion_pipeline: Retry all / Cancel all double press reports twice (:611-615, :628-632; no `asked` guard unlike the
   row actions). Fix: guard on a snapshot of the ids and statuses, pruned by the existing watch.
5. file_library: bulk action double press reports twice (`act` :389-397, from :499 and :966). Fix: once per id set.
6. crawl_progress: with `max_depth` below the deepest page, pages deeper than `rings` drop out of the total
   (:431-443, :648-653) and are drawn off canvas (:666-668). 5 pages, 1 fetched, max_depth 1 reads "50% fetched"
   (should be 20%). Fix: total from `pages.len()`, clamp the drawn depth.

Notebook group
7. study_tools: deck position is an index (:378-381, :626-630, :648). Grade a (b shows), remove a from data: the deck
   jumps to c, and `flipped` stays set on the new card. Fix: keep the current card's id.
8. study_tools: a pending quiz pick carries to another question (:388-392, :950-957, :976). Pick on q1, drop q1, Check:
   an unpicked answer is locked on q2. Fix: store the pick as (question id, option).
9. notebook_sources: toggling a row drops a selected source that is still processing (:286 starts from `answering`,
   ready only). selected [a, b(processing)], toggle e -> ["a","e"]. Fix: start from the full model value, change only
   the toggled id.
10. cited_span_pdf / pdf_viewer: an active span set at mount never opens its page (pdf_viewer.rs:563-575 uses `watch`,
    which skips the first value; cited_span_pdf.rs:233 starts at page 1). `default_active_span("bank")` on page 3 shows
    "Page 1 of 3". Fix: seed the starting page from the initial span.
11. pdf_viewer: long documents are not windowed (:764-768 every sheet, :1098 every thumbnail; each block's marks
    Computed reruns on every find keystroke). 300 pages build 300 sheets and 300 thumbnails. Fix: the windowed list for
    both.

Search group
12. hybrid_search_box: a filter keeps filtering after the props drop it (:444-447, :774 rank on `active` without
    intersecting it with the current filters). Decks on, then filters `[Docs]`: 1 row instead of 3 and no button to
    turn Decks off. Fix: intersect with the current filters.
13. hybrid_search_box: results not windowed (:911 plain `each`); 2000 results in 700 px mount >= 200 rows. Same pattern
    (not repro'd, fix too): retrieval_debugger :790, :880; embedding_map neighbour list :946.
14. entity_card: the period read is kept by index though the comment says by label (:490-495). Tab, ArrowRight reads
    "Feb: 12 mentions"; slide the window one month: reads "Mar: 1 mention". Fix: keep it by label.
15. embedding_map: drag-panning unpins the pinned point (:683-692; the drag never calls `claim_press()`, so the release
    is a click on empty space). Fix: claim the press once the drag starts.
16. grounded_text: hovering a sentence with no source does not light the meter (grounding_meter.rs:589-640; only the
    chips react). The doc says hovering either side lights the other. Fix: the marks set `active` too.

## PLAUSIBLE (fix where cheap; otherwise file with `guard.py issue`)

- chunk_inspector: ruler is a plain `each` (:467-546) plus an O(N²) `position` scan per selection; `lay()` (:303-314)
  is quadratic (shared with chunking_config).
- Unwindowed lists (usually short): corpus_manager :457, source_sync_grid :173, notebook_sources :258.
- chunking_config `money()` (:457) always two decimals; use ISO 4217 minor units (guide lesson).
- ingestion_pipeline announcement (:442-457) re-reads all earlier failures per new one.
- pdf_viewer: onAsk, handleRef and Tab into the selection toolbar missing, no gap issue filed; find index `at` (:502)
  kept across query changes.
- study_tools: an Again deck whose cards all leave the data shows a blank panel (:759, :817, :826).
- embedding_map: no Ctrl/Cmd+scroll zoom (gap filed), zoom not at the pointer; points layer rebuilt per pan step (:550).
- hybrid_search_box: rows jump to their new rank (doc: 220 ms slide; gap filed).
- retrieval_debugger: rows placed by `rank-1` before rerank (:901, :992); gaps or repeated ranks overlap.

## NIT (file or fix at will)

corpus_manager aria-controls (gui gap) and hard-coded strings (:578, :920; also source_sync_grid); ingestion_pipeline
NaN progress reaches translate_x; mind_map depth-64 node says open but children are not walked (:96, :109); pdf_viewer
quote marked once per block not per page (:1301, :1308); knowledge_graph O(n²·300) layout reruns on any props change
incl. height (:289); hybrid_search_box controlled weight outside 0..1 reaches on_submit, rows clickable while disabled;
grounding_meter hover on a disabled segment sets active, fades ignore reduced motion; retrieval_debugger reduced motion
read once (:906), `Eq` over f64 scores; embedding_map rank labels for hidden clusters; entity_card has no `locale`.
