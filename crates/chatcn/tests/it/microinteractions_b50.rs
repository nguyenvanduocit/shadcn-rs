//! Headless scenarios for the fifth microinteraction batch.
use crate::support::{act, bounds, click, has, mount, press, shows, step, texts, type_text, with_role};
use chatcn::microinteractions::*;
use gui::{Element, IntoElement, NamedKey, Signal};
use shadcn::CalendarDate;
use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
};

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
fn inbox_sweep_renders_initial_state() {
    let s = mount(|| {
        response("inbox-sweep", || {
            inbox_sweep(InboxSweepProps::default().approved_today(4))
        })
    });
    assert!(shows(&s, "All caught up"));
}

#[test]
fn merge_line_renders_initial_state() {
    let s = mount(|| {
        response("merge-line", || {
            merge_line(MergeLineProps::default().merged(true).branch_commits(vec![
                MergeLineCommit::new("a", "Add a test"),
                MergeLineCommit::new("b", "Fix refresh"),
            ]))
        })
    });
    assert!(shows(&s, "Merged into main, 2 commits"));
}

#[test]
fn define_unfold_renders_initial_state() {
    let s = mount(|| {
        response("define-unfold", || {
            define_unfold(
                DefineUnfoldProps::default()
                    .term("KV cache".into())
                    .open(Some(true))
                    .children(Some(MicrointeractionContent::new(gui::text(
                        "Keys and values from earlier tokens.",
                    )))),
            )
        })
    });
    assert!(shows(&s, "Keys and values from earlier tokens."));
}

#[test]
fn focus_reader_renders_initial_state() {
    let s = mount(|| {
        response("focus-reader", || {
            focus_reader(FocusReaderProps::default().text("First check the session. Then rerun the test.".into()))
        })
    });
    assert!(shows(&s, "Sentence 1 of 2"));
}

#[test]
fn matrix_code_renders_initial_state() {
    let s = mount(|| {
        response("matrix-code", || {
            matrix_code(
                MatrixCodeProps::default().hint(Some(MicrointeractionContent::new(gui::text("Need a new code?")))),
            )
        })
    });
    assert!(has(&s, "matrix-code-input"));
}

#[test]
fn password_decrypt_renders_initial_state() {
    let s = mount(|| {
        response("password-decrypt", || {
            password_decrypt(PasswordDecryptProps::default().default_value("sample!VeryLong7".into()))
        })
    });
    assert!(shows(&s, "Strong"));
}

#[test]
fn dust_delete_renders_initial_state() {
    let s = mount(|| {
        response("dust-delete", || {
            dust_delete(
                DustDeleteProps::default()
                    .items(vec![DustDeleteItem::new("brief", "brief.pdf")])
                    .on_delete(|_| {}),
            )
        })
    });
    assert!(shows(&s, "brief.pdf"));
}

#[test]
fn card_flip_form_renders_initial_state() {
    let s = mount(|| {
        response("card-flip-form", || {
            card_flip_form(CardFlipFormProps::default().submit_label("Pay $20.00".into()))
        })
    });
    assert!(has(&s, "card-flip-submit"));
}

#[test]
fn pixel_like_renders_initial_state() {
    let s = mount(|| response("pixel-like", || pixel_like(PixelLikeProps::default().count(1285))));
    assert!(shows(&s, "1285"));
}

#[test]
fn hold_delete_renders_initial_state() {
    let s = mount(|| {
        response("hold-delete", || {
            hold_delete(HoldDeleteProps::default().on_confirm(|| {}))
        })
    });
    assert!(shows(&s, "Hold to delete"));
}

#[test]
fn wave_volume_renders_initial_state() {
    let s = mount(|| {
        response("wave-volume", || {
            wave_volume(WaveVolumeProps::default().default_value(0.45).playing(false))
        })
    });
    assert!(shows(&s, "45%"));
}

#[test]
fn presence_fan_renders_initial_state() {
    let s = mount(|| {
        response("presence-fan", || {
            presence_fan(
                PresenceFanProps::default()
                    .people(vec![
                        PresenceFanPerson::new("a", "Ari Lane", "AL"),
                        PresenceFanPerson::new("b", "Bo Ren", "BR"),
                    ])
                    .shown(1),
            )
        })
    });
    assert!(shows(&s, "+1"));
}

