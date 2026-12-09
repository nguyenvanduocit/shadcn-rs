//! Headless scenarios for the third motion batch.
use crate::support::{act, bounds, click, has, mount, press, shows, step};
use chatcn::microinteractions::*;
use gui::prelude::*;
use gui::{Element, NamedKey, Signal};
use std::cell::{Cell, OnceCell};
use std::rc::Rc;

#[test]
fn thread_bump_same_id_keeps_only_the_latest_update() {
    let s = mount(|| {
        response("thread-bump", || {
            thread_bump(ThreadBumpProps::default().threads(vec![
                ThreadBumpThread::new("same", "Previous title"),
                ThreadBumpThread::new("same", "Latest title"),
            ]))
        })
    });
    assert!(shows(&s, "Latest title"));
    assert!(!shows(&s, "Previous title"));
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
fn wave_to_text_shows_its_state() {
    let s = mount(|| {
        response("wave-to-text", || {
            wave_to_text(
                WaveToTextProps::default()
                    .status(WaveToTextStatus::Done)
                    .text("Schedule the next review.".into()),
            )
        })
    });

    assert!(shows(&s, "Schedule the next review."));
}

#[test]
fn agent_toast_shows_its_state() {
    let s = mount(|| {
        response("agent-toast", || {
            agent_toast(
                AgentToastProps::default()
                    .title("Check delivery dates".into())
                    .status(AgentToastStatus::NeedsInput)
                    .question("Use the revised dates?".into()),
            )
        })
    });

    assert!(shows(&s, "Use the revised dates?"));
}

#[test]
fn citation_bloom_shows_its_state() {
    let s = mount(|| {
        response("citation-bloom", || {
            citation_bloom(
                CitationBloomProps::default()
                    .index(2)
                    .source(
                        CitationBloomSource::new("Planning notes", "https://example.org/notes")
                            .quote(Some("The review moved to Friday.".into())),
                    )
                    .open(Some(true)),
            )
        })
    });

    assert!(has(&s, "citation-bloom-chip"));
}

#[test]
fn apply_to_file_shows_its_state() {
    let s = mount(|| {
        response("apply-to-file", || {
            apply_to_file(
                ApplyToFileProps::default()
                    .status(ApplyToFileStatus::Applied)
                    .tab(Some(
                        ApplyToFileTabProps::default()
                            .name("schedule.rs".into())
                            .added(9)
                            .removed(4),
                    ))
                    .on_undo(|| {}),
            )
        })
    });

    assert!(shows(&s, "Applied"));
}

#[test]
fn approve_stamp_shows_its_state() {
    let s = mount(|| {
        response("approve-stamp", || {
            approve_stamp(
                ApproveStampProps::default()
                    .status(ApproveStampStatus::Approved)
                    .note("Reviewed today".into()),
            )
        })
    });

    assert!(shows(&s, "Approved"));
}

#[test]
fn auto_run_timer_shows_its_state() {
    let s = mount(|| {
        response("auto-run-timer", || {
            auto_run_timer(
                AutoRunTimerProps::default()
                    .status(AutoRunTimerStatus::Cancelled)
                    .on_run_now(|| {}),
            )
        })
    });

    assert!(shows(&s, "Cancelled"));
}

#[test]
fn subagent_bud_shows_its_state() {
    let s = mount(|| {
        response("subagent-bud", || {
            subagent_bud(
                SubagentBudProps::default()
                    .parent(SubagentBudAgent::new("lead", "Lead agent", RunCheckStatus::Running))
                    .agents(vec![SubagentBudAgent::new(
                        "search",
                        "Collect references",
                        RunCheckStatus::Queued,
                    )]),
            )
        })
    });

    assert!(shows(&s, "Collect references"));
}

#[test]
fn context_pour_shows_its_state() {
    let s = mount(|| {
        response("context-pour", || {
            context_pour(ContextPourProps::default().used(9_000).limit(8_000))
        })
    });

    assert!(shows(
        &s,
        "Context limit exceeded. Remove an attachment or shorten the draft."
    ));
}

#[test]
fn summarize_squeeze_shows_its_state() {
    let s = mount(|| {
        response("summarize-squeeze", || {
            summarize_squeeze(
                SummarizeSqueezeProps::default()
                    .mode(SummarizeSqueezeMode::Summary)
                    .summary(vec!["The review is scheduled.".into()])
                    .paragraphs(vec!["Original draft.".into()]),
            )
        })
    });

    assert!(shows(&s, "The review is scheduled."));
}

#[test]
fn length_drag_shows_its_state() {
    let s = mount(|| {
        response("length-drag", || {
            length_drag(LengthDragProps::default().sentences(vec![
                LengthDragSentence::new("The meeting is on Thursday.", 1),
                LengthDragSentence::new("Bring the draft.", 2),
            ]))
        })
    });

    assert!(shows(&s, "1 of 2 sentences"));
}

#[test]
fn tone_dial_shows_its_state() {
    let s = mount(|| {
        response("tone-dial", || {
            tone_dial(ToneDialProps::default().variants(vec![
                ToneDialVariant::new("Formal", "The report is ready."),
                ToneDialVariant::new("Casual", "The report is good to go."),
            ]))
        })
    });

    assert!(shows(&s, "Formal"));
}

#[test]
fn source_stack_shows_its_state() {
    let s = mount(|| {
        response("source-stack", || {
            source_stack(
                SourceStackProps::default()
                    .sources(vec![SourceStackItem::new("a", "Report", "Operations")])
                    .searching(true),
            )
        })
    });

    assert!(shows(&s, "Searching · 1 source"));
}

#[test]
fn page_flip_reader_shows_its_state() {
    let s = mount(|| {
        response("page-flip-reader", || {
            page_flip_reader(
                PageFlipReaderProps::default()
                    .pages(vec![
                        PageFlipReaderPage::new("a", "First report", "Dispatch"),
                        PageFlipReaderPage::new("b", "Second report", "Dispatch"),
                    ])
                    .read(1),
            )
        })
    });

    assert!(shows(&s, "Reading Second report · 2 of 2"));
}

#[test]
fn budget_brake_shows_its_state() {
    let s = mount(|| {
        response("budget-brake", || {
            budget_brake(BudgetBrakeProps::default().spent(25.0).budget(25.0))
        })
    });

    assert!(shows(&s, "Paused at the budget"));
}

#[test]
fn task_dock_responds_to_press() {
    let mut s = mount(|| {
        response("task-dock", || {
            task_dock(
                TaskDockProps::default().task(
                    TaskDockTask::default()
                        .title("Render the report".into())
                        .short(Some("Rendering".into()))
                        .progress(0.52),
                ),
            )
        })
    });
    click(&mut s, "task-dock-minimise");

    assert!(has(&s, "task-dock-tab"));
}

#[test]
fn rewind_shows_its_state() {
    let s = mount(|| {
        response("rewind", || {
            rewind(
                RewindProps::default()
                    .messages(vec![
                        RewindMessage::new("start", "User", "First checkpoint").checkpoint(Some("Draft".into())),
                        RewindMessage::new("tail", "Assistant", "Later answer"),
                    ])
                    .rewind_to(Some("start".into())),
            )
        })
    });

    assert!(shows(&s, "First checkpoint"));
}

#[test]
fn barge_in_shows_its_state() {
    let s = mount(|| {
        response("barge-in", || {
            barge_in(BargeInProps::default().speaker(BargeInSpeaker::User).user_level(0.64))
        })
    });

    assert!(shows(&s, "You speaking · Agent is listening"));
}

#[test]
fn credit_spend_shows_its_state() {
    let s = mount(|| {
        response("credit-spend", || {
            credit_spend(CreditSpendProps::default().balance(42).allowance(100))
        })
    });

    assert!(shows(&s, "Credits · 42"));
}

#[test]
fn thread_bump_shows_its_state() {
    let s = mount(|| {
        response("thread-bump", || {
            thread_bump(ThreadBumpProps::default().threads(vec![
                ThreadBumpThread::new("notes", "Planning notes").unread(true),
                ThreadBumpThread::new("budget", "Budget review"),
            ]))
        })
    });

    assert!(shows(&s, "Planning notes"));
}

#[test]
fn agent_toast_reports_only_one_decision_for_a_question() {
    let count = Rc::new(Cell::new(0));
    let approve = count.clone();
    let deny = count.clone();
    let mut s = mount(move || {
        agent_toast(
            AgentToastProps::default()
                .status(AgentToastStatus::NeedsInput)
                .question("Proceed?".into())
                .on_approve(move || approve.set(approve.get() + 1))
                .on_deny(move || deny.set(deny.get() + 1)),
        )
    });
    click(&mut s, "agent-toast-approve");
    click(&mut s, "agent-toast-deny");
    assert_eq!(count.get(), 1);
}

#[test]
fn auto_run_timer_keeps_the_remaining_time_when_hovered() {
    let done = Rc::new(Cell::new(0));
    let calls = done.clone();
    let mut s = mount(move || {
        auto_run_timer(
            AutoRunTimerProps::default()
                .seconds(1)
                .on_run(move || calls.set(calls.get() + 1)),
        )
    });
    step(&mut s, 250);
    let b = bounds(&s, "auto-run-timer").expect("timer row");
    s.hover(b.x + 12.0, b.y + 12.0);
    s.settle().expect("hover pause");
    step(&mut s, 2_000);
    assert_eq!(done.get(), 0);
    s.hover(b.right() + 30.0, b.bottom() + 30.0);
    s.settle().expect("resume");
    step(&mut s, 749);
    assert_eq!(done.get(), 0);
    step(&mut s, 1);
    assert_eq!(done.get(), 1);
}

#[test]
fn auto_run_timer_cancel_cannot_be_overtaken_by_its_old_deadline() {
    let calls = Rc::new(Cell::new(0));
    let out = calls.clone();
    let mut s = mount(move || {
        auto_run_timer(
            AutoRunTimerProps::default()
                .seconds(1)
                .on_run(move || out.set(out.get() + 1)),
        )
    });
    click(&mut s, "auto-run-timer-cancel");
    step(&mut s, 1700);
    assert_eq!(calls.get(), 0);
    assert!(shows(&s, "Cancelled"));
}

#[test]
fn length_drag_adds_ranks_without_reordering_sentences() {
    let mut s = mount(|| {
        length_drag(LengthDragProps::default().sentences(vec![
            LengthDragSentence::new("A detail.", 8),
            LengthDragSentence::new("An essential point.", 1),
            LengthDragSentence::new("A second detail.", 8),
        ]))
    });
    assert!(!shows(&s, "A detail."));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::End);
    assert!(shows(&s, "A detail."));
    assert!(shows(&s, "A second detail."));
    assert!(shows(&s, "3 of 3 sentences"));
}

