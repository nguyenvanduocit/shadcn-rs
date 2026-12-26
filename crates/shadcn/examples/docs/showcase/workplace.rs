use super::frame;
use gui::prelude::*;
use gui::{Bind, Div, Element, Icon, Signal, TextField, div, text, text_bound};
use shadcn::*;
use std::time::Duration;

fn stack() -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
}

fn action(label: &'static str, f: impl Fn(&gui::ClickEvent) + 'static) -> Button {
    button(ButtonVariant::Outline, ButtonSize::Sm).child(label).on_click(f)
}

const MAIL: [(&str, &str, &str, &str); 3] = [
    (
        "OM",
        "Olivia Martin",
        "June close",
        "Finance signed off on the June figures. Can we send the report to the board today?",
    ),
    (
        "JL",
        "Jackson Lee",
        "Release window",
        "Support has coverage for Tuesday. Please confirm the release window before we notify customers.",
    ),
    (
        "SD",
        "Sofia Davis",
        "Welcome packet",
        "The first draft of the partner welcome packet is ready for your review.",
    ),
];

pub fn inbox() -> Element {
    let current = Signal::new(0usize);
    let filter = Signal::new(None::<String>);
    let drafts = MAIL.map(|_| TextField::new(""));
    let sent = MAIL.map(|_| Signal::new(String::new()));
    let messages = gui::component::dynamic_view(
        move || filter.get(),
        move |f| {
            stack().children(
                MAIL.iter()
                    .enumerate()
                    .filter(|(i, _)| f.as_deref() != Some("Priority") || *i < 2)
                    .map(|(i, &(initials, _, subject, _))| {
                        button(ButtonVariant::Ghost, ButtonSize::Default)
                            .justify_content(Justify::Start)
                            .on_click(move |_| current.set(i))
                            .child(avatar(|a| a.fallback(initials)))
                            .child(subject)
                    }),
            )
        },
    );
    let list = stack()
        .padding(16.0)
        .on_key_down(move |e| {
            let last = if filter.get().as_deref() == Some("Priority") {
                1
            } else {
                2
            };
            if e.is(gui::NamedKey::ArrowDown) {
                current.update(|i| *i = i.saturating_add(1).min(last));
                true
            } else if e.is(gui::NamedKey::ArrowUp) {
                current.update(|i| *i = i.saturating_sub(1));
                true
            } else {
                false
            }
        })
        .child(kbd().child("↑ ↓"))
        .child(
            toggle_group()
                .model(filter)
                .on_change(move |_| current.set(0))
                .children(["All mail", "Priority"].map(|label| toggle_group_item(label).child(label))),
        )
        .child(scroll_area().height(300.0).child(messages));
    let reader = gui::component::dynamic_view(
        move || current.get(),
        move |&i| {
            let Some((&(_, sender, subject, body), (&draft, &reply))) = MAIL.get(i).zip(drafts.get(i).zip(sent.get(i)))
            else {
                return stack().child("This conversation is unavailable.");
            };
            stack()
                .padding(24.0)
                .child(badge(BadgeVariant::Secondary).child("Operations"))
                .child(text(subject).text_size(24.0).font_weight(600))
                .child(hover_card(
                    button(ButtonVariant::Link, ButtonSize::Sm).child(sender),
                    |p| p.child("Acme · Workspace operations"),
                ))
                .child(text(body))
                .child(separator(Orientation::Horizontal))
                .child(text_bound(move || reply.get()))
                .child(
                    input_group(input_group_textarea(&draft).placeholder("Write a reply…"))
                        .addon(input_group_addon(InputGroupAlign::BlockStart).child("Reply to sender")),
                )
                .child(tooltip(
                    action("Send reply", move |_| {
                        let words = draft.text();
                        if !words.trim().is_empty() {
                            reply.set(format!("You replied · {words}"));
                            draft.set_text("");
                        }
                    }),
                    "Send to this conversation",
                ))
        },
    );
    let reader = reader.into_element();
    frame(
        "Inbox",
        "Operations correspondence",
        resizable_panel_group(
            Bind::default_value(vec![34.0, 66.0]),
            ResizableOptions::default(),
            move |cx| {
                cx.group(
                    |d| d.height(480.0).border(1.0).border_color(theme().border).radius(12.0),
                    [
                        cx.panel(0, PanelConstraints::default(), list),
                        cx.handle(0, true, false),
                        cx.panel(1, PanelConstraints::default(), reader),
                    ],
                )
            },
        ),
    )
    .into_element()
}

