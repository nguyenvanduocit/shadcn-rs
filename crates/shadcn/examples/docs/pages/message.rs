use gui::prelude::*;
use gui::{Div, Icon, ScenarioError, Signal, div, icon, text};
use shadcn::{
    BubbleAlign, BubbleProps, BubbleReactionsSide, BubbleVariant, Button, ButtonSize, ButtonVariant, MarkerVariant,
    MessageProps, avatar, bubble, bubble_group, button, marker, message, message_group, tooltip,
};

use super::markdown::markdown;
use crate::{Render, Shot, demo, page};

use BubbleAlign::{End, Start};

/// The demos' column: `flex w-full max-w-sm flex-col py-12`.
fn column(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .max_width(384.0)
        .gap(gap)
        .padding_y(48.0)
}

fn said(p: MessageProps, variant: BubbleVariant, words: &str) -> shadcn::Bubble {
    let b = BubbleProps::default().variant(variant).align(p.align);
    bubble(b, words.to_owned())
}

fn face(initials: &str, portrait: &str) -> shadcn::AvatarRoot {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("verdict/react/.shadcn-ui/apps/v4/public/avatars")
        .join(portrait);
    let picture = std::fs::read(path)
        .ok()
        .and_then(|bytes| gui::ImageSource::from_png(&bytes));
    avatar(|a| {
        a.image(picture.as_ref());
        a.fallback(initials);
    })
}

fn turn(align: BubbleAlign, footer: bool, initials: &str, portrait: &str, body: impl IntoElement) -> Div {
    let p = MessageProps::default().align(align).footer(footer);
    message(p, |root| {
        root.avatar(|a| a.child(face(initials, portrait)))
            .content(|content| content.child(body))
    })
}

fn mine(footer: bool) -> MessageProps {
    MessageProps::default().align(End).footer(footer)
}

fn theirs() -> MessageProps {
    MessageProps::default()
}

fn ghost_icon(size: ButtonSize, glyph: Icon) -> Button {
    button(ButtonVariant::Ghost, size).child(icon(glyph))
}

fn actions() -> Div {
    let theirs = theirs();
    let failed = mine(true);
    column(32.0)
        .child(message(theirs, |root| {
            root.content(|content| {
                content
                    .child(said(
                        theirs,
                        BubbleVariant::Muted,
                        "The install failure is coming from the workspace package.",
                    ))
                    .footer(|footer| {
                        footer
                            .child(ghost_icon(ButtonSize::Icon, Icon::Copy))
                            .child(ghost_icon(ButtonSize::Icon, Icon::ThumbsUp))
                            .child(ghost_icon(ButtonSize::Icon, Icon::ThumbsDown))
                    })
            })
        }))
        .child(message(failed, |root| {
            root.content(|content| {
                content
                    .child(said(
                        failed,
                        BubbleVariant::Default,
                        "Okay drop me a link. Taking a look...",
                    ))
                    .footer(|footer| {
                        footer
                            .gap(8.0)
                            .child(
                                text("Failed to send")
                                    .font_weight(400)
                                    .text_color(crate::palette_color(shadcn::theme::ColorRole::Destructive)),
                            )
                            .child(ghost_icon(ButtonSize::IconXs, Icon::RefreshCcw))
                    })
            })
        }))
}

fn grouped() -> Div {
    let p = theirs();
    column(24.0).child(message_group(|lay| {
        lay.hug(message(p, |root| {
            root.avatar(|avatar| avatar)
                .content(|content| content.child(said(p, BubbleVariant::Muted, "I checked the registry addresses.")))
        }));
        lay.hug(message(p, |root| {
            root.avatar(|a| a.child(face("CN", "02.png"))).content(|content| {
                content.child(said(
                    p,
                    BubbleVariant::Muted,
                    "The component and example JSON now live under the UI registry.",
                ))
            })
        }));
    }))
}

/// MessagePatternDemo's reply, in Markdown.
const REPLY: &str = "Install Dialog, then open it from the gear button in `site-header.tsx`.

```bash
npx shadcn@latest add dialog
```