#[test]
fn tone_dial_keyboard_reaches_the_last_stop() {
    let mut s = mount(|| {
        tone_dial(ToneDialProps::default().variants(vec![
            ToneDialVariant::new("Direct", "The files are ready."),
            ToneDialVariant::new("Relaxed", "All set."),
        ]))
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::End);
    assert!(shows(&s, "Relaxed"));
}

#[test]
fn budget_brake_compares_the_amount_before_rounding_the_meter() {
    let mut s = mount(|| budget_brake(BudgetBrakeProps::default().spent(99.999_999_9).budget(100.0)));
    assert!(!shows(&s, "Paused at the budget"));
    let _ = s.frame("below the cap").expect("stable budget");
}

#[test]
fn task_dock_restores_retained_content() {
    let mut s = mount(|| {
        task_dock(
            TaskDockProps::default()
                .task(TaskDockTask::default().title("Index files".into()))
                .children(Some(MicrointeractionContent::new(gui::text("Task detail")))),
        )
    });
    click(&mut s, "task-dock-minimise");
    assert!(!shows(&s, "Task detail"));
    click(&mut s, "task-dock-tab");
    assert!(shows(&s, "Task detail"));
}

#[test]
fn rewind_ignores_the_deadline_of_a_replaced_request() {
    let retained = Rc::new(OnceCell::new());
    let slot = retained.clone();
    let last = Rc::new(Cell::new(None::<bool>));
    let out = last.clone();
    let mut s = mount(move || {
        let target = Signal::new(None::<String>);
        let _ = slot.get_or_init(|| target);
        rewind(move || {
            let out = out.clone();
            RewindProps::default()
                .messages(vec![
                    RewindMessage::new("a", "User", "First"),
                    RewindMessage::new("b", "User", "Second"),
                    RewindMessage::new("c", "Assistant", "Newest"),
                ])
                .rewind_to(target.get())
                .on_rewound(move |id| out.set(Some(id == "b")))
        })
    });
    let target = *retained.get().expect("mounted target");
    act(&mut s, || target.set(Some("a".into())));
    step(&mut s, 70);
    act(&mut s, || target.set(Some("b".into())));
    step(&mut s, 280);
    assert_eq!(last.get(), Some(true));
    step(&mut s, 400);
    assert_eq!(last.get(), Some(true));
    assert!(!shows(&s, "Newest"));
}

#[test]
fn wave_to_text_completed_frame_does_not_record_paint() {
    let mut s = mount(|| {
        wave_to_text(
            WaveToTextProps::default()
                .status(WaveToTextStatus::Done)
                .text("Settled transcript".into()),
        )
    });
    let _ = s.frame("mounted").expect("transcript");
    step(&mut s, 1200);
    let steady = s.frame("still transcript").expect("steady frame");
    assert_eq!(steady.paint.recorded, 0);
}

#[test]
fn citation_bloom_applies_both_hover_delays() {
    let mut s = mount(|| {
        citation_bloom(
            CitationBloomProps::default().source(CitationBloomSource::new("Reference", "https://example.org/source")),
        )
    });
    let chip = bounds(&s, "citation-bloom-chip").expect("citation chip");
    s.hover(chip.x + chip.width / 2.0, chip.y + chip.height / 2.0);
    s.settle().expect("hover");
    step(&mut s, 119);
    assert!(!has(&s, "citation-bloom-panel"));
    step(&mut s, 1);
    assert!(has(&s, "citation-bloom-panel"));
    s.hover(600.0, 430.0);
    s.settle().expect("left citation");
    step(&mut s, 159);
    assert!(has(&s, "citation-bloom-panel"));
    step(&mut s, 1);
    assert!(!has(&s, "citation-bloom-panel"));
}

#[test]
fn thread_bump_selects_the_moved_thread_by_identity() {
    let data = Rc::new(OnceCell::new());
    let slot = data.clone();
    let selected = Rc::new(Cell::new(None::<bool>));
    let out = selected.clone();
    let mut s = mount(move || {
        let threads = Signal::new(vec![
            ThreadBumpThread::new("plan", "Planning notes"),
            ThreadBumpThread::new("review", "Review sheet"),
        ]);
        let _ = slot.get_or_init(|| threads);
        thread_bump(move || {
            let out = out.clone();
            ThreadBumpProps::default()
                .threads(threads.get())
                .on_select(move |id| out.set(Some(id == "review")))
        })
    });
    let threads = *data.get().expect("mounted thread list");
    act(&mut s, || threads.update(|threads| threads.rotate_left(1)));
    step(&mut s, 600);
    click(&mut s, "thread-bump-row");
    assert_eq!(selected.get(), Some(true));
}
