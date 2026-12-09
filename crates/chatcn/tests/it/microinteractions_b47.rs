//! Scenario coverage for the second motion batch.
use crate::support::{act, bounds, click, has, mount, press, shows, step};
use chatcn::microinteractions::*;
use gui::prelude::*;
use gui::{Element, NamedKey, Signal};
use std::cell::{Cell, OnceCell};
use std::rc::Rc;

fn seeded(tool: &'static str, content: impl Fn() -> Element + 'static) -> Element {
    let stream = chatcn::ChatcnStream::play(
        chatcn::script()
            .assistant()
            .tool_call(tool)
            .output(chatcn::Json::Null)
            .build(),
    );
    gui::component::show(move || !stream.parts().is_empty(), content).into_element()
}

#[test]
fn erase_wipe_shows_its_state() {
    let s = mount(|| seeded("erase-wipe", || erase_wipe(EraseWipeProps::default())));

    assert!(has(&s, "erase-wipe-clear"));
}

#[test]
fn chip_reorder_shows_its_state() {
    let s = mount(|| {
        seeded("chip-reorder", || {
            chip_reorder(ChipReorderProps::default().chips(vec![
                ChipReorderItem::new("notes", "Notes"),
                ChipReorderItem::new("plan", "Plan"),
            ]))
        })
    });

    assert!(has(&s, "chip-reorder-chip"));
}

#[test]
fn done_bell_shows_its_state() {
    let s = mount(|| seeded("done-bell", || done_bell(DoneBellProps::default().count(3))));

    assert!(shows(&s, "3"));
}

#[test]
fn pull_refresh_responds_to_activation() {
    let mut s = mount(|| {
        seeded("pull-refresh", || {
            pull_refresh(
                PullRefreshProps::default()
                    .on_refresh(|reply| reply.done(None))
                    .content(Some(MicrointeractionContent::new(gui::text("Latest activity")))),
            )
        })
    });
    click(&mut s, "pull-refresh-button");
    assert!(shows(&s, "Up to date"));
}

#[test]
fn swipe_reply_shows_its_state() {
    let s = mount(|| {
        seeded("swipe-reply", || {
            swipe_reply(
                SwipeReplyProps::default()
                    .label("Can you check the schedule?".into())
                    .on_reply(|| {}),
            )
        })
    });

    assert!(shows(&s, "Can you check the schedule?"));
}

#[test]
fn message_delete_shows_its_state() {
    let s = mount(|| {
        seeded("message-delete", || {
            message_delete(MessageDeleteProps::default().deleted(true).on_undo(|| {}))
        })
    });

    assert!(shows(&s, "Message deleted"));
}

#[test]
fn stretch_switch_responds_to_activation() {
    let mut s = mount(|| {
        seeded("stretch-switch", || {
            stretch_switch(StretchSwitchProps::default().label("Search the web".into()))
        })
    });
    click(&mut s, "stretch-switch");

    assert!(has(&s, "stretch-switch"));
}

#[test]
fn rubber_tabs_shows_its_state() {
    let s = mount(|| {
        seeded("rubber-tabs", || {
            rubber_tabs(RubberTabsProps::default().tabs(vec![
                RubberTabsItem::new("summary", "Summary", gui::text("Run overview")),
                RubberTabsItem::new("trace", "Trace", gui::text("Execution trace")),
            ]))
        })
    });

    assert!(shows(&s, "Run overview"));
}

#[test]
fn odometer_pager_shows_its_state() {
    let s = mount(|| {
        seeded("odometer-pager", || {
            odometer_pager(OdometerPagerProps::default().default_page(5).page_count(24))
        })
    });

    assert!(has(&s, "odometer-pager-goto"));
}

#[test]
fn focus_accordion_responds_to_activation() {
    let mut s = mount(|| {
        seeded("focus-accordion", || {
            focus_accordion(FocusAccordionProps::default().items(vec![FocusAccordionItem::new(
                "a",
                "How do retries work?",
                vec!["Retry only after the operation fails.".into()],
            )]))
        })
    });
    click(&mut s, "focus-accordion-question");
    assert!(shows(&s, "Retry only after the operation fails."));
}

#[test]
fn dither_upload_shows_its_state() {
    let s = mount(|| seeded("dither-upload", || dither_upload(DitherUploadProps::default())));

    assert!(has(&s, "dither-upload-pick"));
}

#[test]
fn hold_to_run_shows_its_state() {
    let s = mount(|| {
        seeded("hold-to-run", || {
            hold_to_run(
                HoldToRunProps::default()
                    .command("Refresh the search index".into())
                    .on_confirm(|| {}),
            )
        })
    });

    assert!(shows(&s, "Hold to run"));
}

#[test]
fn slide_to_approve_shows_its_state() {
    let s = mount(|| {
        seeded("slide-to-approve", || {
            slide_to_approve(SlideToApproveProps::default().on_confirm(|| {}))
        })
    });

    assert!(has(&s, "slide-to-approve"));
}

