//! Prompt input: the full composer (attachments, tools, send to stop), paste and drop with refusals, every state,
//! and the floating, minimal and hero looks.

use std::time::Duration;

use gui::component::{each, once};
use gui::prelude::*;
use gui::{Element, Icon, Scenario, ScenarioError, Signal, div, text, text_bound};

use crate::composer::{
    AttachmentProps, ComposerFile, FileDrop, FileRules, FileSource, PromptInputProps, PromptInputVariant, SendStatus,
    attachment, attachment_list, prompt_input, prompt_input_attach_button, prompt_input_button, prompt_input_submit,
};
use crate::gallery::{example, page_frame};
use crate::stream::{ChatcnStream, script as run};
use crate::theme::use_chatcn;

/// A file in the demo's tray, with the key it is listed by.
#[derive(Clone, PartialEq, Eq)]
struct Tray {
    key: u32,
    file: ComposerFile,
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let reply = run()
            .user("Find the regression")
            .wait(Duration::from_millis(400))
            .assistant()
            .text("The p95 doubled after the index on runs.created_at was dropped in yesterday's migration.")
            .build();
        let stream = ChatcnStream::new(reply);
        let tray = Signal::new(vec![
            Tray {
                key: 1,
                file: ComposerFile::new("p95-latency-dashboard.png", "image/png", 412_000),
            },
            Tray {
                key: 2,
                file: ComposerFile::new("explain-analyze-runs.txt", "text/plain", 6_400),
            },
        ]);
        let next = Signal::new(3_u32);
        let search = Signal::new(true);
        let drop = FileDrop::new();
        let full = prompt_input(
            PromptInputProps::default()
                .placeholder("Ask anything\u{2026}")
                .status(move || SendStatus::from(stream.status()))
                .has_content(move || tray.with(|t| !t.is_empty()))
                .rules(FileRules::accept("image/*,.pdf,.txt,.csv").max_files(Some(6)))
                .paste_text_as_file_at(Some(2000))
                .drop(drop)
                .on_submit(move |_| {
                    tray.set(Vec::new());
                    stream.start();
                })
                .on_stop(move || stream.stop())
                .on_pick(move || {
                    drop.land(
                        vec![ComposerFile::new("orders.csv", "text/csv", 48_200)],
                        FileSource::Picker,
                    );
                })
                .on_files(move |files, _| {
                    tray.update(|t| {
                        for file in files {
                            let key = next.get_untracked();
                            next.set(key.wrapping_add(1));
                            t.push(Tray { key, file });
                        }
                    });
                }),
        )
        .default_value("p95 on /api/runs doubled after yesterday's deploy. Here is the dashboard and the query plan. Find the regression and propose a fix.")
        .attachments(move || tray.with(|t| !t.is_empty()), move || {
            attachment_list(
                None,
                each(
                    move || tray.get(),
                    |t| t.key,
                    move |row| {
                        // A tray file never changes under its key: it is added or removed whole.
                        let key = row.key();
                        let file = row.with_item(|t| t.file.clone());
                        attachment(AttachmentProps::of(&file).on_remove(move || {
                            tray.update(|v| v.retain(|x| x.key != key));
                        }))
                    },
                ),
            )
        })
        .tools(move || {
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(4.0)
                .child(prompt_input_attach_button())
                .child(prompt_input_button(crate::icons::wrench(), "Tools").with_label())
                .child(
                    prompt_input_button(Icon::Globe, "Web search")
                        .named("prompt-input-search")
                        .with_label()
                        .pressed(move || search.get())
                        .on_click(move || search.update(|s| *s = !*s)),
                )
        })
        .actions(prompt_input_submit);
        let hint = div()
            .display(Display::Flex)
            .gap(6.0)
            .padding_x(4.0)
            .text_size(12.0)
            .text_color(move || c.get().fg_subtle)
            .child(text("Enter to send, Shift Enter for a new line, Escape stops"));
        let said = Signal::new(String::from("Paste a screenshot, or drop a file."));
        let drops = FileDrop::new();
        let paste = prompt_input(
            PromptInputProps::default()
                .placeholder("Paste a screenshot or drop a file\u{2026}")
                .rules(FileRules::accept("image/*,.pdf").max_size(Some(20_000_000)))
                .paste_text_as_file_at(Some(400))
                .drop(drops)
                .on_files(move |files, source| {
                    let how = match source {
                        FileSource::Paste => "Pasted",
                        FileSource::Drop => "Dropped",
                        FileSource::Picker => "Picked",
                    };
                    said.set(format!("{how} {} file(s).", files.len()));
                })
                .on_files_rejected(move |r| {
                    said.set(format!("Refused {} file(s): {:?}.", r.len(), r.first().map(|x| x.reason)));
                }),
        );
        let paste_demo = div()
            .named("prompt-input-paste-demo")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(paste)
            .child(
                div()
                    .display(Display::Flex)
                    .gap(8.0)
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                            .named("prompt-input-drag-image")
                            .child(text("Drag a screenshot over"))
                            .on_click(move |_| {
                                drops.enter(vec![ComposerFile::new("checkout.png", "image/png", 412_000)]);
                            }),
                    )
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                            .named("prompt-input-drag-zip")
                            .child(text("Drag a zip over"))
                            .on_click(move |_| {
                                drops.enter(vec![ComposerFile::new("logs.zip", "application/zip", 9_000)]);
                            }),
                    )
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                            .named("prompt-input-drop-now")
                            .child(text("Drop"))
                            .on_click(move |_| {
                                let over = drops.over().unwrap_or_default();
                                drops.land(over, FileSource::Drop);
                            }),
                    ),
            )
            .child(
                text_bound(move || said.get())
                    .named("prompt-input-said-demo")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            );
        let states = div()
            .display(Display::Grid)
            .grid_columns(vec![gui::Track::Fr(1.0), gui::Track::Fr(1.0)])
            .gap(16.0)
            .child(state("Empty: send is inactive", PromptInputProps::default(), ""))
            .child(state("Ready", PromptInputProps::default(), "Rename the flaky test and quarantine it"))
            .child(state(
                "Sending",
                PromptInputProps::default().status(SendStatus::Submitting),
                "Summarize the incident timeline",
            ))
            .child(state(
                "Streaming: Escape stops",
                PromptInputProps::default()
                    .status(SendStatus::Streaming)
                    .placeholder("Queue a follow-up\u{2026}"),
                "",
            ))
            .child(state(
                "Disabled",
                PromptInputProps::default()
                    .disabled(true)
                    .placeholder("You have reached the hourly limit. Try again at 15:00."),
                "",
            ))
            .child(state(
                "Long text scrolls past 40% of the viewport",
                PromptInputProps::default(),
                &(1..=14)
                    .map(|i| format!("{i}. FAIL tests/runs.test.ts > listRuns returns the newest runs first"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ));
        let floating = div()
            .position(Position::Relative)
            .height(220.0)
            .radius(move || c.get().radius.xl)
            .overflow(Overflow::Hidden)
            .background(move || c.get().surface)
            .child(
                div()
                    .padding(16.0)
                    .text_size(14.0)
                    .line_height(LineHeight::Px(22.0))
                    .text_color(move || c.get().fg_muted)
                    .child(text(
                        "Plan: 1. Add the composite index on (project_id, created_at). 2. Backfill in batches of 10k. \
                         3. Switch listRuns to the keyset cursor. 4. Drop the old offset path once traffic moves.",
                    )),
            )
            .child(
                div()
                    .position(Position::Absolute)
                    .left(16.0)
                    .right(16.0)
                    .bottom(16.0)
                    .child(
                        prompt_input(
                            PromptInputProps::default()
                                .variant(PromptInputVariant::Floating)
                                .placeholder("Comment on this plan\u{2026}"),
                        )
                        .actions(prompt_input_submit),
                    ),
            );
        let minimal = prompt_input(
            PromptInputProps::default()
                .variant(PromptInputVariant::Minimal)
                .placeholder("Reply to the agent\u{2026}")
                .on_files(|_, _| {}),
        );
        let hero = prompt_input(
            PromptInputProps::default()
                .variant(PromptInputVariant::Hero)
                .placeholder("Describe a feature, paste an error or drop a screenshot\u{2026}")
                .on_files(|_, _| {}),
        );
        page_frame(
            "Prompt input",
            "The composer: a growing text area, attachments and tools, IME-safe Enter, Escape to stop, and paste and \
             drop that turn into files.",
            [
                example(
                    "Composer",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .child(full)
                        .child(hint),
                ),
                example("Paste and drop", paste_demo),
                example("States", states),
                example("Floating", floating),
                example("Minimal", minimal),
                example("Hero", hero),
            ],
        )
    })
    .into_element()
}

/// One labelled state.
fn state(caption: &'static str, props: PromptInputProps, value: &str) -> gui::Div {
    let c = use_chatcn();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .min_width(0.0)
        .child(text(caption).text_size(12.0).text_color(move || c.get().fg_subtle))
        .child(prompt_input(props.on_files(|_, _| {})).default_value(value.to_owned()))
}

/// Type and send; stop while it streams; drag a file over and drop it.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "send-button")?;
    s.frame("sending")?;
    s.wait(Duration::from_millis(600));
    s.frame("streaming")?;
    crate::gallery::click_named(s, "send-button")?;
    s.frame("stopped")?;
    crate::gallery::click_named(s, "prompt-input-attach")?;
    s.frame("picked")?;
    crate::gallery::click_named(s, "prompt-input-drag-zip")?;
    s.wait(Duration::from_millis(200));
    s.frame("refusing")?;
    crate::gallery::click_named(s, "prompt-input-drag-image")?;
    s.wait(Duration::from_millis(200));
    s.frame("accepting")?;
    crate::gallery::click_named(s, "prompt-input-drop-now")?;
    s.frame("dropped")?;
    Ok(())
}
