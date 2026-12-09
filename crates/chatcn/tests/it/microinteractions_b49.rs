//! Headless scenarios for the fourth microinteraction batch.
use crate::support::{act, bounds, click, has, mount, press, shows, step, texts, with_role};
use chatcn::composer::{ComposerFile, FileDrop, FileSource};
use chatcn::microinteractions::*;
use gui::{Element, IntoElement, NamedKey, Signal};
use std::{
    cell::{Cell, OnceCell},
    collections::BTreeMap,
    rc::Rc,
};

#[test]
fn cart_fly_does_not_deliver_the_same_request_twice_across_a_clear() {
    let incoming = Rc::new(OnceCell::new());
    let reports = Rc::new(Cell::new(0));
    let mut s = mount({
        let incoming = incoming.clone();
        let reports = reports.clone();
        move || {
            let request = Signal::new(None);
            let _ = incoming.set(request);
            response("cart-fly", move || {
                let reports = reports.clone();
                cart_fly(move || {
                    let reports = reports.clone();
                    CartFlyProps::default()
                        .flight(request.get())
                        .on_land(move |_| reports.set(reports.get() + 1))
                })
            })
        }
    });
    let launch = fly_to_cart(
        7,
        gui::Bounds {
            x: 40.0,
            y: 40.0,
            width: 20.0,
            height: 20.0,
        },
        None,
        Some(0),
    );
    let target = incoming.get().expect("request signal");
    act(&mut s, || target.set(Some(launch.clone())));
    act(&mut s, || target.set(None));
    act(&mut s, || target.set(Some(launch)));
    assert_eq!(reports.get(), 1);
}

fn response(tool: &'static str, body: impl Fn() -> Element + 'static) -> Element {
    let stream = chatcn::ChatcnStream::play(
        chatcn::script()
            .assistant()
            .tool_call(tool)
            .output(chatcn::Json::Null)
            .build(),
    );
    gui::component::show(move || !stream.parts().is_empty(), body).into_element()
}

#[test]
fn model_divider_renders_initial_state() {
    let s = mount(|| {
        response("model-divider", || {
            model_divider(
                ModelDividerProps::default()
                    .from("Opus 5.5".into())
                    .to("Haiku 5.5".into())
                    .note("context kept".into()),
            )
        })
    });
    assert!(shows(&s, "context kept"));
}

#[test]
fn thinking_handoff_renders_initial_state() {
    let s = mount(|| {
        response("thinking-handoff", || {
            thinking_handoff(
                ThinkingHandoffProps::default().children(Some(MicrointeractionContent::new(gui::text(
                    "The session read now follows the write.",
                )))),
            )
        })
    });
    assert!(shows(&s, "The session read now follows the write."));
}

#[test]
fn plug_connect_renders_initial_state() {
    let s = mount(|| {
        response("plug-connect", || {
            plug_connect(
                PlugConnectProps::default()
                    .from("Studio".into())
                    .to("Linear MCP".into())
                    .status(PlugConnectStatus::Connected)
                    .detail("14 tools".into()),
            )
        })
    });
    assert!(shows(&s, "Connected · 14 tools"));
}

#[test]
fn agent_wake_renders_initial_state() {
    let s = mount(|| {
        response("agent-wake", || {
            agent_wake(
                AgentWakeProps::default()
                    .name("Morning digest".into())
                    .schedule("Weekdays at 7:00".into())
                    .next_run("Mon 7:00".into()),
            )
        })
    });
    assert!(shows(&s, "Mon 7:00"));
}

#[test]
fn artifact_expand_renders_initial_state() {
    let s = mount(|| {
        response("artifact-expand", || {
            artifact_expand(
                ArtifactExpandProps::default()
                    .title("Pricing section".into())
                    .kind("React component".into())
                    .children(Some(MicrointeractionContent::new(gui::text("Three plans")))),
            )
        })
    });
    assert!(has(&s, "artifact-expand-card"));
}

#[test]
fn redact_sweep_renders_initial_state() {
    let s = mount(|| {
        response("redact-sweep", || {
            redact_sweep(
                RedactSweepProps::default()
                    .parts(vec![
                        RedactSweepPart::Text("Refund for".into()),
                        RedactSweepPart::secret("4417 2210 9981 4417", "card number"),
                    ])
                    .redacted(true),
            )
        })
    });
    assert!(shows(&s, "card number"));
}

