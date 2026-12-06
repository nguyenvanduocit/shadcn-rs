//! Evals elements, as a user meets them: what they see, what the reader hears, what a press does.

mod support;

// Each group's tests, in `tests/evals/<group>.rs`.
#[path = "evals/prompts.rs"]
mod prompts;
#[path = "evals/review.rs"]
mod review;
#[path = "evals/scores.rs"]
mod scores;

/// Every Evals gallery page builds and plays its script headless (as `tests/gallery.rs` does for the registered
/// categories), plain and, with `GUI_COLD_CHECK=1`, against a cold rebuild.
#[test]
fn every_evals_gallery_page_plays_its_script() {
    for page in chatcn::gallery::evals::PAGES {
        let mut s = support::mount_sized(960, 1_200, page.render);
        (page.script)(&mut s).unwrap_or_else(|e| panic!("Evals / {}: {e}", page.name));
    }
}
