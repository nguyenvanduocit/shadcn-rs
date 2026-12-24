//! A form keeps its edits across dialog openings and reports a successful submit.

use gui::prelude::*;
use gui::{Modifiers, NamedKey, Scenario, ScenarioError, Signal, div};
use shadcn::{dialog, input, toast, toaster};

#[test]
fn an_open_tooltip_tracks_the_scheme_in_place() -> Result<(), ScenarioError> {
    let theme = shadcn::use_theme();
    let mut s = Scenario::measuring(
        || {
            shadcn::tooltip(div().child("Help"), "Details")
                .default_open(true)
                .into_element()
        },
        320,
        240,
        1.0,
    )?;
    s.settle()?;
    let surface = |s: &Scenario| {
        let n = s
            .last()
            .walk()
            .find(|n| n.name == Some("tooltip-content"))
            .expect("open tooltip");
        (n.id, n.look.background)
    };
    let (id, before) = surface(&s);
    s.act("toggle scheme", || theme.update(|t| t.scheme = t.scheme.toggled()));
    s.settle()?;
    let (after_id, after) = surface(&s);
    assert_eq!(after_id, id);
    assert_ne!(after, before);
    assert_eq!(after, Some(theme.color(shadcn::theme::ColorRole::Foreground)));
    Ok(())
}

#[test]
fn reopening_a_dialog_during_its_exit_keeps_the_mounted_form() -> Result<(), ScenarioError> {
    let open = Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            dialog("Edit", |p| {
                p.child(gui::component::once::component(|| input().default_value("Draft")))
            })
            .open(open)
            .into_element()
        },
        640,
        480,
        1.0,
    )?;
    s.play_motion();
    s.settle()?;
    let input_id = |s: &Scenario| s.last().walk().find(|n| n.name == Some("input")).map(|n| n.id);
    let id = input_id(&s);
    assert!(id.is_some());
    s.act("close", || open.set(false));
    s.settle()?;
    s.wait(std::time::Duration::from_millis(50));
    s.settle()?;
    assert!(s.open_layers().is_empty());
    s.act("reopen during exit", || open.set(true));
    s.settle()?;
    assert_eq!(input_id(&s), id);
    assert_eq!(s.open_layers().len(), 1);
    Ok(())
}

#[test]
fn editing_then_submitting_a_dialog_form() -> Result<(), ScenarioError> {
    let name = Signal::new(String::new());
    let open = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(div().focusable().child("Outside"))
                .child(
                    dialog("Profile", |p| {
                        p.close_button(false).child(input().model(name)).child(
                            div()
                                .focusable()
                                .on_click(move |_| {
                                    toast(format!("Saved {}", name.get_untracked()));
                                    open.set(false);
                                })
                                .child("Submit"),
                        )
                    })
                    .open(open)
                    .trigger(div().child("Edit profile")),
                )
                .child(toaster())
                .into_element()
        },
        800,
        600,
        1.0,
    )?;
    s.settle()?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    let outside = s.read(gui::focus::focused);
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    let trigger = s.read(gui::focus::focused);
    assert!(outside.is_some() && trigger.is_some() && outside != trigger);
    s.click_text("Edit profile")?;
    s.settle()?;
    let field = s.read(gui::focus::focused);
    assert!(field.is_some() && field != trigger && field != outside);
    s.type_text("Ada");
    s.settle()?;
    assert_eq!(name.get_untracked(), "Ada");
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    let submit = s.read(gui::focus::focused);
    assert!(submit.is_some() && submit != field && submit != trigger && submit != outside);
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), field);
    s.press(NamedKey::Escape, Modifiers::default());
    s.settle()?;
    assert!(!open.get_untracked());
    assert_eq!(s.read(gui::focus::focused), trigger);
    s.click_text("Edit profile")?;
    s.settle()?;
    s.click_text("Submit")?;
    s.settle()?;
    assert!(!open.get_untracked());
    s.locate("Saved Ada")?;
    Ok(())
}

