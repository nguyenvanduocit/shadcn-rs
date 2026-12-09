//! Interaction scenarios for the Templates batch.

use crate::support::{has, mount_sized, ok, texts};
use chatcn::gallery::templates;

#[test]
fn observability_app_journey() {
    let mut s = mount_sized(1120, 1040, templates::observability_app::render);
    ok(templates::observability_app::script(&mut s));
    assert!(texts(&s).iter().any(|line| line.contains("Payment retry")));
}

#[test]
fn eval_platform_app_journey() {
    let mut s = mount_sized(1120, 1040, templates::eval_platform_app::render);
    ok(templates::eval_platform_app::script(&mut s));
    assert!(
        texts(&s)
            .iter()
            .any(|line| line.contains("Scorer could not read the baseline"))
    );
}

#[test]
fn knowledge_workspace_app_journey() {
    let mut s = mount_sized(1120, 1040, templates::knowledge_workspace_app::render);
    ok(templates::knowledge_workspace_app::script(&mut s));
    assert!(has(&s, "pdf-viewer"));
    assert!(
        texts(&s)
            .iter()
            .any(|line| line.contains("Sleep supports consolidation"))
    );
}

#[test]
fn video_studio_app_journey() {
    let mut s = mount_sized(1120, 1040, templates::video_studio_app::render);
    ok(templates::video_studio_app::script(&mut s));
    assert!(texts(&s).iter().any(|line| line.contains("A push toward the cape")));
}

#[test]
fn voice_agent_console_journey() {
    let mut s = mount_sized(1120, 1040, templates::voice_agent_console::render);
    ok(templates::voice_agent_console::script(&mut s));
    assert!(texts(&s).iter().any(|line| line.contains("Draft published")));
}

#[test]
fn tts_studio_app_journey() {
    let mut s = mount_sized(1120, 1040, templates::tts_studio_app::render);
    ok(templates::tts_studio_app::script(&mut s));
    assert!(has(&s, "voice-library-results"));
    assert!(texts(&s).iter().any(|line| line.contains("Narrator")));
}

#[test]
fn image_studio_app_journey() {
    let mut s = mount_sized(1120, 1040, templates::image_studio_app::render);
    ok(templates::image_studio_app::script(&mut s));
    assert!(
        texts(&s)
            .iter()
            .any(|line| line.contains("This run needs more credits"))
    );
}

#[test]
fn ai_saas_starter_journey() {
    let mut s = mount_sized(1120, 1040, templates::ai_saas_starter::render);
    ok(templates::ai_saas_starter::script(&mut s));
    assert!(texts(&s).iter().any(|line| line.contains("Enter your sign-in code")));
}

#[test]
fn ai_product_site_journey() {
    let mut s = mount_sized(1120, 920, templates::ai_product_site::render);
    ok(templates::ai_product_site::script(&mut s));
    assert!(
        texts(&s)
            .iter()
            .any(|line| line.contains("Each cited answer links to the related source passage"))
    );
}
