//! Attach bloom interaction.

use super::run_check::{icon_mark, note, pointer_motion, row};
use crate::primitives::menu::{menu, menu_content, menu_item, menu_trigger};
use gui::component::dynamic_view;
use gui::component::once;
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Side, Signal, text_bound};

/// Which side of the plus holds the options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AttachBloomSide {
    /// Above the plus.
    #[default]
    Top,
    /// Below the plus.
    Bottom,
}

/// One menu option.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttachBloomItem {
    /// Stable identity.
    pub id: String,
    /// Visible choice.
    pub label: String,
    /// Optional mark.
    pub icon: Option<Icon>,
    /// Optional secondary label.
    pub hint: Option<String>,
    /// Called on activation.
    pub on_select: Option<gui::Callback<()>>,
    /// Excluded from activation and roving focus.
    pub disabled: bool,
}
impl AttachBloomItem {
    /// A menu choice with an id and label.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ..Self::default()
        }
    }
    setters!(icon: Option<Icon>,hint: Option<String>,disabled: bool);
    /// Install its action.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn() + 'static) -> Self {
        self.on_select = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct AttachBloomProps {
    /// items setting.
    pub items: Vec<AttachBloomItem>,
    /// label setting.
    pub label: String,
    /// side setting.
    pub side: AttachBloomSide,
    /// open setting.
    pub open: Option<bool>,
    /// default open setting.
    pub default_open: bool,
    /// on open change setting.
    pub on_open_change: Option<gui::Callback<bool>>,
}
impl Default for AttachBloomProps {
    fn default() -> Self {
        Self {
            items: Default::default(),
            label: "Add files and more".into(),
            side: Default::default(),
            open: Default::default(),
            default_open: Default::default(),
            on_open_change: None,
        }
    }
}
impl AttachBloomProps {
    setters!(items: Vec<AttachBloomItem>, label: String, side: AttachBloomSide, open: Option<bool>, default_open: bool);
    /// Install the on open change callback.
    #[must_use]
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the attach bloom.
pub fn attach_bloom<M>(props: impl IntoValue<AttachBloomProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let opened = Signal::new(gui::untrack(|| p.with(|p| p.open.unwrap_or(p.default_open))));
        let externally = move || p.with(|p| p.open);
        let _sync = gui::watch(externally, move |value, _| {
            if let Some(value) = *value {
                opened.set(value);
            }
        });
        let _change = gui::watch(
            move || opened.get(),
            move |open, _| {
                if externally() == Some(*open) {
                    return;
                }
                if let Some(f) = source.now(|p| p.on_open_change.clone()) {
                    let _ = f.call(*open);
                }
                if let Some(value) = externally() {
                    opened.set(value);
                }
            },
        );
        let geometry = move || {
            p.with(|p| {
                (
                    p.side,
                    p.items.iter().map(|i| (i.id.clone(), i.disabled)).collect::<Vec<_>>(),
                    crate::motion::reduced(),
                )
            })
        };
        dynamic_view(geometry, move |(side, rows, reduced)| {
            let trigger = shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconSm)
                .named("attach-bloom-trigger")
                .aria_label(move || p.with(|p| p.label.clone()))
                .hit_slop(8.0)
                .child(
                    icon_mark(Icon::Plus, 18.0)
                        .rotate(move || if opened.get() { 45.0 } else { 0.0 })
                        .transition(move || {
                            if pointer_motion() {
                                Properties::TRANSFORM
                            } else {
                                Properties::NONE
                            }
                        })
                        .duration_ms(200.0)
                        .ease(crate::motion::EASE_OUT),
                );
            let mut content = menu_content()
                .side(match side {
                    AttachBloomSide::Top => Side::Top,
                    AttachBloomSide::Bottom => Side::Bottom,
                })
                .animation(if *reduced {
                    crate::motion::fade_in(crate::motion::FAST)
                } else {
                    gui::Animation::new(
                        vec![Keyframe::new(0.0, Pose::default().opacity(Some(0.0)).scale(Some(0.72)))],
                        0.30,
                        crate::motion::EASE_OUT,
                    )
                })
                .exit_animation(crate::motion::exit(0.20));
            for (id, disabled) in rows {
                let id = id.clone();
                let current = Signal::new(id.clone());
                let info = move || {
                    p.with(|p| {
                        p.items
                            .iter()
                            .find(|i| i.id == current.get())
                            .cloned()
                            .unwrap_or_default()
                    })
                };
                let option = menu_item(&id, shadcn::MenuItem::default().disabled(*disabled))
                    .child(
                        row()
                            .child(dynamic_view(
                                move || info().icon,
                                |mark| mark.map(|mark| icon_mark(mark, 16.0)),
                            ))
                            .child(text_bound(move || info().label))
                            .child(note(move || info().hint.unwrap_or_default())),
                    )
                    .on_select(move |_| {
                        if let Some(f) = source.now(|p| {
                            p.items
                                .iter()
                                .find(|i| i.id == current.get_untracked() && !i.disabled)
                                .and_then(|i| i.on_select.clone())
                        }) {
                            let _ = f.call(());
                        }
                    });
                content = content.child(option);
            }
            menu().open(opened).child(menu_trigger(trigger)).child(content)
        })
        .into_element()
    })
    .into_element()
}
