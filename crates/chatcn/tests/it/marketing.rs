//! Marketing interactions and playback.
use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
};

use chatcn::marketing::*;
use gui::prelude::*;
use gui::{Element, NamedKey, text};

use crate::support::{act, click, has, mount, mount_sized, press, shows, step, with_role};

/// Whether a field of the last frame holds exactly `text`: a draft is the field's value, not a text run.
fn holds(s: &gui::Scenario, text: &str) -> bool {
    s.last()
        .nodes
        .iter()
        .any(|n| matches!(&n.content, gui::layout::Content::Input { edit, .. } if edit.text.as_ref() == text))
}

#[test]
fn sticky_device_story_step_centers_its_screen() {
    let mut s = mount_sized(980, 640, || {
        sticky_device_story(StickyDeviceStoryProps::default().height(480.0).steps(vec![
            StickyDeviceStep {
                id: "first".to_owned(),
                title: "First".to_owned(),
                description: String::new(),
                screen: Rc::new(|| text("First screen").into_element()),
            },
            StickyDeviceStep {
                id: "second".to_owned(),
                title: "Second".to_owned(),
                description: String::new(),
                screen: Rc::new(|| text("Second screen").into_element()),
            },
        ]))
    });
    assert!(shows(&s, "First screen"));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(shows(&s, "Second screen"));
}

#[test]
fn hero_voice_interrupt_cancels_the_pending_turn() {
    let mut s = mount(|| {
        hero_voice(HeroVoiceProps::default().autoplay(false).script(vec![
            HeroVoiceTurn {
                text: "First line".to_owned(),
                agent: true,
                duration: 200,
                barge_in: Some("Your turn".to_owned()),
            },
            HeroVoiceTurn {
                text: "Next line".to_owned(),
                agent: false,
                duration: 200,
                barge_in: None,
            },
        ]))
    });
    click(&mut s, "hero-voice-orb");
    assert!(shows(&s, "Assistant: First line"));
    click(&mut s, "hero-voice-orb");
    step(&mut s, 700);
    assert!(shows(&s, "Your turn"));
    assert!(!shows(&s, "Caller: Next line"));
}

#[test]
fn hero_voice_unmount_stops_host_speech() {
    let mounted_slot = Rc::new(OnceCell::new());
    let slot = mounted_slot.clone();
    let speaking = Rc::new(Cell::new(false));
    let host = speaking.clone();
    let mut s = mount(move || {
        let mounted = gui::Signal::new(true);
        slot.get_or_init(|| mounted);
        let start = host.clone();
        let props = HeroVoiceProps::default()
            .autoplay(false)
            .sound(true)
            .script(vec![HeroVoiceTurn {
                text: "First line".to_owned(),
                agent: true,
                duration: 5_000,
                barge_in: None,
            }])
            .on_speak(move |_| start.set(true))
            .on_silence(move || host.set(false));
        gui::component::show(move || mounted.get(), move || hero_voice(props.clone()))
    });
    click(&mut s, "hero-voice-sound");
    click(&mut s, "hero-voice-orb");
    step(&mut s, 100);
    assert!(speaking.get());
    assert!(mounted_slot.get().is_some());
    if let Some(mounted) = mounted_slot.get() {
        act(&mut s, || mounted.set(false));
    }
    assert!(!has(&s, "hero-voice-orb"));
    assert!(!speaking.get());
}

#[test]
fn hero_composer_example_submits_the_selected_text() {
    let submitted = Rc::new(Cell::new(false));
    let sink = submitted.clone();
    let mut s = mount(move || {
        hero_composer(
            HeroComposerProps::default()
                .examples(vec!["Find the receipt".to_owned()])
                .on_submit(move |message| sink.set(message.text == "Find the receipt")),
        )
    });
    click(&mut s, "hero-composer-example");
    click(&mut s, "send-button");
    assert!(submitted.get());
}