#[test]
fn regenerate_stack_responds_to_activation() {
    let mut s = mount(|| {
        seeded("regenerate-stack", || {
            regenerate_stack(RegenerateStackProps::default().versions(vec![
                RegenerateStackVersion::new("v1", gui::text("First proposal")),
                RegenerateStackVersion::new("v2", gui::text("Second proposal")),
            ]))
        })
    });
    click(&mut s, "regenerate-stack-previous");
    assert!(shows(&s, "First proposal"));
}

#[test]
fn trace_outline_shows_its_state() {
    let s = mount(|| {
        seeded("trace-outline", || {
            trace_outline(
                TraceOutlineProps::default()
                    .label("Index documents".into())
                    .status(RunCheckStatus::Running)
                    .progress(Some(0.62)),
            )
        })
    });

    assert!(shows(&s, "Building · 62%"));
}

#[test]
fn upload_resolve_shows_its_state() {
    let s = mount(|| {
        seeded("upload-resolve", || {
            upload_resolve(
                UploadResolveProps::default()
                    .name("wall-garden.png".into())
                    .progress(0.38),
            )
        })
    });

    assert!(shows(&s, "38%"));
}

#[test]
fn branch_fork_shows_its_state() {
    let s = mount(|| {
        seeded("branch-fork", || {
            branch_fork(
                BranchForkProps::default()
                    .messages(vec![BranchForkMessage::new(
                        "one",
                        "User",
                        "Can we try a shorter version?",
                    )])
                    .fork_at(Some("one".into())),
            )
        })
    });

    assert!(shows(&s, "New branch"));
}

#[test]
fn remember_flight_shows_its_state() {
    let s = mount(|| {
        seeded("remember-flight", || {
            remember_flight(RememberFlightProps::default().count(4))
        })
    });

    assert!(shows(&s, "Memory · 4"));
}

#[test]
fn stop_snap_shows_its_state() {
    let s = mount(|| {
        seeded("stop-snap", || {
            stop_snap(
                StopSnapProps::default()
                    .status(StopSnapStatus::Stopped)
                    .detail(Some("214 tokens".into())),
            )
        })
    });

    assert!(shows(&s, "Stopped · 214 tokens"));
}

#[test]
fn erase_wipe_preserves_edits_made_during_the_animation() {
    let keep = Rc::new(OnceCell::new());
    let field = keep.clone();
    let mut s = mount(move || {
        let edit = gui::TextField::new("Old draft");
        let _ = field.get_or_init(|| edit);
        gui::div().child(shadcn::input().field(edit)).child(erase_wipe(
            EraseWipeProps::default().field(Some(edit)).duration(Some(100)),
        ))
    });
    click(&mut s, "erase-wipe-clear");
    let field = *keep.get().expect("mounted draft");
    act(&mut s, || field.set_text("New draft"));
    step(&mut s, 120);
    assert_eq!(s.read(|| field.text()), "New draft");
}

#[test]
fn chip_reorder_escape_cancels_keyboard_grab() {
    let calls = Rc::new(Cell::new(0));
    let n = calls.clone();
    let mut s = mount(move || {
        chip_reorder(
            ChipReorderProps::default()
                .chips(vec![
                    ChipReorderItem::new("a", "Alpha"),
                    ChipReorderItem::new("b", "Beta"),
                ])
                .on_reorder(move |_| n.set(n.get() + 1)),
        )
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Space);
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::Escape);
    assert_eq!(calls.get(), 0);
}

#[test]
fn swipe_reply_short_drag_cancels_long_drag_replies() {
    let calls = Rc::new(Cell::new(0));
    let n = calls.clone();
    let mut s = mount(move || {
        swipe_reply(
            SwipeReplyProps::default()
                .label("Confirm tomorrow".into())
                .on_reply(move || n.set(n.get() + 1)),
        )
    });
    let b = bounds(&s, "swipe-reply").expect("message");
    let y = b.y + b.height / 2.0;
    s.drag((b.x + 12.0, y), (b.x + 36.0, y));
    s.settle().expect("short swipe");
    assert_eq!(calls.get(), 0);
    s.drag((b.x + 12.0, y), (b.x + 96.0, y));
    s.settle().expect("long swipe");
    assert_eq!(calls.get(), 1);
}

