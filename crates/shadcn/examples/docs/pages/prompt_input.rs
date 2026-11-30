//! The composer a user talks to an agent through: a textarea, files to
//! send with it, and the model and effort the agent runs on.

use gui::prelude::*;
use gui::{Div, Icon, Modifiers, NamedKey, ScenarioError, SideAlign, Signal, TextField, div, icon, text, text_bound};
use shadcn::{
    AttachmentProps, AttachmentSize, ButtonVariant, InputGroupAlign, InputGroupButtonSize, attachment, dropdown_menu,
    dropdown_menu_content, dropdown_menu_group, dropdown_menu_label, dropdown_menu_radio_group,
    dropdown_menu_radio_item, dropdown_menu_separator, dropdown_menu_trigger, input_group, input_group_addon,
    input_group_button, input_group_textarea, theme,
};

use crate::{Render, Shot, demo, page};

/// The models on offer, by provider: id and name.
const PROVIDERS: [(&str, [(&str, &str); 2]); 2] = [
    ("OpenAI", [("gpt-5", "GPT-5"), ("gpt-5-mini", "GPT-5 mini")]),
    (
        "Anthropic",
        [
            ("claude-sonnet-4-5", "Claude Sonnet 4.5"),
            ("claude-haiku-4-5", "Claude Haiku 4.5"),
        ],
    ),
];
const EFFORTS: [(&str, &str); 3] = [("low", "Low"), ("medium", "Medium"), ("high", "High")];

/// A composer: the draft, its files, and the model and effort picked.
#[derive(Clone)]
struct Composer {
    draft: TextField,
    files: Signal<Vec<String>>,
    model: Signal<String>,
    effort: Signal<String>,
}

impl Composer {
    fn new() -> Self {
        Self {
            draft: TextField::new(""),
            files: Signal::new(Vec::new()),
            model: Signal::new("gpt-5".to_owned()),
            effort: Signal::new("medium".to_owned()),
        }
    }

    /// Vue's `onSubmit`: send, then clear the draft and the files.
    fn submit(&self) {
        if self.draft.text().trim().is_empty() {
            return;
        }
        self.draft.set_text("");
        self.files.set(Vec::new());
    }

    fn model_menu(&self) -> impl IntoElement {
        let model = self.model;
        let name = text_bound(move || {
            model.with(|selected| {
                PROVIDERS
                    .iter()
                    .flat_map(|(_, models)| models)
                    .find(|(id, _)| *id == selected)
                    .map_or("GPT-5", |(_, name)| *name)
                    .to_owned()
            })
        });
        let content =
            dropdown_menu_content()
                .align(SideAlign::Start)
                .width(192.0)
                .child(
                    dropdown_menu_group().children(PROVIDERS.iter().enumerate().map(|(i, (provider, models))| {
                        dropdown_menu_radio_group()
                            .model(self.model)
                            .child((i > 0).then(dropdown_menu_separator))
                            .child(dropdown_menu_label(provider, false))
                            .children(models.iter().map(|(id, n)| dropdown_menu_radio_item(n, id, false)))
                    })),
                );
        dropdown_menu()
            .margin_left(Length::Auto)
            .child(dropdown_menu_trigger(
                input_group_button(ButtonVariant::Outline, InputGroupButtonSize::Sm)
                    .child(name)
                    .child(icon(Icon::ChevronDown)),
            ))
            .child(content)
    }

    fn effort_menu(&self) -> impl IntoElement {
        let effort = self.effort;
        let name = text_bound(move || {
            effort.with(|selected| {
                EFFORTS
                    .iter()
                    .find(|(id, _)| *id == selected)
                    .map_or("Medium", |(_, name)| *name)
                    .to_owned()
            })
        });
        let content = dropdown_menu_content().align(SideAlign::Start).width(144.0).child(
            dropdown_menu_group().child(dropdown_menu_label("Effort", false)).child(
                dropdown_menu_radio_group()
                    .model(self.effort)
                    .children(EFFORTS.iter().map(|(id, n)| dropdown_menu_radio_item(n, id, false))),
            ),
        );
        dropdown_menu()
            .child(dropdown_menu_trigger(
                input_group_button(ButtonVariant::Outline, InputGroupButtonSize::Sm)
                    .child(text("Effort").text_color(theme().muted_foreground))
                    .child(name)
                    .child(icon(Icon::ChevronDown)),
            ))
            .child(content)
    }

    /// Keep the file row and the editor mounted while attachments change.
    fn attachments(&self) -> shadcn::InputGroupAddon {
        let files = self.files;
        let props = AttachmentProps {
            size: AttachmentSize::Sm,
            ..AttachmentProps::default()
        };
        input_group_addon(InputGroupAlign::BlockStart)
            .flex_wrap(true)
            .display(move || {
                if files.with(Vec::is_empty) {
                    Display::None
                } else {
                    Display::Flex
                }
            })
            .child(gui::component::each(
                move || files.with(|names| names.iter().cloned().enumerate().collect()),
                |file| file.clone(),
                move |row| {
                    let (index, name) = row.key();
                    attachment(props)
                        .media(shadcn::AttachmentMediaVariant::Icon, icon(Icon::FileText))
                        .content(name.clone(), None)
                        .actions(|a| {
                            a.action_with(Icon::X, |button| {
                                button.on_click(move |_| {
                                    files.update(|names| {
                                        if names.get(index) == Some(&name) {
                                            names.remove(index);
                                        }
                                    });
                                })
                            })
                        })
                        .build()
                },
            ))
    }