#[test]
fn hero_live_chat_replay_keeps_one_recorded_prompt() {
    let mut s = mount(|| {
        hero_live_chat(
            HeroLiveChatProps::default().height(230.0).run(
                chatcn::script()
                    .user("Check the hours")
                    .assistant()
                    .text("Open at noon")
                    .build(),
            ),
        )
    });
    step(&mut s, 1500);
    assert!(shows(&s, "Check the hours"));
    click(&mut s, "hero-live-chat-replay");
    step(&mut s, 1500);
    assert!(shows(&s, "Open at noon"));
    assert_eq!(
        crate::support::texts(&s)
            .iter()
            .filter(|text| text.as_str() == "Check the hours")
            .count(),
        1
    );
}

fn picture() -> Option<gui::ImageSource> {
    gui::ImageSource::from_rgba(1, 1, &[90, 115, 134, 255])
}

#[test]
fn hero_prompt_to_image_announces_the_ready_preset() {
    let mut s =
        mount(|| {
            let Some(src) = picture() else {
                return text("Missing picture").into_element();
            };
            hero_prompt_to_image(HeroPromptToImageProps::default().generate_ms(100).presets(vec![
                PromptToImagePreset {
                    id: "first".to_owned(),
                    prompt: "A blue sky".to_owned(),
                    label: None,
                    src,
                    reveal_frames: Vec::new(),
                    alt: "Blue sky".to_owned(),
                    meta: "1 × 1".to_owned(),
                },
            ]))
        });
    assert!(has(&s, "hero-prompt-to-image-plate"));
    step(&mut s, 200);
    assert!(shows(&s, "Image ready: Blue sky · 1 × 1"));
}

#[test]
fn hero_prompt_to_image_hidden_generate_waits_for_visibility() {
    let visible_slot = Rc::new(OnceCell::new());
    let slot = visible_slot.clone();
    let mut s = mount(move || {
        let visible = gui::Signal::new(false);
        slot.get_or_init(|| visible);
        let Some(src) = picture() else {
            return text("Missing picture").into_element();
        };
        hero_prompt_to_image(
            HeroPromptToImageProps::default()
                .visible(visible)
                .generate_ms(100)
                .presets(vec![PromptToImagePreset {
                    id: "first".into(),
                    prompt: "A blue sky".into(),
                    label: None,
                    src,
                    reveal_frames: Vec::new(),
                    alt: "Blue sky".into(),
                    meta: "1 × 1".into(),
                }]),
        )
    });
    click(&mut s, "hero-prompt-to-image-generate");
    step(&mut s, 200);
    assert!(shows(&s, "Choose a prompt to generate an image."));
    assert!(visible_slot.get().is_some());
    if let Some(visible) = visible_slot.get() {
        act(&mut s, || visible.set(true));
    }
    step(&mut s, 200);
    assert!(
        with_role(&mut s, "Image")
            .iter()
            .any(|image| image.label.as_deref() == Some("Blue sky"))
    );
}

#[test]
fn hero_terminal_agent_skip_finishes_once() {
    let done = Rc::new(Cell::new(0));
    let count = done.clone();
    let mut s = mount(move || {
        hero_terminal_agent(
            HeroTerminalAgentProps::default()
                .autoplay(false)
                .height(120.0)
                .session(vec![TerminalAgentBeat {
                    kind: TerminalAgentKind::Fail,
                    text: "Compile".to_owned(),
                    delay: 500,
                }])
                .on_done(move || count.set(count.get() + 1)),
        )
    });
    click(&mut s, "hero-terminal-agent-play");
    click(&mut s, "hero-terminal-agent-play");
    step(&mut s, 700);
    assert!(shows(&s, "Failed · Compile"));
    assert_eq!(done.get(), 1);
}

#[test]
fn hero_ascii_completion_is_reported_once() {
    let reveals = Rc::new(Cell::new(0));
    let count = reveals.clone();
    let mut s = mount(move || {
        hero_ascii(
            HeroAsciiProps::default()
                .src(picture())
                .rows(vec!["##".to_owned()])
                .duration(100)
                .on_revealed(move || count.set(count.get() + 1)),
        )
    });
    step(&mut s, 200);
    step(&mut s, 500);
    assert_eq!(reveals.get(), 1);
}