#[test]
fn updating_a_toast_keeps_focus_on_its_action() -> Result<(), ScenarioError> {
    use shadcn::{Toast, ToastKind};
    let invoked = Signal::new(0_u32);
    let mut s = Scenario::measuring(toaster, 640, 480, 1.0)?;
    s.settle()?;
    let mut id = None;
    s.act("notify", || {
        id = Some(toast(
            Toast::new(ToastKind::Loading, "Working").action("Stop", move |()| invoked.set(1)),
        ))
    });
    s.settle()?;
    let action = |s: &Scenario| s.last().walk().find(|n| n.name == Some("toast-action")).map(|n| n.id);
    let before = action(&s).expect("action mounted");
    let mut text = gui::text::TextSystem::new();
    let action_focused = |s: &mut Scenario, text: &mut gui::text::TextSystem| {
        let focused = s.read(gui::focus::focused);
        let tree = gui::access::tree(s.last(), focused, 1.0, "Notifications", text);
        tree.nodes
            .iter()
            .any(|(id, node)| *id == tree.focus && node.label() == Some("Stop"))
    };
    for _ in 0..4 {
        s.press(NamedKey::Tab, Modifiers::default());
        s.settle()?;
        if action_focused(&mut s, &mut text) {
            break;
        }
    }
    assert!(action_focused(&mut s, &mut text));
    let focus = s.read(gui::focus::focused);
    s.act("complete", || {
        toast::update(
            id.expect("shown"),
            Toast::new(ToastKind::Success, "Saved")
                .class(|style| style.padding(24.0))
                .action("View", move |()| invoked.set(2)),
        )
    });
    s.settle()?;
    s.locate("Saved")?;
    s.locate("View")?;
    assert_eq!(action(&s), Some(before));
    assert_eq!(s.read(gui::focus::focused), focus);
    s.press(NamedKey::Enter, Modifiers::default());
    s.settle()?;
    assert_eq!(invoked.get_untracked(), 2);
    Ok(())
}

#[expect(
    clippy::expect_used,
    reason = "a missing panel or accessibility node fails this scenario"
)]
fn assert_live_modality(
    surface: &'static str,
    make: impl Fn(Signal<bool>) -> gui::Element + Clone + 'static,
) -> Result<(), ScenarioError> {
    let modal = Signal::new(false);
    let mut s = Scenario::measuring(move || make(modal), 640, 480, 1.0)?;
    s.settle()?;
    let id = |s: &Scenario, name| s.last().walk().find(|n| n.name == Some(name)).map(|n| n.id);
    let panel = id(&s, surface).expect("open panel");
    let mut scrim = None;
    let mut text = gui::text::TextSystem::new();
    for enabled in [false, true, false, true] {
        s.act("set policy on open panel", || modal.set(enabled));
        s.settle()?;
        assert_eq!(id(&s, surface), Some(panel));
        assert_eq!(s.open_layers().len(), 1);
        let backdrop = id(&s, "dialog-overlay");
        assert_eq!(backdrop.is_some(), enabled, "visible modal backdrop");
        if let Some(backdrop) = backdrop {
            assert_eq!(*scrim.get_or_insert(backdrop), backdrop, "retained scrim");
        }
        let focus = s.read(gui::focus::focused);
        let tree = gui::access::tree(s.last(), focus, 1.0, "Settings", &mut text);
        let dialog = tree
            .nodes
            .iter()
            .find(|(_, n)| n.role() == accesskit::Role::Dialog)
            .expect("accessible dialog");
        assert_eq!(dialog.1.is_modal(), enabled);
    }
    Ok(())
}

#[test]
fn mounted_styled_dialog_tracks_modality() -> Result<(), ScenarioError> {
    assert_live_modality("dialog-content", |modal| {
        dialog("Settings", |p| p).modal(modal).default_open(true).into_element()
    })
}

#[test]
fn mounted_sheet_tracks_modality() -> Result<(), ScenarioError> {
    assert_live_modality("sheet-content", |modal| {
        shadcn::sheet(shadcn::SheetSide::Right, "Settings", |p| p)
            .modal(move || modal.get())
            .default_open(true)
            .into_element()
    })
}