const SUMMARY: [&str; 4] = [
    "Revenue closed at $7,200 in June.",
    " That is $1,300 above May.",
    " Renewals drove the increase.",
    " Send the finance team the monthly breakdown below.",
];

pub fn assistant() -> Element {
    let count = Signal::new(0usize);
    let started = Signal::new(false);
    let thread = message_scroller_provider(MessageScrollerProps::default(), move |state| {
        message_scroller().height(220.0).child(state.viewport(
            move || {
                if count.get() == 0 {
                    vec!["request"]
                } else {
                    vec!["request", "response"]
                }
            },
            |id| (*id, *id == "request"),
            move |_, id| {
                let body = gui::component::dynamic_view(
                    move || id.get(),
                    move |role| {
                        if *role == "request" {
                            bubble(
                                BubbleProps::default().align(BubbleAlign::End),
                                "Summarize June revenue for finance.",
                            )
                            .into_element()
                        } else {
                            bubble(
                                BubbleProps::default(),
                                text_bound(move || SUMMARY.iter().take(count.get()).copied().collect()),
                            )
                            .into_element()
                        }
                    },
                );
                message(MessageProps::default(), |m| m.content(|c| c.child(body)))
            },
        ))
    });
    let run = button(ButtonVariant::Default, ButtonSize::Sm)
        .child("Generate summary")
        .disabled(move || started.get())
        .on_click(move |_| {
            started.set(true);
            for (n, delay) in (1..=SUMMARY.len()).zip((850..).step_by(850)) {
                gui::clock::after(Duration::from_millis(delay), move || {
                    if count.is_alive() {
                        count.set(n);
                    }
                });
            }
        });
    frame(
        "Assistant",
        "Finance workspace · Monthly close",
        card(|c| {
            c.header(|h| {
                h.title("June revenue brief")
                    .description("Prepare a short update for the finance team.")
            })
            .content(|c| {
                c.child(
                    stack()
                        .child(
                            attachment(AttachmentProps::default())
                                .icon(Icon::FileText)
                                .content("monthly-revenue.csv", Some("Finance · 6 months"))
                                .build(),
                        )
                        .child(thread)
                        .child(gui::component::show(
                            move || started.get() && count.get() < 4,
                            || {
                                stack()
                                    .child(
                                        div()
                                            .display(Display::Flex)
                                            .gap(8.0)
                                            .child(spinner())
                                            .child(text("Reading the ledger…").shimmer(Shimmer::default())),
                                    )
                                    .child(skeleton().width(220.0).height(12.0))
                            },
                        ))
                        .child(gui::component::show(
                            move || count.get() == 4,
                            || {
                                code_block(
                                    CodeBlockProps::default(),
                                    CodeBlockContentProps::default(),
                                    "{\n  \"month\": \"June\",\n  \"revenue\": 7200\n}",
                                )
                                .language("json")
                                .build()
                            },
                        ))
                        .child(run),
                )
            })
        }),
    )
    .into_element()
}

