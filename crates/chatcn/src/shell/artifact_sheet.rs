//! An edge sheet for inspecting the current artifact.

use super::shell_parts::{binding, reactive};
use super::shell_parts::{col, control, modal, row};
use crate::read;
use gui::component::once::{component, use_model};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Element, IntoElement};
use gui::{FocusHandle, Key, NamedKey, text_bound};
use shadcn::SheetSide;

/// Configuration for artifact sheet.
#[non_exhaustive]
#[derive(Clone)]
pub struct ArtifactSheetProps {
    /// Whether the artifact is shown.
    pub open: Bind<bool>,
    /// Sheet heading.
    pub title: Value<String>,
    /// Secondary heading.
    pub subtitle: Value<String>,
    /// Leading icon.
    pub icon: Option<Element>,
    /// Header controls.
    pub actions: Option<Element>,
    /// Artifact body.
    pub content: Option<Element>,
    /// Focus target when the sheet closes.
    pub return_focus: Option<FocusHandle>,
    /// Content behind the sheet.
    pub children: Option<Element>,
    /// Grabber accessible name.
    pub grabber_label: Value<String>,
}

impl Default for ArtifactSheetProps {
    fn default() -> Self {
        Self {
            open: Bind::default_value(false),
            title: Value::Fixed("Artifact".into()),
            subtitle: Value::Fixed(String::new()),
            icon: None,
            actions: None,
            content: None,
            return_focus: None,
            children: None,
            grabber_label: Value::Fixed("Close artifact".into()),
        }
    }
}

impl ArtifactSheetProps {
    setters!(icon: Option<Element>, actions: Option<Element>, content: Option<Element>, return_focus: Option<FocusHandle>, children: Option<Element>);
    reactive!(title: String, subtitle: String, grabber_label: String);
    binding!(open, bool, open_model, default_open, on_open_change);
}

/// An edge sheet for inspecting the current artifact.
pub fn artifact_sheet(props: ArtifactSheetProps) -> Element {
    component(move || {
        let open = use_model(props.open);
        let c = crate::use_chatcn();
        let _return = gui::watch(
            move || open.get(),
            move |value, prior| {
                if *value == Some(false)
                    && *prior == Some(true)
                    && let Some(focus) = props.return_focus
                {
                    focus.focus();
                }
            },
        );
        let heading = text_bound(move || read(&props.title));
        let panel = shadcn::sheet(SheetSide::Bottom, heading, move |p| {
            p.named("artifact-sheet-panel")
                .background(move || c.get().surface)
                .max_height(pct(92.0))
                .overflow(Overflow::Scroll)
                .child(
                    control("artifact-sheet-grabber", move || read(&props.grabber_label))
                        .on_click(move |_| open.set(false))
                        .on_key_down(move |event| {
                            if event.key == Key::Named(NamedKey::ArrowDown) {
                                open.set(false);
                                true
                            } else {
                                false
                            }
                        }),
                )
                .description(text_bound(move || read(&props.subtitle)))
                .child(row(8.0).children(props.icon).children(props.actions))
                .child(col(8.0).padding(16.0).children(props.content))
        });
        col(0.0)
            .named("artifact-sheet")
            .children(props.children)
            .child(modal(panel, open))
    })
    .into_element()
}