    fn view(&self, with_files: bool) -> gui::Element {
        let composer = self.clone();
        gui::component::once::component(move || composer.form(with_files)).into_element()
    }

    fn form(&self, with_files: bool) -> Div {
        let draft = self.draft;
        let send = self.clone();
        let group = input_group(
            input_group_textarea(&self.draft)
                .placeholder("Ask the agent to change your code...")
                .padding(12.0)
                .on_submit({
                    let send = send.clone();
                    move |()| send.submit()
                }),
        );
        let group = if with_files {
            group.addon(self.attachments())
        } else {
            group
        };
        // `gui` opens no file dialog, so the attach button picks nothing.
        let group = group.addon(
            input_group_addon(InputGroupAlign::BlockEnd)
                .button(
                    input_group_button(ButtonVariant::Outline, InputGroupButtonSize::IconSm)
                        .radius(9999.0)
                        .child(icon(Icon::Plus)),
                )
                .button(self.model_menu())
                .button(self.effort_menu())
                .button(
                    input_group_button(ButtonVariant::Default, InputGroupButtonSize::IconSm)
                        .radius(9999.0)
                        .disabled(move || draft.text().trim().is_empty())
                        .child(icon(Icon::ArrowUp))
                        .on_click(move |_| send.submit()),
                ),
        );
        div()
            .margin_x(Length::Auto)
            .width(pct(100.0))
            .max_width(512.0)
            .padding_y(24.0)
            .child(group)
    }
}

pub fn render() -> Render {
    let prompt = Composer::new();
    let selector = Composer::new();
    Box::new(move || {
        page(
            "Prompt input",
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(40.0)
                .child(demo("PromptInputDemo.vue", prompt.view(true)))
                .child(demo("ModelSelectorDemo.vue", selector.view(false))),
        )
    })
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    s.click_text("GPT-5")?;
    s.frame("models open")?;
    s.click_text("Claude Sonnet 4.5")?;
    s.frame("model picked")?;
    // Shift+Enter breaks the line; Enter sends, which clears the draft.
    let (x, y) = s.locate("Ask the agent to change your code...")?;
    s.click(x, y);
    s.type_text("Fix the tests");
    s.press(
        NamedKey::Enter,
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    s.type_text("please");
    s.frame("two lines typed")?;
    s.press(NamedKey::Enter, Modifiers::default());
    s.frame("enter sent, draft cleared")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(initial: &str, choice: &str, menu_only: &str) -> Result<(), ScenarioError> {
        let composer = Composer::new();
        let mut s = gui::Scenario::measuring(move || composer.view(true).into_element(), 800, 600, 1.0)?;
        s.settle()?;
        s.click_text(initial)?;
        s.settle()?;
        s.click_text(choice)?;
        s.settle()?;
        assert!(s.locate(menu_only).is_err(), "menu closed after selection");
        assert!(s.locate(choice).is_ok(), "closed trigger shows {choice}");
        assert!(s.locate(initial).is_err(), "closed trigger replaced {initial}");
        Ok(())
    }

    #[test]
    fn changing_attachments_keeps_the_draft_editor_mounted() -> Result<(), ScenarioError> {
        let composer = Composer::new();
        let (draft, files) = (composer.draft, composer.files);
        let mut scene = gui::Scenario::measuring(move || composer.view(true), 800, 600, 1.0)?;
        scene.settle()?;
        let editor = |scene: &gui::Scenario| {
            scene
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some("input-group-control"))
                .map(|n| n.id)
        };
        let original = editor(&scene).expect("draft editor");
        scene.act("attach", || {
            draft.set_text("Review the notes");
            files.set(vec!["notes.md".to_owned()]);
        });
        scene.settle()?;
        assert!(scene.locate("notes.md").is_ok());
        assert_eq!(editor(&scene), Some(original));
        scene.act("remove attachment", || files.set(Vec::new()));
        scene.settle()?;
        assert!(scene.locate("notes.md").is_err());
        assert_eq!(draft.text(), "Review the notes");
        assert_eq!(editor(&scene), Some(original));
        Ok(())
    }

    #[test]
    fn picked_model_becomes_the_closed_trigger_label() -> Result<(), ScenarioError> {
        pick("GPT-5", "Claude Sonnet 4.5", "OpenAI")
    }

    #[test]
    fn picked_effort_becomes_the_closed_trigger_label() -> Result<(), ScenarioError> {
        pick("Medium", "High", "Low")
    }
}
