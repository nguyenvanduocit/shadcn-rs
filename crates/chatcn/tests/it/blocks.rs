use std::{cell::OnceCell, rc::Rc};

use chatcn::blocks::{
    AgentOpsProps, AgentOpsRun, AiPricingBilling, AiPricingModel, AiPricingPlan, AiProductHeroProps, AppBuilderProps,
    AppBuilderVersion, BlockChatActions, ChatbotProps, CodingAgentProps, FaqItem, FaqProps, ResearchAgentProps,
    ResearchView, agent_ops, ai_pricing_quote, ai_product_hero, app_builder, chatbot, coding_agent, faq,
    research_agent,
};
use chatcn::runs::{BackgroundRunData, BackgroundRunStatus};
use chatcn::{ChatcnMessage, ChatcnPart, Role, StreamStatus};
use gui::prelude::*;
use gui::{NamedKey, Signal, div, text_bound};

use crate::support::{act, click, count, has, mount, mount_sized, press, shows, step, text_in, type_text, with_role};

#[test]
fn chatbot_starter_submits_once_while_awaiting_the_runtime() {
    let mut s = mount(|| {
        let sent = Signal::new(0_u32);
        div()
            .width(460.0)
            .height(390.0)
            .child(chatbot(
                ChatbotProps::default()
                    .suggestions(vec![chatcn::conversation::Suggestion::new("Explain the checklist")])
                    .actions(BlockChatActions::default().on_send(move |_| {
                        sent.update(|n| *n += 1);
                        true
                    })),
            ))
            .child(text_bound(move || format!("Sent {}", sent.get())).named("chatbot-test-sent"))
    });
    click(&mut s, "suggestion");
    click(&mut s, "suggestion");
    assert_eq!(text_in(&s, "chatbot-test-sent").as_deref(), Some("Sent 1"));
    assert!(!with_role(&mut s, "Log").is_empty());
}

#[test]
fn ai_product_hero_script_reaches_approval_and_replay_resets_the_metric() {
    let mut s = mount_sized(1000, 680, || ai_product_hero(AiProductHeroProps::default()));
    step(&mut s, 2400);
    assert!(shows(&s, "Needs approval"));
    assert_eq!(text_in(&s, "ai-product-hero-metric").as_deref(), Some("3.8%"));
    click(&mut s, "ai-product-hero-replay");
    assert_eq!(text_in(&s, "ai-product-hero-metric").as_deref(), Some("3.8%"));
}

#[test]
fn ai_pricing_quote_applies_monthly_credits_and_rounds_minor_unit_overage() {
    let plan = AiPricingPlan {
        monthly: 1200,
        yearly: 12000,
        credits: 1000,
        overage_per_1k: Some(155),
        ..Default::default()
    };
    let model = AiPricingModel {
        id: "deep".into(),
        credits_per_run: 3,
        ..Default::default()
    };
    let monthly = ai_pricing_quote(&plan, AiPricingBilling::Monthly, 450, &model);
    let yearly = ai_pricing_quote(&plan, AiPricingBilling::Yearly, 450, &model);
    assert_eq!((monthly.credits, monthly.extra, monthly.total), (1350, 350, Some(1255)));
    assert_eq!(yearly.total, Some(12660));
    let capped = AiPricingPlan {
        overage_per_1k: None,
        ..plan
    };
    assert_eq!(
        ai_pricing_quote(&capped, AiPricingBilling::Monthly, 450, &model).total,
        None
    );
}

#[test]
fn faq_arrows_move_focus_and_single_disclosure_closes_previous_answer() {
    let mut s = mount(|| {
        faq(FaqProps::default().items(vec![
            FaqItem {
                id: "one".into(),
                question: "First question".into(),
                answer: "First answer".into(),
                ..Default::default()
            },
            FaqItem {
                id: "two".into(),
                question: "Second question".into(),
                answer: "Second answer".into(),
                ..Default::default()
            },
        ]))
    });
    click(&mut s, "faq-question");
    assert!(shows(&s, "First answer"));
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Enter);
    assert!(shows(&s, "Second answer"));
    assert_eq!(count(&s, "faq-answer"), 1);
}