#[test]
fn message_delete_undo_cancels_the_removal_deadline() {
    let slot = Rc::new(OnceCell::new());
    let saved = slot.clone();
    let calls = Rc::new(Cell::new(0));
    let n = calls.clone();
    let mut s = mount(move || {
        let deleted = Signal::new(false);
        let _ = saved.get_or_init(|| deleted);
        let body = MicrointeractionContent::new(gui::text("The original"));
        message_delete(move || {
            let n = n.clone();
            MessageDeleteProps::default()
                .deleted(deleted.get())
                .undo_ms(200)
                .content(Some(body.clone()))
                .on_undo(move || deleted.set(false))
                .on_gone(move || n.set(n.get() + 1))
        })
    });
    let deleted = *slot.get().expect("mounted state");
    act(&mut s, || deleted.set(true));
    step(&mut s, 199);
    click(&mut s, "message-delete-undo");
    step(&mut s, 300);
    assert_eq!(calls.get(), 0);
    assert!(shows(&s, "The original"));
    act(&mut s, || deleted.set(true));
    step(&mut s, 201);
    assert_eq!(calls.get(), 1);
    assert!(!has(&s, "message-delete-notice"));
}

#[test]
fn hold_to_run_tap_and_repeat_cannot_confirm_twice() {
    let calls = Rc::new(Cell::new(0));
    let n = calls.clone();
    let mut s = mount(move || {
        hold_to_run(
            HoldToRunProps::default()
                .hold_ms(135)
                .on_confirm(move || n.set(n.get() + 1)),
        )
    });
    click(&mut s, "hold-to-run");
    step(&mut s, 150);
    assert_eq!(calls.get(), 0);
    press(&mut s, NamedKey::Tab);
    s.hold(NamedKey::Space, 12);
    s.settle().expect("key hold");
    assert_eq!(calls.get(), 1);
    s.hold(NamedKey::Space, 12);
    s.settle().expect("second key hold");
    assert_eq!(calls.get(), 1);
}

#[test]
fn slide_to_approve_end_confirms_once_until_status_changes() {
    let calls = Rc::new(Cell::new(0));
    let n = calls.clone();
    let mut s = mount(move || slide_to_approve(SlideToApproveProps::default().on_confirm(move || n.set(n.get() + 1))));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::End);
    assert_eq!(calls.get(), 1);
    assert!(shows(&s, "Working"));
}

#[test]
fn rubber_tabs_keeps_pressed_arrow_selection() {
    let mut s = mount(|| {
        rubber_tabs(RubberTabsProps::default().tabs(vec![
            RubberTabsItem::new("a", "First", gui::text("First panel")),
            RubberTabsItem::new("b", "Second", gui::text("Second panel")),
        ]))
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    assert!(shows(&s, "Second panel"));
    assert!(!shows(&s, "First panel"));
}

#[test]
fn dither_upload_applies_its_rules_to_drop_and_picker() {
    let rejected = Rc::new(Cell::new(0));
    let n = rejected.clone();
    let channel = Rc::new(OnceCell::new());
    let seen = channel.clone();
    let mut s = mount(move || {
        let drop = chatcn::composer::FileDrop::new();
        let _ = seen.get_or_init(|| drop);
        dither_upload(
            DitherUploadProps::default()
                .channel(Some(DitherUploadChannel(drop)))
                .max_size(Some(40))
                .on_reject(move |files| n.set(n.get() + files.len())),
        )
    });
    let drop = *channel.get().expect("mounted drop target");
    for source in [chatcn::composer::FileSource::Drop, chatcn::composer::FileSource::Picker] {
        act(&mut s, || {
            drop.land(
                vec![chatcn::composer::ComposerFile::new("too-large.png", "image/png", 80)],
                source,
            )
        });
    }
    assert_eq!(rejected.get(), 2);
}

#[test]
fn trace_outline_finished_frame_records_nothing() {
    let mut s = mount(|| trace_outline(TraceOutlineProps::default().status(RunCheckStatus::Done)));
    let _ = s.frame("mounted").expect("initial result");
    step(&mut s, 1000);
    let frame = s.frame("still").expect("finished frame");
    assert_eq!(frame.paint.recorded, 0);
    assert_eq!(frame.bindings, 0);
}

#[test]
fn upload_resolve_prepares_five_steps_and_rejects_invalid_pixels() {
    assert!(upload_resolve_previews(3, 3, &[0; 4]).is_none());
    let (sharp, passes) = upload_resolve_previews(2, 2, &[90; 16]).expect("valid pixels");
    assert_eq!(sharp.size(), (2, 2));
    assert_eq!(passes.len(), 5);
    assert!(passes.iter().all(|image| image.size() == (96, 96)));
}

#[test]
fn pull_refresh_reports_one_request_while_pending() {
    let reply = Rc::new(Cell::new(None));
    let reply_slot = reply.clone();
    let calls = Rc::new(Cell::new(0));
    let writes = calls.clone();
    let mut s = mount(move || {
        pull_refresh(PullRefreshProps::default().on_refresh(move |answer| {
            writes.set(writes.get() + 1);
            reply_slot.set(Some(answer));
        }))
    });
    click(&mut s, "pull-refresh-button");
    click(&mut s, "pull-refresh-button");
    assert!(shows(&s, "Refreshing"));
    assert_eq!(calls.get(), 1);
    let answer = reply.get().expect("pending request");
    act(&mut s, || answer.done(None));
    assert!(shows(&s, "Up to date"));
}