#[test]
fn mounted_drawer_tracks_modality() -> Result<(), ScenarioError> {
    assert_live_modality("drawer-content", |modal| {
        shadcn::drawer(shadcn::DrawerDirection::Down, "Settings", |p| p)
            .modal(modal)
            .default_open(true)
            .into_element()
    })
}

/// How long the pointer rests before a tooltip opens.
const TOOLTIP_DELAY: std::time::Duration = std::time::Duration::from_millis(500);

/// A pointer crossing a toolbar shows nothing, one resting on a button
/// shows its tooltip half a second later, and the next button's follows at
/// once.
#[test]
fn a_tooltip_waits_for_the_pointer_to_rest() -> Result<(), ScenarioError> {
    let ms = std::time::Duration::from_millis;
    let names = ["Bold", "Italic", "Strike"];
    let mut s = Scenario::measuring(
        move || {
            gui::row(|bar| {
                for (name, tip) in names.into_iter().zip(["Make bold", "Make italic", "Strike out"]) {
                    bar.hug(shadcn::tooltip(div().width(80.0).height(40.0).child(name), tip));
                }
            })
            .into_element()
        },
        640,
        480,
        1.0,
    )?;
    s.settle()?;
    let shown = |s: &Scenario| s.last().walk().any(|n| n.name == Some("tooltip-content"));
    for name in names {
        let (x, y) = s.locate(name)?;
        s.hover(x, y);
        s.wait(ms(200));
        s.settle()?;
        assert!(!shown(&s), "the pointer only crosses {name}");
    }
    s.wait(ms(250));
    s.settle()?;
    assert!(!shown(&s), "450 ms on the last one");
    s.wait(ms(50));
    s.settle()?;
    s.locate("Strike out")?;
    let (x, y) = s.locate("Italic")?;
    s.hover(x, y);
    s.settle()?;
    s.locate("Make italic")?;
    Ok(())
}

/// Focus the keyboard moves shows a tooltip; focus the app or a pointer
/// gives (a menu closing after a click) does not.
#[test]
fn a_tooltip_opens_on_focus_the_keyboard_gave() -> Result<(), ScenarioError> {
    let mut s = Scenario::measuring(
        || {
            let button = |name| div().width(80.0).height(40.0).focusable().child(name);
            div()
                .child(shadcn::tooltip(button("Help"), "Details"))
                .child(button("Outside"))
                .into_element()
        },
        640,
        480,
        1.0,
    )?;
    s.settle()?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    s.locate("Details")?;
    let help = s.read(gui::focus::focused);
    let (x, y) = s.locate("Outside")?;
    s.click(x, y);
    s.settle()?;
    assert!(s.locate("Details").is_err());
    assert_ne!(s.read(gui::focus::focused), help);
    s.act("focus given back", || gui::focus::set_focus(help, false));
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), help);
    assert!(s.locate("Details").is_err(), "focus nobody typed for");
    Ok(())
}

#[test]
fn reenable_after_focus_left_keeps_tooltip_closed() -> Result<(), ScenarioError> {
    let enabled = Signal::new(true);
    let outside = gui::FocusHandle::new();
    let mut s = Scenario::measuring(
        move || {
            gui::div()
                .child(
                    shadcn::tooltip(gui::div().focusable().child("Help"), "Details")
                        .enabled_when(move || enabled.get()),
                )
                .child(gui::div().track_focus(outside).focusable().child("Outside"))
                .into_element()
        },
        640,
        480,
        1.0,
    )?;
    s.settle()?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.settle()?;
    s.locate("Details")?;
    s.act("disable while focused", || enabled.set(false));
    s.settle()?;
    assert!(s.locate("Details").is_err());
    s.act("enable while still focused", || enabled.set(true));
    s.settle()?;
    s.locate("Details")?;
    s.act("disable again", || enabled.set(false));
    s.settle()?;
    s.act("focus outside", || outside.focus());
    s.settle()?;
    assert!(s.read(|| outside.is_focused()));
    s.act("enable", || enabled.set(true));
    s.settle()?;
    assert!(s.locate("Details").is_err(), "tooltip reopened without hover or focus");
    Ok(())
}