#[test]
fn hero_dithered_custom_media_keeps_the_caption() {
    let mut s = mount(|| {
        hero_dithered(
            HeroDitheredProps::default()
                .media(Some(Rc::new(|| text("Custom media").into_element())))
                .caption(Some(Rc::new(|| text("A field at dawn").into_element()))),
        )
    });
    press(&mut s, NamedKey::Tab);
    assert!(shows(&s, "Custom media"));
    assert!(shows(&s, "A field at dawn"));
}

#[test]
fn use_case_switcher_removes_the_previous_demo() {
    fn demo(label: &'static str) -> Element {
        text(label).into_element()
    }
    let mut s = mount(|| {
        use_case_switcher(
            UseCaseSwitcherProps::default().interval(100).height(100.0).items(
                [("a", "A", "First demonstration"), ("b", "B", "Second demonstration")]
                    .into_iter()
                    .map(|(id, label, content)| UseCaseItem {
                        id: id.to_owned(),
                        label: label.to_owned(),
                        description: String::new(),
                        icon: None,
                        demo: Rc::new(move || demo(content)),
                    })
                    .collect(),
            ),
        )
    });
    assert!(shows(&s, "First demonstration"));
    for _ in 0..4 {
        step(&mut s, 32);
    }
    assert!(shows(&s, "Second demonstration"));
    assert!(!shows(&s, "First demonstration"));
}

#[test]
fn pipeline_diagram_pause_keeps_the_current_step() {
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    let mut s = mount(move || {
        pipeline_diagram(
            PipelineDiagramProps::default()
                .step_ms(60)
                .travel_ms(60)
                .steps(vec![
                    PipelineStep {
                        id: "in".to_owned(),
                        label: "Input".to_owned(),
                        description: String::new(),
                        icon: None,
                        items: Vec::new(),
                        meta: String::new(),
                    },
                    PipelineStep {
                        id: "out".to_owned(),
                        label: "Output".to_owned(),
                        description: String::new(),
                        icon: None,
                        items: Vec::new(),
                        meta: String::new(),
                    },
                ])
                .on_step_change(move |_| count.set(count.get() + 1)),
        )
    });
    click(&mut s, "pipeline-diagram-pause");
    let paused_count = calls.get();
    step(&mut s, 900);
    assert_eq!(calls.get(), paused_count);
    assert!(shows(&s, "Play"));
}

#[test]
fn api_snippet_stopping_cancels_the_scripted_reply() {
    let mut s = mount(|| {
        api_snippet(
            ApiSnippetProps::default()
                .height(100.0)
                .delay(500)
                .samples(vec![ApiSnippetSample {
                    id: "rust".to_owned(),
                    label: "Rust".to_owned(),
                    language: "rust".to_owned(),
                    code: "client.list()".to_owned(),
                }])
                .response(ApiSnippetResponse {
                    status: 200,
                    body: "Reply body".to_owned(),
                    latency_ms: None,
                    hint: String::new(),
                }),
        )
    });
    click(&mut s, "api-snippet-run");
    step(&mut s, 320);
    assert!(shows(&s, "Waiting for response…"));
    click(&mut s, "api-snippet-run");
    step(&mut s, 800);
    assert!(!shows(&s, "Reply body"));
    assert!(shows(&s, "Run"));
}

#[test]
fn usage_price_calculator_recommends_the_cheapest_covering_plan() {
    let plan = |id: &str, base, limit| PricePlan {
        id: id.to_owned(),
        label: id.to_owned(),
        base,
        included: Usage::new(),
        rates: Default::default(),
        limits: [("images".to_owned(), limit)].into(),
    };
    let mut s = mount(move || {
        usage_price_calculator(
            UsagePriceCalculatorProps::default()
                .meters(vec![UsageMeter {
                    id: "images".to_owned(),
                    label: "Images".to_owned(),
                    unit: "images".to_owned(),
                    min: 0.0,
                    max: 100.0,
                    step: 1.0,
                    default_value: 20.0,
                    log: false,
                    hint: String::new(),
                }])
                .plans(vec![plan("Starter", 5.0, 10.0), plan("Team", 10.0, 100.0)]),
        )
    });
    assert!(shows(&s, "Best fit: Team"));
    assert!(shows(&s, "Over limit: images"));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Home);
    assert!(shows(&s, "Best fit: Starter"));
}

