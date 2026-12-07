//! Every gallery page builds and plays its script headless, under the themes the gallery shell installs; with
//! `GUI_COLD_CHECK=1` every frame of it also equals a cold rebuild.

use crate::support;

#[test]
fn every_gallery_page_plays_its_script() {
    for (category, page) in chatcn::gallery::pages() {
        let mut s = support::mount_sized(960, 1_200, page.render);
        (page.script)(&mut s).unwrap_or_else(|e| panic!("{category} / {}: {e}", page.name));
    }
}
