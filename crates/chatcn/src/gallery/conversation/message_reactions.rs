//! Message reactions: a row under a reply, your own to toggle with rolling counts, and every state.

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Icon, Scenario, ScenarioError, Signal, div};

use super::stack;
use crate::conversation::{Reaction, ReactionOption, message_reactions};
use crate::gallery::{example, page_frame};

fn options() -> Vec<ReactionOption> {
    vec![
        ReactionOption::new("agree", Icon::ThumbsUp, "Agree"),
        ReactionOption::new("done", Icon::Check, "Done"),
        ReactionOption::new("looking", Icon::Eye, "Looking"),
        ReactionOption::new("question", Icon::CircleHelp, "Question"),
        ReactionOption::new("thanks", Icon::Heart, "Thanks"),
        ReactionOption::new("star", Icon::Star, "Important"),
        ReactionOption::new("idea", Icon::Sparkles, "Idea"),
        ReactionOption::new("follow", Icon::Bell, "Follow"),
    ]
}

/// The option `id` as a reaction of `count`.
fn of(id: &str, count: u64) -> Reaction {
    let o = options()
        .into_iter()
        .find(|o| o.id == id)
        .unwrap_or_else(|| ReactionOption::new(id, Icon::Dot, id));
    Reaction::new(o.id, o.icon, o.label, count)
}

/// Toggle the reader's reaction `id` in `list`.
fn toggle(list: Signal<Vec<Reaction>>, id: &str) {
    list.update(|rs| {
        if let Some(at) = rs.iter().position(|r| r.id == id) {
            let keep = rs.get_mut(at).is_some_and(|r| {
                r.count = if r.reacted {
                    r.count.saturating_sub(1)
                } else {
                    r.count.saturating_add(1)
                };
                r.reacted = !r.reacted;
                r.count > 0
            });
            if !keep {
                rs.remove(at);
            }
        } else {
            rs.push(of(id, 1).reacted(true));
        }
    });
}

/// A label over its example.
fn labelled(label: &'static str, body: impl IntoElement) -> Div {
    stack(8.0)
        .width(420.0)
        .child(div().text_size(12.0).font_weight(500).opacity(0.6).child(label))
        .child(body)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let people = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        let none = Signal::new(Vec::<Reaction>::new());
        let yours = Signal::new(vec![
            of("agree", 3)
                .reacted(true)
                .people(people(&["Bao Tran", "Ines Duarte"])),
            of("done", 9).people(people(&["Kofi Mensah"])),
        ]);
        let big = Signal::new(vec![
            of("agree", 1_284).reacted(true).people(people(&["Bao Tran"])),
            of("star", 96),
            of("thanks", 12),
        ]);
        let many = Signal::new(vec![
            of("agree", 6),
            of("done", 2),
            of("looking", 3),
            of("question", 1),
            of("follow", 4),
            of("star", 1).reacted(true),
        ]);
        let row = move |list: Signal<Vec<Reaction>>| {
            message_reactions(move || list.get())
                .options(options())
                .on_toggle(move |id| toggle(list, &id))
        };
        let states = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(32.0)
            .child(labelled("None yet", row(none)))
            .child(labelled("Yours, toggle to see the count roll", row(yours)))
            .child(labelled("Big counts", row(big)))
            .child(labelled("Many kinds", row(many)))
            .child(labelled(
                "Disabled",
                message_reactions(vec![of("agree", 2), of("done", 1).reacted(true)])
                    .options(options())
                    .disabled(true),
            ));
        page_frame(
            "Message reactions",
            "Icons with meanings, not emoji: your own wear the accent, counts roll per digit, and the add button \
             opens a grid of options.",
            [example("States", states)],
        )
    })
    .into_element()
}

/// The states, a count rolled from 9 to 10, then the picker open.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("states")?;
    crate::gallery::click_named(s, "message-reaction-add")?;
    s.wait(std::time::Duration::from_millis(250));
    s.frame("picker")?;
    Ok(())
}
