//! Composer pages. One `pub mod` and one `PAGES` line per element.

use super::Page;

pub mod attachment;
pub mod drop_zone;
pub mod prompt_input;
pub mod send_button;

// Pickers and meters: `pub mod` lines below this one.
pub mod character_counter;
pub mod context_chips;
pub mod dictation_button;
pub mod mode_switcher;
pub mod model_picker;
pub mod persona_picker;
pub mod reasoning_effort;
pub mod schedule_send;
pub mod token_estimate;

// Rich text and menus: `pub mod` lines below this one.
pub mod inline_chip;
pub mod mention_menu;
pub mod prompt_autocomplete;
pub mod prompt_enhancer;
pub mod rich_prompt_input;
pub mod slash_menu;
pub mod template_composer;

// Composites: `pub mod` lines below this one.
pub mod cli_composer;
pub mod inline_edit_box;
pub mod multimodal_tray;
pub mod pill_composer;
pub mod region_capture;
pub mod search_composer;
pub mod steer_input;
pub mod upload_queue;
pub mod voice_first_composer;

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("prompt-input", prompt_input::render, prompt_input::script),
    Page::new("send-button", send_button::render, send_button::script),
    Page::new("attachment", attachment::render, attachment::script),
    Page::new("drop-zone", drop_zone::render, drop_zone::script),
    // Pickers and meters: `Page::new` lines below this one.
    Page::new("model-picker", model_picker::render, model_picker::script),
    Page::new("reasoning-effort", reasoning_effort::render, reasoning_effort::script),
    Page::new("mode-switcher", mode_switcher::render, mode_switcher::script),
    Page::new("context-chips", context_chips::render, context_chips::script),
    Page::new(
        "character-counter",
        character_counter::render,
        character_counter::script,
    ),
    Page::new("token-estimate", token_estimate::render, token_estimate::script),
    Page::new("dictation-button", dictation_button::render, dictation_button::script),
    Page::new("persona-picker", persona_picker::render, persona_picker::script),
    Page::new("schedule-send", schedule_send::render, schedule_send::script),
    // Rich text and menus: `Page::new` lines below this one.
    Page::new("inline-chip", inline_chip::render, inline_chip::script),
    Page::new("mention-menu", mention_menu::render, mention_menu::script),
    Page::new("slash-menu", slash_menu::render, slash_menu::script),
    Page::new(
        "rich-prompt-input",
        rich_prompt_input::render,
        rich_prompt_input::script,
    ),
    Page::new(
        "prompt-autocomplete",
        prompt_autocomplete::render,
        prompt_autocomplete::script,
    ),
    Page::new(
        "template-composer",
        template_composer::render,
        template_composer::script,
    ),
    Page::new("prompt-enhancer", prompt_enhancer::render, prompt_enhancer::script),
    // Composites: `Page::new` lines below this one.
    Page::new("upload-queue", upload_queue::render, upload_queue::script),
    Page::new("multimodal-tray", multimodal_tray::render, multimodal_tray::script),
    Page::new("region-capture", region_capture::render, region_capture::script),
    Page::new("pill-composer", pill_composer::render, pill_composer::script),
    Page::new("search-composer", search_composer::render, search_composer::script),
    Page::new("steer-input", steer_input::render, steer_input::script),
    Page::new("cli-composer", cli_composer::render, cli_composer::script),
    Page::new(
        "voice-first-composer",
        voice_first_composer::render,
        voice_first_composer::script,
    ),
    Page::new("inline-edit-box", inline_edit_box::render, inline_edit_box::script),
];
