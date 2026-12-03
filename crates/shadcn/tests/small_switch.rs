use gui::prelude::*;
use gui::{Scenario, ScenarioError};

#[test]
fn small_switch_tracks_the_preset_without_remounting() -> Result<(), ScenarioError> {
    let design = shadcn::use_design();
    design.set(shadcn::VEGA);
    let mut scene = Scenario::measuring(
        || {
            gui::div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .child(shadcn::switch().small(true))
                .into_element()
        },
        80,
        60,
        1.0,
    )?;
    scene.settle()?;
    let size = |s: &Scenario, name| {
        s.last().nodes.iter().find(|n| n.name == Some(name)).map(|n| {
            let b = n.bounds(gui::inspect::OUTSIDE);
            (b.width, b.height)
        })
    };
    assert_eq!(size(&scene, "switch"), Some((24.0, 14.0)));
    assert_eq!(size(&scene, "switch-thumb"), Some((12.0, 12.0)));
    let before = gui::component::stats();
    scene.act("switch preset", || {
        let mut next = shadcn::design::LYRA;
        next.parts.switch.track_small = [28.0, 16.0];
        next.parts.switch.thumb_small = [16.0, 12.0];
        design.set(next);
    });
    scene.settle()?;
    assert_eq!(size(&scene, "switch"), Some((28.0, 16.0)));
    assert_eq!(size(&scene, "switch-thumb"), Some((16.0, 12.0)));
    let after = gui::component::stats();
    assert_eq!((after.setups, after.unmounts), (before.setups, before.unmounts));
    Ok(())
}