#[test]
fn word_swap_renders_initial_state() {
    let s = mount(|| {
        response("word-swap", || {
            word_swap(
                WordSwapProps::default()
                    .text("Ship next week.".into())
                    .suggestion("Ship Tuesday.".into())
                    .state(WordSwapState::Accepted),
            )
        })
    });
    assert!(shows(&s, "Ship Tuesday."));
}

#[test]
fn result_flip_grid_renders_initial_state() {
    let s = mount(|| {
        response("result-flip-grid", || {
            result_flip_grid(
                ResultFlipGridProps::default()
                    .label("Support intents".into())
                    .columns(4)
                    .cases(vec![
                        ResultFlipCase::new("refund", "Refunds", ResultFlipStatus::Pass),
                        ResultFlipCase::new("delivery", "Delivery", ResultFlipStatus::Fail),
                        ResultFlipCase::new("account", "Accounts", ResultFlipStatus::Pending),
                    ]),
            )
        })
    });
    assert!(shows(&s, "1 passed · 1 failed · 1 pending"));
}

#[test]
fn rank_climb_renders_initial_state() {
    let s = mount(|| {
        response("rank-climb", || {
            rank_climb(RankClimbProps::default().unit("%".into()).rows(vec![
                RankClimbRow::new("a", "Atlas", 82.0),
                RankClimbRow::new("b", "Boreal", 84.5),
            ]))
        })
    });
    assert!(shows(&s, "84.5%"));
}

#[test]
fn fan_out_merge_renders_initial_state() {
    let s = mount(|| {
        response("fan-out-merge", || {
            fan_out_merge(
                FanOutMergeProps::default()
                    .title("Search three sources".into())
                    .lanes(vec![
                        FanOutLane::new("docs", "Docs", RunCheckStatus::Done),
                        FanOutLane::new("issues", "Issues", RunCheckStatus::Running),
                        FanOutLane::new("code", "Code", RunCheckStatus::Done),
                    ])
                    .result("Found the cause in auth/refresh.ts".into()),
            )
        })
    });
    assert!(shows(&s, "Waiting for 1 of 3"));
}

#[test]
fn file_to_context_renders_initial_state() {
    let s = mount(|| {
        response("file-to-context", || {
            file_to_context(FileToContextProps::default().files(vec!["src/refresh.ts".into(), "README.md".into()]))
        })
    });
    assert!(shows(&s, "refresh.ts"));
}

#[test]
fn drop_refuse_renders_initial_state() {
    let s = mount(|| {
        response("drop-refuse", || {
            drop_refuse(
                DropRefuseProps::default()
                    .accept(vec![".png".into(), ".pdf".into()])
                    .max_size(Some(20_000_000))
                    .attached(vec![ComposerFile::new("q3-report.pdf", "application/pdf", 2_300_000)]),
            )
        })
    });
    assert!(has(&s, "drop-refuse"));
}

#[test]
fn approve_cascade_renders_initial_state() {
    let s = mount(|| {
        response("approve-cascade", || {
            approve_cascade(
                ApproveCascadeProps::default()
                    .items(vec![
                        ApproveCascadeItem::new("rename", "Rename helper"),
                        ApproveCascadeItem::new("clean", "Delete old file"),
                        ApproveCascadeItem::new("types", "Regenerate types"),
                    ])
                    .default_selected(Some(vec!["rename".into(), "types".into()])),
            )
        })
    });
    assert!(shows(&s, "Approve 2"));
}

#[test]
fn prompt_weight_renders_initial_state() {
    let s = mount(|| {
        response("prompt-weight", || {
            prompt_weight(
                PromptWeightProps::default()
                    .prompt("a misty cliff, soft light".into())
                    .default_weights(BTreeMap::from([(1, 1.4)])),
            )
        })
    });
    assert!(shows(&s, "1.4"));
}