#[expect(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::indexing_slicing,
    reason = "1,000 buckets of 1,000 samples, windows of 250 or 1,000 buckets clamped at their last valid start, and 50 plotted positions; plotted integers fit f32 exactly"
)]
pub fn analytics() -> Element {
    // Each bucket retains the peak over its 1,000 request durations.
    let peaks: Vec<f32> = (0..1000u32)
        .map(|bucket| {
            (0..1000u32)
                .map(|j| {
                    let sample = bucket * 1000 + j;
                    35.0 + ((sample / 17000) % 11) as f32 * 4.0 + ((sample.wrapping_mul(2654435761) >> 25) as f32) / 8.0
                })
                .fold(0.0, f32::max)
        })
        .collect();
    let window = Signal::new((0usize, 1000usize));
    let line = Signal::new(false);
    let chart = chart_xy(move || {
        let (start, len) = window.get();
        let stride = len / 50;
        let rows = peaks[start..start + len]
            .chunks(stride)
            .enumerate()
            .map(|(i, values)| {
                let at = (start + i * stride) * 1000;
                ChartRow::new(
                    i as f32,
                    if i % 10 == 0 {
                        format!("{}k", at / 1000)
                    } else {
                        String::new()
                    },
                    format!("Request {at}"),
                    vec![values.iter().copied().fold(0.0, f32::max)],
                )
            })
            .collect();
        ChartXy::new(
            if line.get() { ChartMark::Line } else { ChartMark::Area },
            vec![ChartSeries::new("Peak latency (ms)".into(), theme().chart[0])],
            rows,
        )
        .x_tick_margin(Some(12.0))
        .y_axis(true)
        .horizontal_grid(true)
    });
    frame(
        "Analytics",
        "Request telemetry · Production",
        card(|c| {
            c.header(|h| {
                h.title("Peak request latency")
                    .description("1,000,000 samples · maximum duration in each plotted interval")
            })
            .content(|c| {
                c.child(
                    stack()
                        .child(text_bound(move || {
                            let (s, n) = window.get();
                            format!("Requests {} through {}", s * 1000 + 1, (s + n) * 1000)
                        }))
                        .child(button_group(
                            Orientation::Horizontal,
                            [
                                action("Zoom in", move |_| window.set((0, 250))),
                                action("Next interval", move |_| {
                                    window.update(|(s, n)| *s = (*s + *n).min(1000 - *n))
                                }),
                                action("Full series", move |_| window.set((0, 1000))),
                            ],
                        ))
                        .child(
                            menubar().child(menubar_menu().child(menubar_trigger("Chart view")).child(
                                menubar_content().children([("Area chart", false), ("Line chart", true)].map(
                                    |(label, value)| {
                                        menubar_item(label, MenuItem::default())
                                            .on_select(move |_| line.set(value))
                                            .child(label)
                                    },
                                )),
                            )),
                        )
                        .child(chart_container(|l| {
                            l.hug(chart.max_height(320.0));
                        })),
                )
            })
        }),
    )
    .into_element()
}

pub fn settings() -> Element {
    let handle = use_theme();
    let ocean = Theme::default().accent(theme::Accent::Blue).colors;
    let otp = Signal::new(String::new());
    let appearance = div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .child("Dark mode")
        .child(
            switch()
                .checked(move || handle.scheme() == theme::Scheme::Dark)
                .on_change(move |on| {
                    handle.update(|t| {
                        t.mode = if on {
                            theme::ThemeMode::Dark
                        } else {
                            theme::ThemeMode::Light
                        }
                    })
                })
                .class(|d| d.named("dark-switch")),
        )
        .child(
            native_select(vec![
                native_select_option("neutral", "Neutral"),
                native_select_option("blue", "Ocean blue"),
            ])
            .value(move || if handle.palettes() == ocean { "blue" } else { "neutral" }.to_owned())
            .on_change(move |value: String| {
                handle.update(|t| {
                    t.colors = if value == "blue" {
                        ocean
                    } else {
                        Theme::default().colors
                    }
                })
            }),
        );
    let step = Signal::new(1usize);
    let stages = stepper(step, StepperOptions::default(), |cx| {
        cx.group([(1, "Enter code"), (2, "Paired")].map(|(n, label)| {
            cx.item(
                n,
                StepOptions::default(),
                |d| d,
                |p| {
                    let item = p.item();
                    p.child(stepper_indicator(item).child(n.to_string()));
                    p.child(stepper_title(item, label));
                },
            )
        }))
    });
    let security = stack()
        .child(stages)
        .child(
            input_otp()
                .model(otp)
                .on_change(move |v: String| step.set(if v.len() == 6 { 2 } else { 1 }))
                .child(input_otp_group((0..3).map(input_otp_slot)))
                .child(input_otp_separator())
                .child(input_otp_group((3..6).map(input_otp_slot))),
        )
        .child(text_bound(move || {
            if otp.get().len() == 6 {
                "Device paired".into()
            } else {
                "Enter the six-digit pairing code".into()
            }
        }));
    let sections = accordion(
        Bind::default_value(None::<String>),
        AccordionOptions::default().collapsible(true),
        |cx| {
            vec![cx.item(SectionItem::new("delivery".into()), |i| {
                vec![
                    i.trigger("Delivery preferences"),
                    i.content(
                        stack()
                            .child(
                                number_field("Retention (days)", |p| {
                                    p.decrement();
                                    p.input();
                                    p.increment();
                                })
                                .default_value(30.0)
                                .min(1.0),
                            )
                            .child(
                                tags_input(tags_input_input().placeholder("Add a recipient"))
                                    .default_value(["finance"]),
                            )
                            .child(toggle(ToggleVariant::Outline, ToggleSize::Sm).child("Send weekly digest"))
                            .child(range_calendar()),
                    ),
                ]
            })]
        },
    );
    let revoke = alert_dialog("Revoke device pairing?", move |p| {
        p.description("The workspace will require a new pairing code.")
            .footer(|f| {
                f.cancel("Cancel").action("Revoke", move |_| {
                    otp.set(String::new());
                    step.set(1);
                })
            })
    })
    .trigger(button(ButtonVariant::Destructive, ButtonSize::Sm).child("Revoke pairing"));
    frame(
        "Settings",
        "Manage workspace preferences and device access.",
        stack()
            .child(card(|c| {
                c.header(|h| h.title("Appearance")).content(|c| c.child(appearance))
            }))
            .child(card(|c| {
                c.header(|h| {
                    h.title("Two-factor setup")
                        .description("Pair this device with your authenticator.")
                })
                .content(|c| c.child(security))
            }))
            .child(sections)
            .child(revoke),
    )
    .into_element()
}