#[test]
fn reenable_after_pointer_left_keeps_tooltip_closed() -> Result<(), ScenarioError> {
    let enabled = Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(shadcn::tooltip(div().child("Help"), "Details").enabled_when(move || enabled.get()))
                .into_element()
        },
        640,
        480,
        1.0,
    )?;
    s.settle()?;
    let (x, y) = s.locate("Help")?;
    s.hover(x, y);
    s.wait(TOOLTIP_DELAY);
    s.settle()?;
    s.locate("Details")?;
    s.act("disable while hovered", || enabled.set(false));
    s.settle()?;
    assert!(s.locate("Details").is_err());
    s.act("enable while still hovered", || enabled.set(true));
    s.wait(TOOLTIP_DELAY);
    s.settle()?;
    s.locate("Details")?;
    s.act("disable again", || enabled.set(false));
    s.settle()?;
    s.hover(600.0, 450.0);
    s.settle()?;
    s.act("enable", || enabled.set(true));
    s.settle()?;
    assert!(s.locate("Details").is_err(), "tooltip reopened after pointer left");
    Ok(())
}

#[test]
fn a_mounted_alert_dialog_uses_the_current_dismiss_veto() -> Result<(), ScenarioError> {
    let allow = Signal::new(false);
    let open = Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            shadcn::alert_dialog("Confirm", |p| p.footer(|f| f.cancel("Cancel")))
                .open(open)
                .on_dismiss(move |_| {
                    if allow.get() {
                        gui::Dismiss::Close
                    } else {
                        gui::Dismiss::Veto
                    }
                })
                .into_element()
        },
        640,
        480,
        1.0,
    )?;
    s.settle()?;
    s.press(NamedKey::Escape, Modifiers::default());
    s.settle()?;
    assert!(open.get_untracked());
    assert!(s.last().walk().any(|n| n.name == Some("dialog-overlay")));
    s.act("allow dismissal", || allow.set(true));
    s.press(NamedKey::Escape, Modifiers::default());
    s.settle()?;
    assert!(!open.get_untracked());
    Ok(())
}

/// The last toast dismissed plays its whole exit (200ms): the toaster keeps
/// its stack mounted while a toast leaves, as sonner keeps a deleted toast
/// in its list until it unmounts (D486).
#[test]
fn the_last_toast_dismissed_plays_its_whole_exit() -> Result<(), ScenarioError> {
    use std::time::Duration;
    let mut s = Scenario::measuring(toaster, 640, 480, 1.0)?;
    s.play_motion();
    s.settle()?;
    let mut id = None;
    s.act("notify", || id = Some(toast("Saved")));
    s.settle()?;
    s.wait(Duration::from_millis(600));
    s.settle()?;
    s.locate("Saved")?;
    s.act("dismiss", || toast::dismiss(id.expect("shown")));
    s.settle()?;
    s.wait(Duration::from_millis(190));
    s.settle()?;
    s.locate("Saved")?;
    s.wait(Duration::from_millis(20));
    s.settle()?;
    s.settle()?;
    assert!(s.locate("Saved").is_err(), "the toast outlived its exit");
    Ok(())
}

/// An exit is local to its block (D486): an open tooltip's fade belongs to
/// its own `show`, so it does not hold the branch a key change removes.
#[test]
fn a_branch_with_an_open_tooltip_leaves_in_the_frame_its_key_changes() -> Result<(), ScenarioError> {
    let key = Signal::new(0_u8);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(gui::component::dynamic_view(
                    move || key.get(),
                    |k| {
                        div()
                            .child(if *k == 0 { "OLDROW" } else { "NEWROW" })
                            .child(shadcn::tooltip(div().child("Help"), "tip").default_open(true))
                    },
                ))
                .into_element()
        },
        640,
        480,
        1.0,
    )?;
    s.play_motion();
    s.settle()?;
    s.wait(std::time::Duration::from_millis(500));
    s.settle()?;
    s.locate("tip")?;
    s.act("change the key", || key.set(1));
    s.settle()?;
    s.locate("NEWROW")?;
    assert!(
        s.locate("OLDROW").is_err(),
        "the old branch waited for its tooltip's exit"
    );
    Ok(())
}