#[test]
fn cell_fill_wave_renders_initial_state() {
    let s = mount(|| {
        response("cell-fill-wave", || {
            cell_fill_wave(
                CellFillWaveProps::default()
                    .columns(vec![
                        CellFillColumn::new("hq", "HQ"),
                        CellFillColumn::new("team", "Team"),
                    ])
                    .rows(vec![CellFillRow::new(
                        "northwind",
                        "Northwind",
                        BTreeMap::from([("hq".into(), Some("Lisbon".into()))]),
                    )]),
            )
        })
    });
    assert!(shows(&s, "1 of 2 cells filled"));
}

#[test]
fn slot_drop_renders_initial_state() {
    let s = mount(|| {
        response("slot-drop", || {
            slot_drop(
                SlotDropProps::default()
                    .events(vec![
                        SlotDropEvent::new("standup", "Standup", 0, 30),
                        SlotDropEvent::new("review", "Design review", 60, 45),
                    ])
                    .arriving(Some("review".into())),
            )
        })
    });
    assert!(shows(&s, "Booked Design review at 10:00"));
}

#[test]
fn route_draw_renders_initial_state() {
    let s = mount(|| {
        response("route-draw", || {
            route_draw(
                RouteDrawProps::default()
                    .stops(vec![
                        RouteStop::new("office", "Office", 12.0, 40.0),
                        RouteStop::new("coffee", "Coffee", 34.0, 22.0),
                        RouteStop::new("airport", "Airport", 79.0, 38.0),
                    ])
                    .planned(true)
                    .eta(24.0)
                    .distance(8.2),
            )
        })
    });
    assert!(shows(&s, "24 min · 8.2 km"));
}

#[test]
fn cart_fly_renders_initial_state() {
    let s = mount(|| response("cart-fly", || cart_fly(CartFlyProps::default().count(2).total(173.0))));
    assert!(shows(&s, "$173.00"));
}

#[test]
fn gen_cancel_renders_initial_state() {
    let s = mount(|| {
        response("gen-cancel", || {
            gen_cancel(
                GenCancelProps::default()
                    .status(GenCancelStatus::Cancelled)
                    .progress(0.45)
                    .prompt("Low morning light in the hills".into()),
            )
        })
    });
    assert!(shows(&s, "Cancelled at 45%"));
}

#[test]
fn artifact_expand_escape_closes_and_restores_keyboard_trigger() {
    let mut s = mount(|| {
        response("artifact-expand", || {
            artifact_expand(
                ArtifactExpandProps::default()
                    .title("Pricing".into())
                    .children(Some(MicrointeractionContent::new(gui::text("Plan details")))),
            )
        })
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "artifact-expand-panel"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "artifact-expand-panel"));
    press(&mut s, NamedKey::Enter);
    assert!(shows(&s, "Plan details"));
}

#[test]
fn redact_sweep_releases_keyboard_peek_and_redacts_accessible_text() {
    let mut s = mount(|| {
        response("redact-sweep", || {
            redact_sweep(
                RedactSweepProps::default()
                    .redacted(true)
                    .parts(vec![RedactSweepPart::secret("redacted test string", "support key")]),
            )
        })
    });
    assert!(!shows(&s, "redacted test string"));
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|node| node.label.as_deref().is_some_and(|x| x.contains("Hidden support key")))
    );
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Space);
    assert!(shows(&s, "redacted test string"));
    s.key_up(NamedKey::Space);
    step(&mut s, 0);
    assert!(!shows(&s, "redacted test string"));
}

#[test]
fn result_flip_grid_counts_live_cases_by_id() {
    let slot = Rc::new(OnceCell::new());
    let mut s = mount({
        let slot = slot.clone();
        move || {
            let state = Signal::new(ResultFlipStatus::Pending);
            let _ = slot.set(state);
            response("result-flip-grid", move || {
                result_flip_grid(move || {
                    ResultFlipGridProps::default().cases(vec![ResultFlipCase::new("case", "Support case", state.get())])
                })
            })
        }
    });
    assert!(shows(&s, "0 passed · 0 failed · 1 pending"));
    act(&mut s, || {
        slot.get().expect("result signal").set(ResultFlipStatus::Fail)
    });
    assert!(shows(&s, "0 passed · 1 failed · 0 pending"));
    assert!(has(&s, "result-flip-grid-tile"));
}

