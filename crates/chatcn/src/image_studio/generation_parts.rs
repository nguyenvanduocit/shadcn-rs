use gui::{Callback, ImageSource, Signal, UseModel};
use shadcn::{DialogProps, ModalRoot};

use super::generation_metadata::ImageParameters;
use super::studio_parts::StudioStatus;

/// One output in the generation workflow.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StudioImage {
    /// Stable output id.
    pub id: String,
    /// Full-size decoded image.
    pub src: Option<ImageSource>,
    /// A smaller decoded preview.
    pub thumbnail: Option<ImageSource>,
    /// Image description.
    pub alt: String,
    /// Native width.
    pub width: u32,
    /// Native height.
    pub height: u32,
    /// Current render state.
    pub status: StudioStatus,
    /// Progress when known.
    pub progress: Option<f32>,
    /// Failure and recovery instructions.
    pub error: Option<String>,
    /// Generation parameters.
    pub parameters: Option<ImageParameters>,
}
impl StudioImage {
    /// Provide preview handling for studio image.
    pub(super) fn preview(&self) -> Option<ImageSource> {
        self.thumbnail.clone().or_else(|| self.src.clone())
    }
    /// Provide ready handling for studio image.
    pub(super) fn ready(&self) -> bool {
        self.status == StudioStatus::Ready && (self.src.is_some() || self.thumbnail.is_some())
    }
}

/// Completion of an application-owned action. It can be retained by the caller.
#[derive(Clone, Debug)]
pub struct StudioAnswer<T: 'static>(
    /// Delivers the host result while the requesting component is alive.
    pub(super) Callback<Result<T, String>>,
);
impl<T> StudioAnswer<T> {
    /// Deliver a success or a failure on the UI thread.
    pub fn finish(&self, result: Result<T, String>) {
        self.0.call(result);
    }
}

/// Provide modal handling for studio answer.
pub(super) fn modal(root: ModalRoot<DialogProps>, open: UseModel<bool>) -> ModalRoot<DialogProps> {
    let showing = move || open.get().unwrap_or_default();
    let signal = Signal::new(gui::untrack(showing));
    let _sync = gui::watch(showing, move |value, _| signal.set(*value));
    root.open(signal).on_open_change(move |value| {
        signal.set(gui::untrack(showing));
        open.set(value);
    })
}

/// Provide reorder handling for studio answer.
pub(super) fn reorder<T>(items: &mut Vec<T>, find: impl Fn(&T) -> bool, change: impl FnOnce(usize, usize) -> usize) {
    if let Some(from) = items.iter().position(find) {
        let last = items.len().saturating_sub(1);
        let to = change(from, last).min(last);
        if from != to {
            let moved = items.remove(from);
            items.insert(to, moved);
        }
    }
}

/// Provide hotkey scope handling for studio answer.
pub(super) fn hotkey_scope(scope: super::preference_pair::PreferenceHotkeys, global: bool) -> bool {
    use super::preference_pair::PreferenceHotkeys::{Global, Scoped};
    matches!((scope, global), (Global, true) | (Scoped, false))
}
