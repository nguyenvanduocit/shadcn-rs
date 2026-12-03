//! Spinner (`ui/spinner`): the `loader-circle` icon turning once a second
//! (`size-4 animate-spin`).

use gui::prelude::*;
use gui::{Animation, Icon, IconElement, icon};

/// A turning loader; resize it as Vue's `class` does, `spinner().size(24.0)`.
#[must_use]
pub fn spinner() -> IconElement {
    spinner_of(Icon::LoaderCircle)
}

/// A custom spinner: `glyph` turning as [`spinner`]'s does
/// (`<LoaderIcon class="size-4 animate-spin" />`).
#[must_use]
pub fn spinner_of(glyph: Icon) -> IconElement {
    icon(glyph).named("spinner").size(16.0).animation(Animation::spin())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spinner_keeps_its_default_and_accepts_an_explicit_size() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(
            || {
                gui::row(|row| {
                    row.hug(spinner());
                    row.hug(spinner().size(24.0).named("large-spinner"));
                })
                .provide_content(gui::ContentStyle::default().icon_size(Some(14.0)))
                .into_element()
            },
            100,
            40,
            1.0,
        )?;
        scene.frame("spinners in a compact icon context")?;
        for (name, size) in [("spinner", 16.0), ("large-spinner", 24.0)] {
            let node = scene
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some(name))
                .expect("spinner");
            let bounds = node.bounds(gui::inspect::OUTSIDE);
            assert_eq!((bounds.width, bounds.height), (size, size));
        }
        Ok(())
    }
}
