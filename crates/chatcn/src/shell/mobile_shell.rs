//! A mobile shell with a swipeable sidebar drawer.

use super::shell_parts::{binding, reactive};
use super::shell_parts::{col, control, modal};
use crate::read;
use gui::component::once::{component, use_model};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Element, IntoElement};
use gui::{DragPhase, Signal, text_bound};
use shadcn::SheetSide;

/// Origin allowed for a drawer-opening swipe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MobileShellSwipe {
    /// Start within the leading edge.
    #[default]
    Edge,
    /// Start anywhere on the screen.
    Anywhere,
}
/// Configuration for mobile shell.
#[non_exhaustive]
#[derive(Clone)]
pub struct MobileShellProps {
    /// Drawer contents.
    pub sidebar: Option<Element>,
    /// Main screen.
    pub children: Option<Element>,
    /// Drawer state.
    pub open: Bind<bool>,
    /// Drawer width as a fraction.
    pub width: Value<f32>,
    /// Where opening gestures may begin.
    pub swipe: Value<MobileShellSwipe>,
    /// Drawer title.
    pub label: Value<String>,
}

impl Default for MobileShellProps {
    fn default() -> Self {
        Self {
            sidebar: None,
            children: None,
            open: Bind::default_value(false),
            width: Value::Fixed(0.84),
            swipe: Value::Fixed(MobileShellSwipe::Edge),
            label: Value::Fixed("Sidebar".into()),
        }
    }
}

impl MobileShellProps {
    setters!(sidebar: Option<Element>, children: Option<Element>);
    reactive!(width: f32, swipe: MobileShellSwipe, label: String);
    binding!(open, bool, open_model, default_open, on_open_change);
}

/// A mobile shell with a swipeable sidebar drawer.
pub fn mobile_shell(props: MobileShellProps) -> Element {
    component(move || {
        let open = use_model(props.open);
        let start = Signal::new(None::<f32>);
        let drawer = shadcn::sheet(SheetSide::Left, text_bound(move || read(&props.label)), move |p| {
            p.named("mobile-shell-drawer")
                .width(move || pct(100.0 * read(&props.width).clamp(0.2, 1.0)))
                .max_width(Length::Auto)
                .child(
                    col(8.0)
                        .padding(12.0)
                        .children(props.sidebar)
                        .on_drag(move |e| match e.phase {
                            DragPhase::Start => start.set(Some(e.x)),
                            DragPhase::End => {
                                if start.get_untracked().is_some_and(|x| x - e.x >= 48.0) {
                                    open.set(false);
                                }
                                start.set(None);
                            }
                            DragPhase::Cancel => start.set(None),
                            DragPhase::Move => {}
                        }),
                )
        })
        .trigger(control("mobile-shell-toggle", || "Sidebar".into()));
        col(0.0)
            .named("mobile-shell")
            .on_drag(move |e| match e.phase {
                DragPhase::Start => start.set(
                    (!e.on_control && (read(&props.swipe) == MobileShellSwipe::Anywhere || e.x - e.bounds.x < 24.0))
                        .then_some(e.x),
                ),
                DragPhase::End => {
                    if start.get_untracked().is_some_and(|x| e.x - x >= 48.0) {
                        open.set(true);
                    }
                    start.set(None);
                }
                DragPhase::Cancel => start.set(None),
                DragPhase::Move => {}
            })
            .child(modal(drawer, open))
            .children(props.children)
    })
    .into_element()
}