pub fn onboarding() -> Element {
    let index = Signal::new(0usize);
    let slides = [
        (
            "Invite your team",
            "Create member profiles and assign a workspace role.",
        ),
        (
            "Connect your data",
            "Review customer accounts and reconcile the June balance.",
        ),
        (
            "Prepare the first report",
            "Share the revenue summary with your finance team.",
        ),
    ];
    let tour = carousel(index, CarouselProps::default(), move |cx| {
        let track = cx.content(
            |d| d,
            |p| {
                slides
                    .map(|(title, detail)| {
                        p.item(|d| {
                            d.child(aspect_ratio(
                                3.0,
                                card(|c| c.header(|h| h.title(title).description(detail)))
                                    .height(pct(100.0))
                                    .justify_content(Justify::Center),
                            ))
                        })
                    })
                    .into_iter()
                    .collect()
            },
        );
        cx.region(|d| d.margin_x(56.0), [track, cx.previous(), cx.next()])
    });
    let audience = Signal::new(String::new());
    let survey = questionnaire(vec![
        QuestionnaireItem::new("audience", &["Finance", "Operations"]).required(true),
    ])
    .default_item("audience")
    .on_submit(move |(_, answers): (Questionnaire, Vec<QuestionnaireAnswer>)| {
        if let Some(value) = answers.first().and_then(|answer| answer.values.first()) {
            audience.set(format!("Report audience · {value}"));
            toast::success("Report audience saved");
        }
    })
    .compose(|root, form| {
        root.child(form.item("audience").compose(|i, p| {
            i.child(p.title("Who will read the first report?")).child(
                p.choices().child(p.choice("Finance", "Finance", None)).child(p.choice(
                    "Operations",
                    "Operations",
                    None,
                )),
            )
        }))
        .child(form.actions(|a| a.submit("Save audience")))
    });
    frame(
        "Onboarding",
        "Workspace launch plan",
        stack()
            .child(tour)
            .child(text_bound(move || {
                format!("Step {} of 3", index.get().saturating_add(1))
            }))
            .child(progress(move || match index.get() {
                0 => 100.0 / 3.0,
                1 => 200.0 / 3.0,
                _ => 100.0,
            }))
            .child(alert(AlertVariant::Default, Some(Icon::User), |a| {
                a.title("Workspace owner")
                    .description(|p| p.child("Your account can invite members and change organization settings."))
            }))
            .child(survey)
            .child(text_bound(move || audience.get()))
            .child(empty(|e| {
                e.header(|h| {
                    h.media_icon(Icon::Inbox)
                        .title("No launch reports yet")
                        .description("Completed reports will appear here.")
                })
            })),
    )
    .child(crate::page_toaster())
    .into_element()
}
