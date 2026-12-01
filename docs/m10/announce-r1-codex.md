# ANNOUNCE round 1 Codex review

**Verdict: FAIL.** Both IMPORTANT findings reproduced through the public pipeline API with `cargo test --locked -p gui --test poc_announce_disposed`. The temporary test file was removed after the run.

## IMPORTANT 1 — A callback can publish speech after disposing its scope

Inside `Pipeline::read`, run `scope.run(|| { scope.dispose(); announce("late", Live::Polite) })`, retain the returned handle, then read `pipeline.access_tree(1.0, "")`. The assertion that no child has the label `late` failed. A component that closes itself during a handler can still leave speech in its former window.

`crates/gui/src/access/announcement.rs:166–170` compares the owner before and after text conversion. When disposal precedes the call, both lookups return `None` because `reactive::owner()` filters dead owners. The call inserts an ownerless entry and skips the release hook at line 200. Preserve the distinction between a genuinely ownerless call and one still executing under a disposed owner. Add the dispose-then-announce sequence to the lifetime generator and check the next published delta.

## IMPORTANT 2 — A same-priority burst reaches the adapter out of order

Initialize an AccessKit consumer with the pipeline’s first update. In one `Pipeline::read`, retain eight polite announcements labelled `message 0` through `message 7`. Apply the next update with a `TreeChangeHandler` that records labels of live nodes in `node_added`. The observed suffixes were **4, 2, 6, 7, 0, 1, 5, 3**. All messages had the same politeness.

`crates/gui/src/access/announcement.rs:232–249` puts all eight additions in one delta and stores their call order in the region’s children. The locked `accesskit_consumer 0.39.2` collects additions in a hash set and iterates it for callbacks (`src/tree.rs:80,225,641`). The locked macOS adapter enqueues live speech in callback order (`accesskit_macos 0.27.2/src/event.rs:228–241`). Preserve order through that delivery boundary and exercise multiple same-priority calls per update in the generator. This repro observes adapter inputs; it does not measure VoiceOver audio.

## Evidence

`cargo test --locked -p gui --lib access` passed all 64 selected tests both plain and with `GUI_COLD_CHECK=1`. The separate app-level Burst 30 idle test also passed.

The existing seeded referee independently models membership, expiry and child order and reads the consumer’s resulting tree. It publishes after each generated operation. The implementation report records that reversing region children failed at seed 0, step 2, and that the initial inert implementation failed to expose speech and regions. Those historical mutations were not rerun during this read-only review.
