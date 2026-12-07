//! Knowledge elements, as a user meets them: what they see, what the reader hears, what a press does.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]
#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

mod support;

// Each group's tests, in `tests/knowledge/<group>.rs`.
#[path = "knowledge/ingest.rs"]
mod ingest;
#[path = "knowledge/notebook.rs"]
mod notebook;
#[path = "knowledge/search.rs"]
mod search;

/// Every Knowledge gallery page builds and plays its script headless (as `tests/gallery.rs` does for the
/// registered categories), plain and, with `GUI_COLD_CHECK=1`, against a cold rebuild.
#[test]
fn every_knowledge_gallery_page_plays_its_script() {
    for page in chatcn::gallery::knowledge::PAGES {
        let mut s = support::mount_sized(960, 1_200, page.render);
        (page.script)(&mut s).unwrap_or_else(|e| panic!("Knowledge / {}: {e}", page.name));
    }
}