#[test]
fn hero_composer_disabled_binding_retains_the_draft() {
    let enabled = Rc::new(std::cell::OnceCell::new());
    let slot = enabled.clone();
    let calls = Rc::new(Cell::new(0));
    let sent = calls.clone();
    let mut s = mount(move || {
        let disabled = gui::Signal::new(true);
        slot.get_or_init(|| disabled);
        hero_composer(
            HeroComposerProps::default()
                .default_value("Keep this draft".to_owned())
                .disabled(move || disabled.get())
                .on_submit(move |_| sent.set(sent.get() + 1)),
        )
    });
    assert!(holds(&s, "Keep this draft"));
    click(&mut s, "send-button");
    assert_eq!(calls.get(), 0);
    assert!(enabled.get().is_some(), "mounted signal missing");
    let Some(disabled) = enabled.get().copied() else { return };
    crate::support::act(&mut s, || disabled.set(false));
    click(&mut s, "send-button");
    assert_eq!(calls.get(), 1);
    assert!(holds(&s, "Keep this draft"));
}

#[test]
fn api_snippet_ignores_a_stopped_request_then_holds_the_new_loader() {
    type ReplyPort = gui::Port<(u64, ApiSnippetResponse)>;
    let first = Rc::new(Cell::new(None::<(u64, ReplyPort)>));
    let latest = Rc::new(Cell::new(None::<(u64, ReplyPort)>));
    let capture_first = first.clone();
    let capture_latest = latest.clone();
    let mut s = mount(move || {
        let first = capture_first.clone();
        let latest = capture_latest;
        api_snippet(
            ApiSnippetProps::default()
                .height(100.0)
                .samples(vec![ApiSnippetSample {
                    id: "sample".to_owned(),
                    label: "Sample".to_owned(),
                    language: "json".to_owned(),
                    code: "{}".to_owned(),
                }])
                .request(Some(Rc::new(move |_, id, answer| {
                    if first.get().is_none() {
                        first.set(Some((id, answer)));
                    }
                    latest.set(Some((id, answer)));
                }))),
        )
    });
    click(&mut s, "api-snippet-run");
    click(&mut s, "api-snippet-run");
    click(&mut s, "api-snippet-run");
    assert!(first.get().is_some(), "first request missing");
    let Some((old_id, old_port)) = first.get() else { return };
    assert!(latest.get().is_some(), "second request missing");
    let Some((new_id, new_port)) = latest.get() else { return };
    assert_ne!(old_id, new_id);
    step(&mut s, 305);
    crate::support::act(&mut s, || {
        old_port.post((
            old_id,
            ApiSnippetResponse {
                status: 200,
                body: "Stale".to_owned(),
                ..Default::default()
            },
        ));
        new_port.post((
            new_id,
            ApiSnippetResponse {
                status: 429,
                body: "Wait".to_owned(),
                hint: "Try later".to_owned(),
                ..Default::default()
            },
        ));
    });
    step(&mut s, 250);
    assert!(shows(&s, "Waiting for response…"));
    assert!(!shows(&s, "Stale"));
    step(&mut s, 200);
    assert!(shows(&s, "Try later"));
}

#[test]
fn usage_price_calculator_quotes_yearly_overage_after_discount() {
    let plan = PricePlan {
        id: "a".to_owned(),
        label: "A".to_owned(),
        base: 10.0,
        included: [("tokens".to_owned(), 1000.0)].into(),
        rates: [(
            "tokens".to_owned(),
            UsageRate {
                per: 1000.0,
                amount: 2.0,
            },
        )]
        .into(),
        limits: [("tokens".to_owned(), 3000.0)].into(),
    };
    let quote = quote_plan(
        &plan,
        &[("tokens".to_owned(), 2500.0)].into(),
        UsagePricePeriod::Yearly,
        0.25,
    );
    assert!((quote.total - 117.0).abs() < f64::EPSILON);
    assert!(quote.exceeded.is_empty());
    assert_eq!(
        recommend_plan(
            &[plan],
            &[("tokens".to_owned(), 4000.0)].into(),
            UsagePricePeriod::Monthly,
            0.0
        ),
        None
    );
}