#[test]
fn coding_agent_enter_queues_a_request_while_the_active_run_continues() {
    let mut s = mount_sized(1000, 650, || {
        div().height(580.0).child(coding_agent(
            CodingAgentProps::default()
                .status(StreamStatus::Streaming)
                .actions(BlockChatActions::default().on_send(|_| false)),
        ))
    });
    click(&mut s, "prompt-input-editor");
    type_text(&mut s, "Run the docs checks");
    assert!(s.last().walk().any(|node| {
        matches!(&node.content, gui::layout::Content::Input { edit, .. }
            if edit.text.as_ref() == "Run the docs checks")
    }));
    press(&mut s, NamedKey::Enter);
    assert!(shows(&s, "Run the docs checks"));
    assert!(has(&s, "coding-agent-changes"));
}

#[test]
fn research_agent_materializes_the_latest_report_data_part() {
    let mut s = mount_sized(1100, 660, || {
        let report=ChatcnMessage::new("report",Role::Assistant).part(ChatcnPart::Data{
            name:"research-report".into(),id:Some("report-v1".into()),
            data:serde_json::json!({"markdown":"# Switch maintenance\n\nRepairable keyboards.\n\n## Findings\n\n1. Keep spare switches [1].\n2. Test replacements.\n\n| Model | Lifespan |\n| --- | --- |\n| Tactile | 60 million |",
                "sources":[{"url":"https://example.com/switches","title":"Switch guide"}]}),
        });
        div().height(600.0).child(research_agent(
            ResearchAgentProps::default()
                .messages(vec![report])
                .default_view(ResearchView::Report),
        ))
    });
    assert!(has(&s, "research-agent-report"));
    assert!(shows(&s, "Switch maintenance"));
    assert!(shows(&s, "Test replacements."));
    assert!(shows(&s, "60 million"));
    assert!(!with_role(&mut s, "TabList").is_empty());
}

#[test]
fn agent_ops_chooses_the_run_that_needs_input_and_can_open_another() {
    let mut s = mount_sized(1100, 650, || {
        div().height(590.0).child(agent_ops(AgentOpsProps::default().runs(vec![
            AgentOpsRun {
                run: BackgroundRunData::new("done", "Build documentation", BackgroundRunStatus::Done),
                messages: vec![
                    ChatcnMessage::new("done", Role::Assistant).part(ChatcnPart::text("Documentation is ready.")),
                ],
            },
            AgentOpsRun {
                run: BackgroundRunData::new("waiting", "Release candidate", BackgroundRunStatus::NeedsInput),
                messages: vec![
                    ChatcnMessage::new("waiting", Role::Assistant).part(ChatcnPart::text("Review the release notes.")),
                ],
            },
        ])))
    });
    assert!(shows(&s, "Review the release notes."));
    click(&mut s, "run-inbox-row");
    assert!(shows(&s, "Documentation is ready."));
}

#[test]
fn app_builder_publish_tracks_live_version_availability() {
    let slot = Rc::new(OnceCell::new());
    let handle = slot.clone();
    let mut s = mount_sized(1060, 670, move || {
        let model = Signal::new(vec![AppBuilderVersion {
            id: "catalog-v1".into(),
            ..Default::default()
        }]);
        slot.get_or_init(|| model);
        let calls = Signal::new(0_usize);
        div()
            .height(560.0)
            .child(app_builder(
                AppBuilderProps::default()
                    .versions(move || Some(model.get()))
                    .on_publish(move || calls.update(|n| *n += 1)),
            ))
            .child(text_bound(move || format!("Publish requests {}", calls.get())))
    });
    click(&mut s, "app-builder-publish");
    assert!(shows(&s, "Publish requests 1"));
    act(&mut s, || handle.get().expect("mounted").set(Vec::new()));
    assert!(!has(&s, "app-builder-publish"));
}
