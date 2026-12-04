//! Package info: zod moves to a new major with its dependency changes; then installing, added, a minor bump,
//! removed and a failed install with its fix.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::code::{DependencyChange, PackageDependency, PackageInfoProps, PackageState, package_info};
use crate::gallery::{click_named, example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let demo = package_info(
            PackageInfoProps::new("zod", Some("3.24.2"), Some("4.1.5"))
                .description(Some(
                    "TypeScript-first schema validation with static type inference.".to_owned(),
                ))
                .dependencies(vec![
                    PackageDependency::new("@zod/core", Some("0.11.6"), DependencyChange::Added),
                    PackageDependency::new("zod-validation-error", Some("4.0.1"), DependencyChange::Updated)
                        .from(Some("3.4.0".to_owned())),
                ])
                .license(Some("MIT".to_owned()))
                .size(Some(13_100))
                .href(Some("https://www.npmjs.com/package/zod".to_owned()))
                .command(Some("pnpm add zod@4.1.5".to_owned())),
        )
        .on_open_link(|_| {});
        let col = |a, b| {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .width(340.0)
                .child(a)
                .child(b)
        };
        let states = div()
            .display(Display::Flex)
            .gap(16.0)
            .align_items(Align::Start)
            .child(col(
                package_info(PackageInfoProps::new("sharp", None, Some("0.33.5")).state(PackageState::Installing)),
                package_info(PackageInfoProps::new("date-fns", None, Some("4.1.0")).license(Some("MIT".to_owned()))),
            ))
            .child(col(
                package_info(PackageInfoProps::new("next", Some("15.4.2"), Some("15.5.0"))),
                package_info(PackageInfoProps::new("moment", Some("2.30.1"), None)),
            ))
            .child(
                div().width(340.0).child(
                    package_info(
                        PackageInfoProps::new("canvas", None, Some("3.1.0"))
                            .state(PackageState::Failed)
                            .error(Some(
                                "node-gyp could not find cairo. Run brew install pkg-config cairo pango, then retry."
                                    .to_owned(),
                            )),
                    )
                    .on_retry(|| {}),
                ),
            );
        page_frame(
            "Package info",
            "A package change said in words, with its dependency changes behind a count.",
            [
                example("Package info", div().width(480.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Open the dependency changes.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "package-info-deps")?;
    s.frame("dependencies")?;
    Ok(())
}