#[test]
fn rank_climb_tracks_movement_for_the_same_identity() {
    let slot = Rc::new(OnceCell::new());
    let mut s = mount({
        let slot = slot.clone();
        move || {
            let score = Signal::new(75.0);
            let _ = slot.set(score);
            response("rank-climb", move || {
                rank_climb(move || {
                    RankClimbProps::default().rows(vec![
                        RankClimbRow::new("a", "Atlas", 80.0),
                        RankClimbRow::new("b", "Boreal", score.get()),
                    ])
                })
            })
        }
    });
    act(&mut s, || slot.get().expect("score signal").set(89.0));
    assert!(shows(&s, "1 places up"));
    assert!(shows(&s, "1 places down"));
    step(&mut s, 1200);
    assert!(shows(&s, "89.0"));
    assert!(!shows(&s, "1 places up"));
}

#[test]
fn fan_out_merge_waits_for_all_lanes_to_finish() {
    let slot = Rc::new(OnceCell::new());
    let mut s = mount({
        let slot = slot.clone();
        move || {
            let phase = Signal::new(RunCheckStatus::Running);
            let _ = slot.set(phase);
            response("fan-out-merge", move || {
                fan_out_merge(move || {
                    FanOutMergeProps::default()
                        .lanes(vec![
                            FanOutLane::new("docs", "Docs", RunCheckStatus::Done),
                            FanOutLane::new("code", "Code", phase.get()),
                        ])
                        .result("Sources joined".into())
                })
            })
        }
    });
    assert!(shows(&s, "Waiting for 1 of 2"));
    act(&mut s, || slot.get().expect("lane signal").set(RunCheckStatus::Done));
    assert!(shows(&s, "Sources joined"));
}

#[test]
fn plug_connect_reports_refusal_and_retries_with_the_live_handler() {
    let calls = Rc::new(Cell::new(0));
    let state = Rc::new(OnceCell::new());
    let mut s = mount({
        let calls = calls.clone();
        let state = state.clone();
        move || {
            let run = Signal::new(false);
            let _ = state.set(run);
            response("plug-connect", move || {
                let calls = calls.clone();
                plug_connect(move || {
                    let calls = calls.clone();
                    let attempt = run.get();
                    PlugConnectProps::default()
                        .status(PlugConnectStatus::Error)
                        .detail("Token expired".into())
                        .on_connect(move || calls.set(if attempt { 2 } else { 1 }))
                })
            })
        }
    });
    assert!(shows(&s, "Connection refused · Token expired"));
    act(&mut s, || state.get().expect("handler signal").set(true));
    click(&mut s, "plug-connect-action");
    assert_eq!(calls.get(), 2);
}

#[test]
fn word_swap_reports_one_decision_and_applies_the_host_result() {
    let slot = Rc::new(OnceCell::new());
    let events = Rc::new(Cell::new(0));
    let mut s = mount({
        let slot = slot.clone();
        let events = events.clone();
        move || {
            let state = Signal::new(WordSwapState::Pending);
            let _ = slot.set(state);
            response("word-swap", move || {
                let events = events.clone();
                word_swap(move || {
                    let events = events.clone();
                    WordSwapProps::default()
                        .text("We might ship Friday.".into())
                        .suggestion("We ship Tuesday.".into())
                        .state(state.get())
                        .on_accept(move || events.set(events.get() + 1))
                        .on_reject(|| {})
                })
            })
        }
    });
    click(&mut s, "word-swap-accept");
    click(&mut s, "word-swap-accept");
    assert_eq!(events.get(), 1);
    act(&mut s, || {
        slot.get().expect("decision signal").set(WordSwapState::Rejected)
    });
    assert!(shows(&s, "We might ship Friday."));
    assert!(!has(&s, "word-swap-diff"));
}

#[test]
fn file_to_context_keyboard_add_and_remove_share_the_same_value() {
    let mut s = mount(|| {
        response("file-to-context", || {
            file_to_context(FileToContextProps::default().files(vec!["src/session.ts".into()]))
        })
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "file-to-context-remove"));
    click(&mut s, "file-to-context-remove");
    assert!(!has(&s, "file-to-context-remove"));
}

