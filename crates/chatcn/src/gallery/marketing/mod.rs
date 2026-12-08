//! Marketing gallery pages.
use super::Page;

pub mod api_snippet;
pub mod hero_ascii;
pub mod hero_composer;
pub mod hero_dithered;
pub mod hero_live_chat;
pub mod hero_prompt_to_image;
pub mod hero_terminal_agent;
pub mod hero_voice;
pub mod pipeline_diagram;
pub mod sticky_device_story;
pub mod usage_price_calculator;
pub mod use_case_switcher;

/// Registered Marketing demonstrations.
pub const PAGES: &[Page] = &[
    Page::new(
        "sticky-device-story",
        sticky_device_story::render,
        sticky_device_story::script,
    ),
    Page::new("hero-voice", hero_voice::render, hero_voice::script),
    Page::new("hero-composer", hero_composer::render, hero_composer::script),
    Page::new("hero-live-chat", hero_live_chat::render, hero_live_chat::script),
    Page::new(
        "hero-prompt-to-image",
        hero_prompt_to_image::render,
        hero_prompt_to_image::script,
    ),
    Page::new(
        "hero-terminal-agent",
        hero_terminal_agent::render,
        hero_terminal_agent::script,
    ),
    Page::new("hero-ascii", hero_ascii::render, hero_ascii::script),
    Page::new("hero-dithered", hero_dithered::render, hero_dithered::script),
    Page::new(
        "use-case-switcher",
        use_case_switcher::render,
        use_case_switcher::script,
    ),
    Page::new("pipeline-diagram", pipeline_diagram::render, pipeline_diagram::script),
    Page::new("api-snippet", api_snippet::render, api_snippet::script),
    Page::new(
        "usage-price-calculator",
        usage_price_calculator::render,
        usage_price_calculator::script,
    ),
];