#[test]
fn coupon_pricing_renders_initial_state() {
    let s = mount(|| {
        response("coupon-pricing", || {
            coupon_pricing(CouponPricingProps::default().price(CouponPrice {
                monthly: 42,
                yearly: 35,
            }))
        })
    });
    assert!(shows(&s, "$42"));
}

#[test]
fn tick_countdown_renders_initial_state() {
    let s = mount(|| {
        response("tick-countdown", || {
            tick_countdown(TickCountdownProps::default().seconds(Some(299)))
        })
    });
    assert!(shows(&s, "04:59"));
}

#[test]
fn ink_range_renders_initial_state() {
    let s = mount(|| {
        response("ink-range", || {
            ink_range(
                InkRangeProps::default()
                    .month(CalendarDate::new(2026, 11, 1))
                    .min_day(14),
            )
        })
    });
    assert!(shows(&s, "November 2026"));
}

#[test]
fn ink_checklist_renders_initial_state() {
    let s = mount(|| {
        response("ink-checklist", || {
            ink_checklist(InkChecklistProps::default().items(vec![InkChecklistItem::new("test", "Run tests")]))
        })
    });
    assert!(shows(&s, "0 of 1 done"));
}

#[test]
fn feedback_face_renders_initial_state() {
    let s = mount(|| {
        response("feedback-face", || {
            feedback_face(FeedbackFaceProps::default().default_value(3))
        })
    });
    assert!(shows(&s, "Good"));
}

#[test]
fn acting_tab_bar_renders_initial_state() {
    let s = mount(|| {
        response("acting-tab-bar", || {
            acting_tab_bar(ActingTabBarProps::default().inbox_badge(true))
        })
    });
    assert!(has(&s, "acting-tab-list"));
}

#[test]
fn pendulum_bell_renders_initial_state() {
    let s = mount(|| response("pendulum-bell", || pendulum_bell(PendulumBellProps::default().count(3))));
    assert!(shows(&s, "3"));
}