#[test]
fn file_to_context_drag_lands_only_inside_the_composer() {
    let mut s = mount(|| {
        response("file-to-context", || {
            file_to_context(FileToContextProps::default().files(vec!["src/session.ts".into()]))
        })
    });
    let from = bounds(&s, "file-to-context-file").expect("file bounds");
    let to = bounds(&s, "file-to-context-composer").expect("composer bounds");
    let source = (from.x + from.width / 2.0, from.y + from.height / 2.0);
    s.drag(source, (4.0, 460.0));
    step(&mut s, 0);
    assert!(!has(&s, "file-to-context-remove"));
    s.drag(source, (to.x + to.width / 2.0, to.y + to.height / 2.0));
    step(&mut s, 360);
    assert!(has(&s, "file-to-context-remove"));
}

#[test]
fn thinking_handoff_freezes_elapsed_and_keeps_steps_reopenable() {
    let slot = Rc::new(OnceCell::new());
    let mut s = mount({
        let slot = slot.clone();
        move || {
            let running = Signal::new(true);
            let _ = slot.set(running);
            let answer = MicrointeractionContent::new(gui::text("The race is fixed."));
            response("thinking-handoff", move || {
                let answer = answer.clone();
                thinking_handoff(move || {
                    ThinkingHandoffProps::default()
                        .thinking(running.get())
                        .thoughts(vec!["Read the session logs".into()])
                        .children(Some(answer.clone()))
                })
            })
        }
    });
    assert!(shows(&s, "Thinking"));
    step(&mut s, 2300);
    act(&mut s, || slot.get().expect("thinking signal").set(false));
    assert!(shows(&s, "The race is fixed."));
    assert!(!shows(&s, "Read the session logs"));
    click(&mut s, "thinking-handoff-steps");
    assert!(shows(&s, "Read the session logs"));
}

#[test]
fn drop_refuse_rejects_invalid_files_and_clears_the_status_after_deadline() {
    let slot = Rc::new(OnceCell::new());
    let mut s = mount({
        let slot = slot.clone();
        move || {
            let drop = FileDrop::new();
            let _ = slot.set(drop);
            let accepted = Signal::new(Vec::new());
            response("drop-refuse", move || {
                drop_refuse(move || {
                    DropRefuseProps::default()
                        .drop(Some(drop))
                        .accept(vec![".pdf".into()])
                        .max_size(Some(200))
                        .attached(accepted.get())
                        .on_files(move |files| accepted.set(files))
                })
            })
        }
    });
    act(&mut s, || {
        slot.get().expect("drop channel").land(
            vec![
                ComposerFile::new("notes.pdf", "application/pdf", 52),
                ComposerFile::new("oversize.pdf", "application/pdf", 210),
                ComposerFile::new("notes.txt", "text/plain", 50),
            ],
            FileSource::Drop,
        )
    });
    assert!(shows(&s, "notes.pdf · 52\u{a0}B"));
    assert!(
        texts(&s)
            .iter()
            .any(|line| line.contains("oversize.pdf: Files must be under"))
    );
    assert!(texts(&s).iter().any(|line| line.contains("notes.txt: Only")));
    step(&mut s, 5100);
    assert!(
        !texts(&s)
            .iter()
            .any(|line| line.contains("oversize.pdf: Files must be under"))
    );
    assert!(shows(&s, "notes.pdf · 52\u{a0}B"));
}

#[test]
fn model_divider_labels_the_switch_in_history_mode() {
    let mut s = mount(|| {
        response("model-divider", || {
            model_divider(
                ModelDividerProps::default()
                    .from("Model A".into())
                    .to("Model B".into())
                    .animate(false),
            )
        })
    });
    assert!(
        with_role(&mut s, "Separator")
            .iter()
            .any(|n| n.label.as_deref() == Some("Switched from Model A to Model B"))
    );
}

