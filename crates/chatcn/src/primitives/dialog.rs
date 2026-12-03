//! chatcn's dialog: shadcn's dialog (focus scope, Escape, return focus, scrim) on the chatcn card surface, sized
//! by [`DialogSize`], growing from 0.96 at the centre over 220 ms and leaving at 0.98, never sliding.

use shadcn::{DialogProps, ModalPanel, ModalRoot, ModalTitle};

use gui::prelude::*;

use crate::motion;
use crate::theme::use_chatcn;

/// The dialog's width.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DialogSize {
    /// 384 px: confirmations.
    Sm,
    /// 448 px.
    #[default]
    Md,
    /// 512 px.
    Lg,
    /// 640 px.
    Xl,
    /// The window less a margin.
    Full,
}

impl DialogSize {
    /// Its largest width, in pixels; `None` for [`Self::Full`].
    #[must_use]
    pub const fn max_width(self) -> Option<f32> {
        match self {
            Self::Sm => Some(384.0),
            Self::Md => Some(448.0),
            Self::Lg => Some(512.0),
            Self::Xl => Some(640.0),
            Self::Full => None,
        }
    }
}

/// A dialog of `size` titled `title`; `make` fills its panel (`|p| p.description(…).footer(…)`). Everything
/// [`ModalRoot`] offers (`trigger`, `open`, `default_open`, `on_open_change`, `modal`) applies.
pub fn dialog(
    size: DialogSize,
    title: impl Into<ModalTitle>,
    make: impl for<'s> FnOnce(ModalPanel<'s, DialogProps>) -> ModalPanel<'s, DialogProps>,
) -> ModalRoot<DialogProps> {
    shadcn::dialog(title, move |panel| make(look(panel, size)))
}

/// The chatcn look on a shadcn dialog panel, before the caller's own styles.
fn look(panel: ModalPanel<'_, DialogProps>, size: DialogSize) -> ModalPanel<'_, DialogProps> {
    let c = use_chatcn();
    let theme = c.shadcn();
    let panel = panel
        .background(move || c.get().card)
        .text_color(move || c.get().fg)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.xl)
        .shadow(move || theme.shadow(shadcn::theme::ShadowStep::Xl))
        .animation(motion::enter(motion::DIALOG))
        .exit_animation(motion::exit(motion::exit_of(motion::DIALOG)));
    match size.max_width() {
        Some(w) => panel.max_width(w),
        None => panel.max_width(Length::Auto),
    }
}
