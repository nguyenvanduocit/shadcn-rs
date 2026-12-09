//! Tool toggle interaction.

use super::run_check::{icon_mark, pointer_motion, row, toggled};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Signal, text_bound};

/// The acting glyph and its selected tone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolToggleGlyph {
    /// Globe.
    #[default]
    Search,
    /// Picture.
    Image,
    /// Code brackets.
    Code,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ToolToggleProps {
    /// label setting.
    pub label: String,
    /// glyph setting.
    pub glyph: ToolToggleGlyph,
    /// icon setting.
    pub icon: Option<Icon>,
    /// pressed setting.
    pub pressed: Option<bool>,
    /// default pressed setting.
    pub default_pressed: bool,
    /// on pressed change setting.
    pub on_pressed_change: Option<gui::Callback<bool>>,
}
impl Default for ToolToggleProps {
    fn default() -> Self {
        Self {
            label: "Search".into(),
            glyph: Default::default(),
            icon: Default::default(),
            pressed: Default::default(),
            default_pressed: Default::default(),
            on_pressed_change: None,
        }
    }
}
impl ToolToggleProps {
    setters!(label: String, glyph: ToolToggleGlyph, icon: Option<Icon>, pressed: Option<bool>, default_pressed: bool);
    /// Install the on pressed change callback.
    #[must_use]
    pub fn on_pressed_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_pressed_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the tool toggle.
pub fn tool_toggle<M>(props: impl IntoValue<ToolToggleProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let own = Signal::new(gui::untrack(|| p.with(|p| p.default_pressed)));
        let on = move || p.with(|p| p.pressed).unwrap_or_else(|| own.get());
        let c = crate::use_chatcn();
        let animate = Signal::new(false);
        let _watch = gui::watch(on, move |_, _| animate.set(pointer_motion()));
        let toggle = move || {
            let next = !on();
            if source.now(|p| p.pressed.is_none()) {
                own.set(next);
            }
            if let Some(f) = source.now(|p| p.on_pressed_change.clone()) {
                let _ = f.call(next);
            }
        };
        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
            .named("tool-toggle")
            .aria_label(move || p.with(|p| p.label.clone()))
            .aria_pressed(move || toggled(on()))
            .hit_slop(8.0)
            .background(move || {
                on().then(|| {
                    p.with(|p| match p.glyph {
                        ToolToggleGlyph::Search => c.get().status.blue.bg,
                        ToolToggleGlyph::Image => c.get().status.purple.bg,
                        ToolToggleGlyph::Code => c.get().status.green.bg,
                    })
                })
            })
            .on_click(move |_| toggle())
            .child(
                row()
                    .child(dynamic_view(
                        move || (on(), p.with(|p| (p.glyph, p.icon))),
                        move |(on, (glyph, custom))| {
                            let mark = custom.unwrap_or(match glyph {
                                ToolToggleGlyph::Search => Icon::Globe,
                                ToolToggleGlyph::Image => Icon::Image,
                                ToolToggleGlyph::Code => Icon::Code2,
                            });
                            let el = icon_mark(mark, 16.0);
                            if !gui::untrack(|| animate.get()) || !*on {
                                return el;
                            }
                            let pose = if custom.is_some() {
                                Pose::default().rotate(Some(-90.0))
                            } else {
                                match glyph {
                                    ToolToggleGlyph::Search => Pose::default().rotate(Some(-360.0)),
                                    ToolToggleGlyph::Image => {
                                        Pose::default().translate_y(Some(Calc::px(5.0))).opacity(Some(0.5))
                                    }
                                    ToolToggleGlyph::Code => Pose::default().scale(Some(0.68)),
                                }
                            };
                            el.animation(gui::Animation::new(
                                vec![Keyframe::new(0.0, pose)],
                                crate::motion::DISCLOSE,
                                crate::motion::EASE_OUT,
                            ))
                        },
                    ))
                    .child(show(on, move || {
                        let label = text_bound(move || p.with(|p| p.label.clone()));
                        if gui::untrack(|| animate.get()) {
                            label.animation(crate::motion::fade_in(crate::motion::DISCLOSE))
                        } else {
                            label
                        }
                    })),
            )
            .into_element()
    })
    .into_element()
}