#[test]
fn approve_cascade_keyboard_toggle_keeps_skipped_rows_in_the_batch() {
    let mut s = mount(|| {
        response("approve-cascade", || {
            approve_cascade(ApproveCascadeProps::default().items(vec![
                ApproveCascadeItem::new("index", "Update index"),
                ApproveCascadeItem::new("test", "Run the tests"),
            ]))
        })
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Space);
    assert!(shows(&s, "Approve 1"));
    click(&mut s, "approve-cascade-approve");
    step(&mut s, 600);
    assert!(shows(&s, "Skipped"));
    assert!(shows(&s, "1 approved"));
}

#[test]
fn prompt_weight_keyboard_changes_and_resets_only_words() {
    let mut s = mount(|| {
        let weights = Signal::new(BTreeMap::new());
        response("prompt-weight", move || {
            gui::div()
                .child(prompt_weight(move || {
                    PromptWeightProps::default()
                        .prompt("misty, cliff!".into())
                        .weights(Some(weights.get()))
                        .on_weights_change(move |x| weights.set(x))
                }))
                .child(gui::text_bound(move || {
                    weighted_prompt("misty, cliff!", &weights.get())
                }))
                .into_element()
        })
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowUp);
    assert!(shows(&s, "(misty:1.1), cliff!"));
    press(&mut s, NamedKey::Home);
    assert!(shows(&s, "misty, cliff!"));
    assert!(!shows(&s, "(misty:1.1), cliff!"));
    assert_eq!(with_role(&mut s, "Slider").len(), 2);
}

#[test]
fn cell_fill_wave_exposes_headers_and_updates_the_status_in_place() {
    let slot = Rc::new(OnceCell::new());
    let mut s = mount({
        let slot = slot.clone();
        move || {
            let value = Signal::new(false);
            let _ = slot.set(value);
            response("cell-fill-wave", move || {
                cell_fill_wave(move || {
                    CellFillWaveProps::default()
                        .columns(vec![CellFillColumn::new("hq", "HQ")])
                        .rows(vec![CellFillRow::new(
                            "north",
                            "Northwind",
                            BTreeMap::from([("hq".into(), value.get().then(|| "Lisbon".into()))]),
                        )])
                })
            })
        }
    });
    assert!(shows(&s, "0 of 1 cells filled"));
    act(&mut s, || slot.get().expect("cell signal").set(true));
    assert!(shows(&s, "All 1 cells filled"));
    assert!(shows(&s, "Lisbon"));
    assert!(with_role(&mut s, "ColumnHeader").len() >= 2);
}

#[test]
fn slot_drop_reports_a_booking_and_the_existing_events_new_time() {
    let slot = Rc::new(OnceCell::new());
    let mut s = mount({
        let slot = slot.clone();
        move || {
            let active = Signal::new(false);
            let _ = slot.set(active);
            response("slot-drop", move || {
                slot_drop(move || {
                    let mut events = vec![SlotDropEvent::new(
                        "focus",
                        "Focus time",
                        if active.get() { 105 } else { 60 },
                        60,
                    )];
                    if active.get() {
                        events.push(SlotDropEvent::new("review", "Design review", 60, 45));
                    }
                    SlotDropProps::default()
                        .events(events)
                        .arriving(active.get().then(|| "review".into()))
                })
            })
        }
    });
    act(&mut s, || slot.get().expect("events signal").set(true));
    step(&mut s, 750);
    assert!(shows(&s, "Booked Design review at 10:00"));
    assert!(shows(&s, "10:45 to 11:45"));
}

#[test]
fn route_draw_announces_only_after_plan_is_committed() {
    let slot = Rc::new(OnceCell::new());
    let mut s = mount({
        let slot = slot.clone();
        move || {
            let ready = Signal::new(false);
            let _ = slot.set(ready);
            response("route-draw", move || {
                route_draw(move || {
                    RouteDrawProps::default()
                        .planned(ready.get())
                        .stops(vec![
                            RouteStop::new("a", "Office", 13.0, 45.0),
                            RouteStop::new("b", "Airport", 78.0, 19.0),
                        ])
                        .eta(24.0)
                        .distance(8.2)
                })
            })
        }
    });
    assert!(shows(&s, "Planning route"));
    assert!(!shows(&s, "24 min · 8.2 km"));
    act(&mut s, || slot.get().expect("plan signal").set(true));
    step(&mut s, 1520);
    assert!(shows(&s, "24 min · 8.2 km"));
    assert!(shows(&s, "Airport"));
}

#[test]
fn cart_fly_reports_landing_once_then_rolls_the_count() {
    let incoming = Rc::new(OnceCell::new());
    let hits = Rc::new(Cell::new(0));
    let mut s = mount({
        let incoming = incoming.clone();
        let hits = hits.clone();
        move || {
            let request = Signal::new(None);
            let count = Signal::new(0_u32);
            let _ = incoming.set(request);
            response("cart-fly", move || {
                let hits = hits.clone();
                cart_fly(move || {
                    let hits = hits.clone();
                    CartFlyProps::default()
                        .count(count.get())
                        .flight(request.get())
                        .on_land(move |id| {
                            hits.set(id);
                            count.set(1);
                        })
                })
            })
        }
    });
    let launch = fly_to_cart(
        14,
        gui::Bounds {
            x: 100.0,
            y: 90.0,
            width: 20.0,
            height: 20.0,
        },
        None,
        Some(0),
    );
    act(&mut s, || incoming.get().expect("flight signal").set(Some(launch)));
    assert_eq!(hits.get(), 14);
    assert!(shows(&s, "1 in cart"));
}

#[test]
fn gen_cancel_freezes_progress_despite_late_host_updates_and_allows_retry() {
    let slot = Rc::new(OnceCell::new());
    let mut s = mount({
        let slot = slot.clone();
        move || {
            let progress = Signal::new(0.45);
            let state = Signal::new(GenCancelStatus::Generating);
            let _ = slot.set(progress);
            response("gen-cancel", move || {
                gen_cancel(move || {
                    GenCancelProps::default()
                        .status(state.get())
                        .progress(progress.get())
                        .on_cancel(move || state.set(GenCancelStatus::Cancelled))
                        .on_retry(move || {
                            progress.set(0.05);
                            state.set(GenCancelStatus::Generating);
                        })
                })
            })
        }
    });
    click(&mut s, "gen-cancel-action");
    act(&mut s, || slot.get().expect("progress signal").set(0.9));
    assert!(shows(&s, "Cancelled at 45%"));
    click(&mut s, "gen-cancel-action");
    assert!(shows(&s, "Generating, 5%"));
}

#[test]
fn agent_wake_reads_live_activity_and_returns_to_schedule() {
    let slot = Rc::new(OnceCell::new());
    let mut s = mount({
        let slot = slot.clone();
        move || {
            let awake = Signal::new(false);
            let _ = slot.set(awake);
            response("agent-wake", move || {
                agent_wake(move || {
                    AgentWakeProps::default()
                        .name("Morning digest".into())
                        .next_run("Mon 7:00".into())
                        .awake(awake.get())
                        .activity("Reading inbox".into())
                })
            })
        }
    });
    act(&mut s, || slot.get().expect("wake signal").set(true));
    step(&mut s, 2200);
    assert!(shows(&s, "Reading inbox"));
    assert!(shows(&s, "0:02"));
    act(&mut s, || slot.get().expect("wake signal").set(false));
    assert!(shows(&s, "Mon 7:00"));
}

#[test]
fn route_draw_settled_map_has_no_binding_or_paint_work() {
    let planned = Rc::new(OnceCell::new());
    let mut s = mount({
        let planned = planned.clone();
        move || {
            let ready = Signal::new(false);
            let _ = planned.set(ready);
            response("route-draw", move || {
                gui::div()
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                            .named("test-plan-route")
                            .child(gui::text("Plan"))
                            .on_click(move |_| ready.set(true)),
                    )
                    .child(route_draw(move || {
                        RouteDrawProps::default()
                            .stops(vec![
                                RouteStop::new("office", "Office", 8.0, 19.0),
                                RouteStop::new("airport", "Airport", 75.0, 44.0),
                            ])
                            .eta(24.0)
                            .distance(8.2)
                            .planned(ready.get())
                    }))
                    .into_element()
            })
        }
    });
    s.play_motion();
    click(&mut s, "test-plan-route");
    assert!(planned.get().is_some());
    step(&mut s, 1900);
    assert!(shows(&s, "24 min · 8.2 km"));
    let steady = s.frame("still planned").expect("steady route");
    assert!(steady.setups.is_empty());
    assert_eq!(steady.bindings, 0);
    assert!(steady.painted.is_empty());
}
