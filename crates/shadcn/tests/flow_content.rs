//! A streaming reply follows the tail until the reader scrolls away.

use gui::prelude::*;
use gui::{Scenario, Signal, text_bound};
use shadcn::{
    BubbleProps, MessageProps, MessageScrollerDirection, MessageScrollerProps, bubble, message, message_scroller,
    message_scroller_provider,
};

#[test]
fn reader_keeps_position_while_reply_grows_then_returns_to_tail() -> Result<(), gui::ScenarioError> {
    let reply = Signal::new("hello".to_owned());
    let mut scene = Scenario::measuring(
        move || {
            message_scroller_provider(
                MessageScrollerProps {
                    auto_scroll: true,
                    ..Default::default()
                },
                move |state| {
                    let list = state.viewport(
                        (0..50).map(|i| i.to_string()).collect::<Vec<_>>(),
                        |id: &String| (id.as_str(), false),
                        move |i, id| {
                            let props = BubbleProps::default();
                            let body = if i.index_untracked() == 49 {
                                text_bound(move || reply.get())
                            } else {
                                text_bound(move || id.get())
                            };
                            message(MessageProps::default(), |root| root.child(bubble(props, body)))
                        },
                    );
                    message_scroller()
                        .child(list)
                        .child(state.button(MessageScrollerDirection::End))
                },
            )
            .into_element()
        },
        320,
        300,
        1.0,
    )?;
    scene.settle()?;
    let return_button_disabled = |s: &mut Scenario| {
        let focus = s.read(gui::focus::focused);
        let tree = gui::access::tree(s.last(), focus, 1.0, "Conversation", &mut gui::text::TextSystem::new());
        tree.nodes
            .iter()
            .find(|(_, n)| n.role() == accesskit::Role::Button)
            .map(|(_, n)| n.is_disabled())
    };
    assert_eq!(return_button_disabled(&mut scene), Some(true));
    let y = |s: &Scenario, text: &str| {
        s.last().nodes.iter().find_map(|node| match &node.content {
            gui::layout::Content::Text { content, .. } if content.as_ref() == text => {
                Some(node.bounds(gui::inspect::OUTSIDE).y)
            }
            _ => None,
        })
    };
    assert!(y(&scene, "hello").is_some_and(|y| (0.0..300.0).contains(&y)));
    scene.hover(100.0, 100.0);
    scene.wheel(-200.0);
    scene.settle()?;
    assert_eq!(return_button_disabled(&mut scene), Some(false));
    let (id, before) = (0..49)
        .map(|i| i.to_string())
        .find_map(|id| y(&scene, &id).filter(|y| (0.0..240.0).contains(y)).map(|y| (id, y)))
        .expect("visible earlier message");
    scene.act("stream a long reply", || reply.set("a new token ".repeat(40)));
    scene.settle()?;
    assert_eq!(y(&scene, &id), Some(before));
    let button = scene
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some("message-scroller-button"))
        .expect("return to end")
        .bounds(gui::inspect::OUTSIDE);
    scene.click(button.x + button.width / 2.0, button.y + button.height / 2.0);
    scene.settle()?;
    assert!(y(&scene, &id).is_none_or(|y| y < 0.0));
    assert_eq!(return_button_disabled(&mut scene), Some(true));
    Ok(())
}

#[test]
fn replacing_a_message_under_its_key_updates_the_retained_row() -> Result<(), gui::ScenarioError> {
    let rows = Signal::new(vec![("stable", String::from("before"))]);
    let mut scene = Scenario::measuring(
        move || {
            message_scroller_provider(MessageScrollerProps::default(), move |state| {
                state.viewport(
                    rows,
                    |r: &(&str, String)| (r.0, false),
                    |_, r| gui::div().child(text_bound(move || r.with(|r| r.1.clone()))),
                )
            })
            .into_element()
        },
        240,
        160,
        1.0,
    )?;
    scene.settle()?;
    let before = gui::component::stats();
    scene.act("replace payload", || rows.update(|rows| rows[0].1 = "after".into()));
    scene.settle()?;
    scene.locate("after")?;
    let after = gui::component::stats();
    assert_eq!((before.setups, before.unmounts), (after.setups, after.unmounts));
    Ok(())
}

#[test]
fn late_commands_after_removing_a_chat_and_questionnaire_are_inert() -> Result<(), gui::ScenarioError> {
    use gui::component::{once, show};
    use shadcn::{Questionnaire, QuestionnaireItem, questionnaire};
    let mounted = Signal::new(true);
    let scroller = std::rc::Rc::new(std::cell::OnceCell::new());
    let form = std::rc::Rc::new(std::cell::OnceCell::new());
    let (keep_scroller, keep_form) = (scroller.clone(), form.clone());
    let mut scene = Scenario::measuring(
        move || {
            let (keep_scroller, keep_form) = (keep_scroller.clone(), keep_form.clone());
            show(
                move || mounted.get(),
                move || {
                    let (keep_scroller, keep_form) = (keep_scroller.clone(), keep_form.clone());
                    gui::div()
                        .child(message_scroller_provider(MessageScrollerProps::default(), move |s| {
                            keep_scroller.get_or_init(|| s.clone());
                            gui::div()
                        }))
                        .child(
                            questionnaire(vec![QuestionnaireItem::new("task", &["a"])]).child(once::component(
                                move || {
                                    if let Some(q) = gui::use_context::<Questionnaire>() {
                                        keep_form.get_or_init(|| q);
                                    }
                                    gui::div()
                                },
                            )),
                        )
                },
            )
            .into_element()
        },
        240,
        160,
        1.0,
    )?;
    scene.settle()?;
    scene.act("remove both roots", || mounted.set(false));
    scene.settle()?;
    scene.act("late callback", || {
        let q = form.get().expect("mounted form");
        assert_eq!((q.current(), q.total(), q.item(), q.status("task")), (0, 0, None, None));
        q.choose("task", "a");
        q.set_item("task");
        q.set_disabled("task", true);
        q.set_invalid("task", true);
        q.next();
        q.previous();
        q.skip();
        q.confirm();
        q.submit();
        q.reset();
        let s = scroller.get().expect("mounted thread");
        assert_eq!(s.scrollable(), Default::default());
        assert_eq!(s.visibility(), Default::default());
        assert!(!s.scroll_to_start());
        assert!(!s.scroll_to_end());
        assert!(!s.scroll_to_message(0, Default::default()));
    });
    Ok(())
}