Wrap the button in a `DialogTrigger` and put the settings form in `DialogContent`. Focus moves into the dialog when it opens, and **Esc** closes it.";

/// MessagePatternDemo's state: the reply's code block, the copy and
/// feedback buttons and the tooltip of each action.
struct Pattern {
    /// Whether the reply was copied in the last two seconds.
    copied: Signal<bool>,
    /// The clipboard's answer: "Copied" shows once the write is done, and
    /// a timer of a scope of its own clears it.
    copy_answer: gui::Port<(gui::clipboard::Wrote, ())>,
    feedback: Signal<Option<bool>>,
}

impl Pattern {
    fn new() -> Self {
        let copied = Signal::labeled("reply copied", false);
        let owner = gui::Scope::new();
        let copy_answer = gui::port(move |(wrote, ()): (gui::clipboard::Wrote, ())| {
            if wrote.is_ok() {
                copied.set(true);
                owner.run(|| gui::clock::after(std::time::Duration::from_secs(2), move || copied.set(false)));
            }
        });
        Self {
            copied,
            copy_answer,
            feedback: Signal::labeled("feedback", None),
        }
    }

    /// A ghost action under a message, named by its tooltip.
    fn action(label: &str, glyph: Icon, on_click: impl Fn() + 'static) -> gui::Element {
        tooltip(
            ghost_icon(ButtonSize::IconSm, glyph).on_click(move |_| on_click()),
            text(label.to_owned()),
        )
        .into_element()
    }

    fn view(&self) -> Div {
        let ask = MessageProps::default().align(End);
        let b = BubbleProps::default().variant(BubbleVariant::Muted).align(End);
        let reply = MessageProps::default().bubble(BubbleVariant::Ghost);
        let copied = self.copied;
        let (answer, feedback) = (self.copy_answer, self.feedback);
        let copy = move || gui::clipboard::write(REPLY.to_owned(), (), answer);
        let (up, down) = (feedback, feedback);
        let vote = |s: &Signal<Option<bool>>, v: bool| s.update(|f| *f = if *f == Some(v) { None } else { Some(v) });
        div()
            .margin_x(Length::Auto)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(pct(100.0))
            .max_width(448.0)
            .gap(32.0)
            .padding_y(24.0)
            .text_size(14.0)
            .line_height(20.0)
            .child(message(ask, |root| {
                root.content(|content| {
                    content
                        .gap(8.0)
                        .child(bubble(
                            b,
                            "How do I add a settings dialog? It should open from the gear icon in the header.",
                        ))
                        .footer(|footer| {
                            footer
                                .child(Self::action("Copy", Icon::Copy, || {}))
                                .child(Self::action("Edit", Icon::Pencil, || {}))
                        })
                })
            }))
            .child(message(reply, |root| {
                root.content(|content| {
                    let theme = shadcn::use_theme();
                    let design = shadcn::use_design();
                    let reply = markdown(REPLY, move || theme.text(design.text().body).size);
                    content.gap(8.0).child(reply).footer(|footer| {
                        footer
                            .child(tooltip(
                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                    .child(gui::component::dynamic_view(
                                        move || copied.get(),
                                        |&done| icon(if done { Icon::Check } else { Icon::Copy }).into_element(),
                                    ))
                                    .on_click(move |_| copy()),
                                gui::text_bound(move || {
                                    if copied.get() {
                                        "Copied".to_owned()
                                    } else {
                                        "Copy".to_owned()
                                    }
                                }),
                            ))
                            .child(Self::action("Good response", Icon::ThumbsUp, move || vote(&up, true)))
                            .child(Self::action("Bad response", Icon::ThumbsDown, move || {
                                vote(&down, false);
                            }))
                            .child(Self::action("Retry", Icon::RefreshCcw, || {}))
                    })
                })
            }))
    }
}