#[test]
fn inbox_sweep_removes_one_request_and_reports_it_once() {
    let received = Rc::new(Cell::new(0));
    let mut s = mount({
        let received = received.clone();
        move || {
            response("inbox-sweep", move || {
                let received = received.clone();
                inbox_sweep(
                    InboxSweepProps::default()
                        .items(vec![InboxSweepItem::new("approve", "Approve deployment")])
                        .on_approve(move |id| {
                            assert_eq!(id, "approve");
                            received.set(received.get() + 1);
                        }),
                )
            })
        }
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 600);
    assert!(shows(&s, "All caught up"));
    assert_eq!(received.get(), 1);
    assert!(!has(&s, "inbox-sweep-approve"));
}

#[test]
fn merge_line_reveals_the_merge_commit_and_keeps_history() {
    let mut s = mount(|| {
        let merged = Signal::new(false);
        response("merge-line", move || {
            merge_line(move || {
                MergeLineProps::default()
                    .merged(merged.get())
                    .branch("agent/fix".into())
                    .branch_commits(vec![MergeLineCommit::new("a", "Fix startup")])
                    .main_commits(vec![MergeLineCommit::new("b", "Release 2.4")])
                    .on_merge(move || merged.set(true))
            })
        })
    });
    click(&mut s, "merge-line-merge");
    assert!(has(&s, "merge-line-commit"));
    assert!(shows(&s, "Merged into main, 1 commits"));
    assert!(shows(&s, "Release 2.4"));
}

#[test]
fn define_unfold_focus_opens_and_escape_dismisses_the_definition() {
    let mut s = mount(|| {
        response("define-unfold", || {
            define_unfold(
                DefineUnfoldProps::default()
                    .term("Word".into())
                    .children(Some(MicrointeractionContent::new(gui::text("Definition")))),
            )
        })
    });
    assert!(!has(&s, "define-unfold-note"));
    press(&mut s, NamedKey::Tab);
    assert!(shows(&s, "Definition"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "define-unfold-note"));
}

#[test]
fn focus_reader_keys_move_current_sentence_without_replacing_text() {
    let mut s = mount(|| {
        response("focus-reader", || {
            focus_reader(FocusReaderProps::default().text("Read this first. Then check the result.".into()))
        })
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowDown);
    assert!(shows(&s, "Sentence 2 of 2"));
    press(&mut s, NamedKey::ArrowLeft);
    assert!(shows(&s, "Sentence 1 of 2"));
    assert!(shows(&s, "Then check the result."));
}

#[test]
fn dust_delete_undo_cancels_expiry_and_later_delete_commits_once() {
    let deleted = Rc::new(Cell::new(0));
    let mut s = mount({
        let deleted = deleted.clone();
        move || {
            response("dust-delete", move || {
                let deleted = deleted.clone();
                dust_delete(
                    DustDeleteProps::default()
                        .undo_ms(150)
                        .items(vec![DustDeleteItem::new("a", "guide.pdf")])
                        .on_delete(move |_| deleted.set(deleted.get() + 1)),
                )
            })
        }
    });
    click(&mut s, "dust-delete-delete");
    assert!(!has(&s, "dust-delete-row"));
    assert!(shows(&s, "Moved guide.pdf to Trash"));
    click(&mut s, "dust-delete-undo");
    step(&mut s, 1600);
    assert!(shows(&s, "guide.pdf"));
    assert_eq!(deleted.get(), 0);
    click(&mut s, "dust-delete-delete");
    step(&mut s, 1600);
    assert_eq!(deleted.get(), 1);
    assert!(!has(&s, "dust-delete-undo"));
}

#[test]
fn matrix_code_rejects_incomplete_input_then_verifies_and_resets() {
    let calls = Rc::new(Cell::new(0));
    let mut s = mount({
        let calls = calls.clone();
        move || {
            response("matrix-code", move || {
                let calls = calls.clone();
                matrix_code(MatrixCodeProps::default().length(4).verify(move |request| {
                    calls.set(calls.get() + 1);
                    let valid = request.code() == "2468";
                    request.finish(valid);
                }))
            })
        }
    });
    click(&mut s, "matrix-code-input");
    type_text(&mut s, "2x4");
    assert_eq!(calls.get(), 0);
    type_text(&mut s, "68");
    assert!(shows(&s, "Verified"));
    assert_eq!(calls.get(), 1);
    press(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "Verified"));
}

#[test]
fn matrix_code_ignores_an_answer_for_an_edited_attempt() {
    let first = Rc::new(OnceCell::new());
    let mut s = mount({
        let first = first.clone();
        move || {
            response("matrix-code", move || {
                let first = first.clone();
                matrix_code(MatrixCodeProps::default().length(2).verify(move |req| {
                    let _ = first.set(req);
                }))
            })
        }
    });
    click(&mut s, "matrix-code-input");
    type_text(&mut s, "12");
    assert!(shows(&s, "Checking code"));
    press(&mut s, NamedKey::Backspace);
    act(&mut s, || first.get().expect("first code request").clone().finish(true));
    assert!(!shows(&s, "Verified"));
}

#[test]
fn password_decrypt_uses_a_real_protected_field_until_toggled() {
    let mut s = mount(|| {
        response("password-decrypt", || {
            password_decrypt(PasswordDecryptProps::default().default_value("Example!Secret9".into()))
        })
    });
    let field_text = |scenario: &gui::Scenario| {
        scenario.last().walk().find_map(|node| match &node.content {
            gui::layout::Content::Input { edit, .. } if node.name == Some("password-decrypt-input") => {
                Some(edit.text.clone())
            }
            _ => None,
        }).expect("password field")
    };
    assert_ne!(field_text(&s).as_ref(), "Example!Secret9");
    click(&mut s, "password-decrypt-toggle");
    assert!(shows(&s, "Hide"));
    assert_eq!(field_text(&s).as_ref(), "Example!Secret9");
    click(&mut s, "password-decrypt-toggle");
    assert!(shows(&s, "Show"));
    assert_ne!(field_text(&s).as_ref(), "Example!Secret9");
}

#[test]
fn pixel_like_activates_the_live_owner_and_tracks_count_changes() {
    let mut s = mount(|| {
        let liked = Signal::new(false);
        response("pixel-like", move || {
            pixel_like(move || {
                PixelLikeProps::default()
                    .liked(Some(liked.get()))
                    .count(if liked.get() { 8 } else { 7 })
                    .on_liked_change(move |next| liked.set(next))
            })
        })
    });
    click(&mut s, "pixel-like");
    assert!(shows(&s, "8"));
    click(&mut s, "pixel-like");
    assert!(shows(&s, "7"));
}

#[test]
fn hold_delete_rejects_a_tap_and_confirms_a_full_keyboard_hold_once() {
    let events = Rc::new(Cell::new(0));
    let mut s = mount({
        let events = events.clone();
        move || {
            response("hold-delete", move || {
                let events = events.clone();
                hold_delete(
                    HoldDeleteProps::default()
                        .hold_ms(220)
                        .on_confirm(move || events.set(events.get() + 1)),
                )
            })
        }
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Space);
    s.key_up(NamedKey::Space);
    step(&mut s, 240);
    assert_eq!(events.get(), 0);
    s.hold(NamedKey::Space, 24);
    step(&mut s, 240);
    assert_eq!(events.get(), 1);
    assert!(shows(&s, "Deleted"));
}

#[test]
fn card_flip_form_only_submits_complete_local_payment_fields() {
    let submitted = Rc::new(Cell::new(false));
    let mut s = mount({
        let submitted = submitted.clone();
        move || {
            response("card-flip-form", move || {
                let submitted = submitted.clone();
                card_flip_form(CardFlipFormProps::default().on_submit(move |value| {
                    submitted.set(value.number == "4242424242424242" && value.expiry == "08/29" && value.cvc == "317");
                }))
            })
        }
    });
    click(&mut s, "card-flip-submit");
    assert!(!submitted.get());
    click(&mut s, "card-flip-number");
    type_text(&mut s, "4242 4242 4242 4242");
    click(&mut s, "card-flip-expiry");
    type_text(&mut s, "0829");
    click(&mut s, "card-flip-cvc");
    type_text(&mut s, "317");
    click(&mut s, "card-flip-submit");
    assert!(submitted.get());
}

#[test]
fn presence_fan_exposes_names_beyond_the_collapsed_stack() {
    let mut s = mount(|| {
        response("presence-fan", || {
            presence_fan(PresenceFanProps::default().shown(1).people(vec![
                PresenceFanPerson::new("ari", "Ari Lane", "AL"),
                PresenceFanPerson::new("bo", "Bo Ren", "BR"),
            ]))
        })
    });
    assert!(
        with_role(&mut s, "Group")
            .iter()
            .any(|x| x.label.as_deref().is_some_and(|s| s.contains("Bo Ren")))
    );
    press(&mut s, NamedKey::Tab);
    assert!(has(&s, "presence-fan-open"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "presence-fan-open"));
}

#[test]
fn wave_volume_keyboard_clamps_to_silent_and_full() {
    let mut s = mount(|| response("wave-volume", || wave_volume(WaveVolumeProps::default().playing(false))));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::End);
    assert!(shows(&s, "100%"));
    press(&mut s, NamedKey::ArrowLeft);
    assert!(shows(&s, "98%"));
    press(&mut s, NamedKey::Home);
    assert!(shows(&s, "0%"));
}

#[test]
fn coupon_pricing_selects_billing_and_reuses_the_ticket() {
    let mut s = mount(|| {
        response("coupon-pricing", || {
            coupon_pricing(
                CouponPricingProps::default()
                    .price(CouponPrice {
                        monthly: 42,
                        yearly: 35,
                    })
                    .coupon(Some(CouponOffer {
                        title: "2 months free".into(),
                        detail: None,
                    }))
                    .billed(CouponBilled {
                        monthly: "Billed monthly".into(),
                        yearly: "Billed yearly".into(),
                    }),
            )
        })
    });
    click(&mut s, "coupon-pricing-yearly");
    step(&mut s, 1040);
    assert!(shows(&s, "$35"));
    assert!(shows(&s, "Billed yearly"));
    assert!(has(&s, "coupon-pricing-ticket"));
    click(&mut s, "coupon-pricing-monthly");
    step(&mut s, 1040);
    assert!(shows(&s, "$42"));
}

#[test]
fn tick_countdown_wall_deadline_fires_once_at_zero() {
    let done = Rc::new(Cell::new(0));
    let mut s = mount({
        let done = done.clone();
        move || {
            response("tick-countdown", move || {
                let done = done.clone();
                let now = gui::clock::wall_time()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default();
                let end = u64::try_from(now.as_millis()).unwrap_or(0).saturating_add(1500);
                tick_countdown(
                    TickCountdownProps::default()
                        .ends_at(Some(end))
                        .on_done(move || done.set(done.get() + 1)),
                )
            })
        }
    });
    assert!(shows(&s, "00:02"));
    step(&mut s, 1600);
    assert!(shows(&s, "00:00"));
    step(&mut s, 2500);
    assert_eq!(done.get(), 1);
}

#[test]
fn ink_range_keyboard_picks_two_enabled_days() {
    let picked = Rc::new(Cell::new(InkRangeValue::default()));
    let mut s = mount({
        let picked = picked.clone();
        move || {
            response("ink-range", move || {
                let picked = picked.clone();
                ink_range(
                    InkRangeProps::default()
                        .month(CalendarDate::new(2026, 11, 1))
                        .min_day(14)
                        .on_value_change(move |value| picked.set(value)),
                )
            })
        }
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(picked.get().start, Some(14));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(picked.get(), InkRangeValue::between(14, 15));
}

#[test]
fn ink_checklist_updates_the_done_group_and_count() {
    let mut s = mount(|| {
        response("ink-checklist", || {
            ink_checklist(InkChecklistProps::default().items(vec![
                InkChecklistItem::new("a", "Write tests"),
                InkChecklistItem::new("b", "Run tests"),
            ]))
        })
    });
    click(&mut s, "ink-checklist-step");
    assert!(shows(&s, "1 of 2 done"));
    click(&mut s, "ink-checklist-step");
    assert!(shows(&s, "0 of 2 done"));
}

#[test]
fn feedback_face_keyboard_sets_rating_and_submits_once() {
    let received = Rc::new(Cell::new(None));
    let mut s = mount({
        let received = received.clone();
        move || {
            response("feedback-face", move || {
                let received = received.clone();
                feedback_face(FeedbackFaceProps::default().on_submit(move |value| received.set(Some(value))))
            })
        }
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    assert!(shows(&s, "Good"));
    click(&mut s, "feedback-face-send");
    assert_eq!(received.get(), Some(3));
    assert!(shows(&s, "Thanks for telling us"));
}

#[test]
fn acting_tab_bar_arrow_navigation_wraps_and_reports_the_real_tab() {
    let selected = Rc::new(Cell::new(ActingTab::Home));
    let mut s = mount({
        let selected = selected.clone();
        move || {
            response("acting-tab-bar", move || {
                let selected = selected.clone();
                acting_tab_bar(
                    ActingTabBarProps::default()
                        .inbox_badge(true)
                        .on_value_change(move |tab| selected.set(tab)),
                )
            })
        }
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowLeft);
    assert_eq!(selected.get(), ActingTab::Profile);
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(selected.get(), ActingTab::Home);
    assert!(
        with_role(&mut s, "Tab")
            .iter()
            .any(|node| node.label.as_deref() == Some("Inbox, unread"))
    );
}

#[test]
fn pendulum_bell_follows_late_count_and_reports_expanded() {
    let slot = Rc::new(OnceCell::new());
    let mut s = mount({
        let slot = slot.clone();
        move || {
            let count = Signal::new(1_u32);
            let open = Signal::new(false);
            let _ = slot.set(count);
            response("pendulum-bell", move || {
                pendulum_bell(move || {
                    PendulumBellProps::default()
                        .count(count.get())
                        .open(open.get())
                        .on_click(move || open.update(|v| *v = !*v))
                })
            })
        }
    });
    act(&mut s, || slot.get().expect("count signal").set(3));
    step(&mut s, 1250);
    assert!(shows(&s, "3"));
    click(&mut s, "pendulum-bell");
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|node| node.expanded == Some(true))
    );
}

#[test]
fn ink_range_drag_can_cross_a_week_boundary() {
    let picked = Rc::new(Cell::new(InkRangeValue::default()));
    let mut s = mount({
        let picked = picked.clone();
        move || {
            response("ink-range", move || {
                let picked = picked.clone();
                ink_range(
                    InkRangeProps::default()
                        .month(CalendarDate::new(2026, 11, 1))
                        .on_value_change(move |value| picked.set(value)),
                )
            })
        }
    });
    let grid = bounds(&s, "ink-range-grid").expect("calendar grid");
    let from = (grid.x + grid.width * 5.5 / 7.0, grid.y + 19.0);
    let to = (grid.x + grid.width * 1.5 / 7.0, grid.y + 57.0);
    s.drag(from, to);
    step(&mut s, 240);
    assert_eq!(picked.get(), InkRangeValue::between(6, 9));
}
