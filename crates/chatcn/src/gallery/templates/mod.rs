//! B51 template gallery pages.
use crate::gallery::Page;

/// Gallery example for ai product site.
pub mod ai_product_site;
/// Gallery example for ai saas starter.
pub mod ai_saas_starter;
/// Gallery example for eval platform app.
pub mod eval_platform_app;
/// Gallery example for image studio app.
pub mod image_studio_app;
/// Gallery example for knowledge workspace app.
pub mod knowledge_workspace_app;
/// Gallery example for observability app.
pub mod observability_app;
/// Gallery example for tts studio app.
pub mod tts_studio_app;
/// Gallery example for video studio app.
pub mod video_studio_app;
/// Gallery example for voice agent console.
pub mod voice_agent_console;

/// Templates in manifest order.
pub const PAGES: &[Page] = &[
    Page::new(
        "observability-app",
        observability_app::render,
        observability_app::script,
    ),
    Page::new(
        "eval-platform-app",
        eval_platform_app::render,
        eval_platform_app::script,
    ),
    Page::new(
        "knowledge-workspace-app",
        knowledge_workspace_app::render,
        knowledge_workspace_app::script,
    ),
    Page::new("video-studio-app", video_studio_app::render, video_studio_app::script),
    Page::new(
        "voice-agent-console",
        voice_agent_console::render,
        voice_agent_console::script,
    ),
    Page::new("tts-studio-app", tts_studio_app::render, tts_studio_app::script),
    Page::new("image-studio-app", image_studio_app::render, image_studio_app::script),
    Page::new("ai-saas-starter", ai_saas_starter::render, ai_saas_starter::script),
    Page::new("ai-product-site", ai_product_site::render, ai_product_site::script),
];