pub fn render() -> Render {
    let delivered = mine(true);
    let main = demo(
        "MessageDemo.vue",
        column(24.0)
            .child(turn(
                End,
                false,
                "ME",
                "10.png",
                said(mine(false), BubbleVariant::Default, "Deploying to prod real quick."),
            ))
            .child(turn(
                Start,
                false,
                "R",
                "02.png",
                said(theirs(), BubbleVariant::Muted, "It's 4:55 PM. On a Friday."),
            ))
            .child(message(delivered, |root| {
                root.avatar(|a| a.child(face("ME", "10.png"))).content(|content| {
                    content
                        .child(said(delivered, BubbleVariant::Default, "It's a one-line change."))
                        .footer(|footer| footer.child("Delivered"))
                })
            }))
            .child(turn(
                Start,
                false,
                "R",
                "02.png",
                bubble_group()
                    .child(said(
                        theirs(),
                        BubbleVariant::Muted,
                        "It's always a one-line change 😭.",
                    ))
                    .child(
                        said(theirs(), BubbleVariant::Muted, "Alright, let me take a look.").reactions(
                            BubbleReactionsSide::Bottom,
                            End,
                            ["👍"],
                        ),
                    ),
            ))
            .child(marker(MarkerVariant::Default, gui::Element::Empty, |content| {
                content
                    .display(Display::Flex)
                    .child(text("Oliver").font_weight(500))
                    .child(text("\u{a0}is typing..."))
            })),
    );
    let avatars = demo(
            "MessageAvatarDemo.vue",
            column(24.0)
                .child(turn(
                    Start,
                    false,
                    "R", "03.png",
                    said(theirs(), BubbleVariant::Muted, "The build failed during dependency installation."),
                ))
                .child(turn(End, false, "R", "10.png", said(mine(false), BubbleVariant::Default, "Can you share the exact error?")))
                .child(turn(
                    Start,
                    false,
                    "R", "03.png",
                    bubble_group()
                        .child(said(theirs(), BubbleVariant::Muted, "Here's the error from the logs"))
                        .child(said(
                            theirs(),
                            BubbleVariant::Muted,
                            "Something went wrong with the build. The libraries are not installed correctly. Try running the build again.",
                        )),
                )),
        );
    let read = mine(true);
    let captions = demo(
        "MessageHeaderAndFooterDemo.vue",
        column(32.0)
            .child(message(theirs(), |root| {
                root.content(|content| {
                    content.header(|header| header.child("Olivia")).child(said(
                        theirs(),
                        BubbleVariant::Muted,
                        "I already checked the logs.",
                    ))
                })
            }))
            .child(message(read, |root| {
                root.content(|content| {
                    content
                        .child(said(
                            read,
                            BubbleVariant::Default,
                            "Send the report to the team. Ping @shadcn if you need help.",
                        ))
                        .footer(|footer| {
                            footer
                                .child(text("Read\u{a0}"))
                                .child(text("Yesterday").font_weight(400))
                        })
                })
            })),
    );
    page(
        "Message",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .child(main)
            .child(avatars)
            .child(captions)
            .child(demo("MessageActionsDemo.vue", actions()))
            .child(demo("MessageGroupDemo.vue", grouped()))
            .child(demo(
                "MessagePatternDemo.vue",
                gui::component::once::component(|| Pattern::new().view()),
            )),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    // The reply's actions: the lowest row of buttons in MessagePatternDemo.
    let frame = s.last();
    let pattern = frame
        .walk()
        .find(|n| n.name == Some("MessagePatternDemo.vue"))
        .and_then(|n| frame.index_of(n.id));
    let action = frame
        .walk()
        .filter(|n| {
            n.name == Some("button")
                && frame
                    .index_of(n.id)
                    .is_some_and(|i| frame.ancestors(i).any(|a| Some(a) == pattern))
        })
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .reduce(|a, b| if (b.y, -b.x) > (a.y, -a.x) { b } else { a })
        .ok_or_else(|| ScenarioError::TextNotFound("MessagePatternDemo.vue's actions".to_owned()))?;
    s.hover(action.x + action.width / 2.0, action.y + action.height / 2.0);
    s.wait(std::time::Duration::from_millis(500));
    s.frame("hover an action")?;
    Ok(())
}
