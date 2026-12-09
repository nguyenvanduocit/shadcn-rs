//! First microinteraction gallery pages.

use super::Page;

/// Gallery example for attach bloom.
pub mod attach_bloom;
/// Gallery example for auto title.
pub mod auto_title;
/// Gallery example for cooldown ring.
pub mod cooldown_ring;
/// Gallery example for copy flight.
pub mod copy_flight;
/// Gallery example for effort dial.
pub mod effort_dial;
/// Gallery example for kbd press.
pub mod kbd_press;
/// Gallery example for lock grant.
pub mod lock_grant;
/// Gallery example for model coin.
pub mod model_coin;
/// Gallery example for number scrub.
pub mod number_scrub;
/// Gallery example for pin drop.
pub mod pin_drop;
/// Gallery example for reconnect strip.
pub mod reconnect_strip;
/// Gallery example for retry spin.
pub mod retry_spin;
/// Gallery example for run check.
pub mod run_check;
/// Gallery example for seed dice.
pub mod seed_dice;
/// Gallery example for send morph.
pub mod send_morph;
/// Gallery example for share fold.
pub mod share_fold;
/// Gallery example for suggestion fly.
pub mod suggestion_fly;
/// Gallery example for thumbs pour.
pub mod thumbs_pour;
/// Gallery example for tool toggle.
pub mod tool_toggle;

/// Microinteraction pages in batch order.
pub const PAGES: &[Page] = &[
    Page::new("run-check", run_check::render, run_check::script),
    Page::new("copy-flight", copy_flight::render, copy_flight::script),
    Page::new("effort-dial", effort_dial::render, effort_dial::script),
    Page::new("tool-toggle", tool_toggle::render, tool_toggle::script),
    Page::new("thumbs-pour", thumbs_pour::render, thumbs_pour::script),
    Page::new("send-morph", send_morph::render, send_morph::script),
    Page::new("suggestion-fly", suggestion_fly::render, suggestion_fly::script),
    Page::new("attach-bloom", attach_bloom::render, attach_bloom::script),
    Page::new("model-coin", model_coin::render, model_coin::script),
    Page::new("kbd-press", kbd_press::render, kbd_press::script),
    Page::new("retry-spin", retry_spin::render, retry_spin::script),
    Page::new("cooldown-ring", cooldown_ring::render, cooldown_ring::script),
    Page::new("reconnect-strip", reconnect_strip::render, reconnect_strip::script),
    Page::new("number-scrub", number_scrub::render, number_scrub::script),
    Page::new("seed-dice", seed_dice::render, seed_dice::script),
    Page::new("share-fold", share_fold::render, share_fold::script),
    Page::new("lock-grant", lock_grant::render, lock_grant::script),
    Page::new("pin-drop", pin_drop::render, pin_drop::script),
    Page::new("auto-title", auto_title::render, auto_title::script),
];
