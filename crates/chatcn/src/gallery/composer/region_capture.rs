//! Region capture: an analyst drags over a chart in a dashboard frame and captures it into the message; then the
//! states (ready to drag, a region with its size, too small, blocked).

use std::rc::Rc;

use gui::component::{each, once};
use gui::prelude::*;
use gui::{Element, ImageSource, Pixels, Scenario, ScenarioError, Signal, div};

use crate::composer::{
    AttachmentProps, ComposerFile, PromptInputProps, RegionCaptureProps, RegionRect, attachment, attachment_list,
    prompt_input, region_capture,
};
use crate::gallery::{example, page_frame};

/// A dashboard frame, 640×360: a dark page, a header band and a bar chart.
pub fn frame_rgba() -> (u32, u32, Vec<u8>) {
    let (w, h) = (640_u32, 360_u32);
    let mut rgba = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let mut px = [24_u8, 24, 27, 255];
            if y < 36 {
                px = [36, 36, 40, 255];
            }
            if (60..340).contains(&y) && (40..600).contains(&x) {
                px = [30, 30, 34, 255];
                // Bars 40 px apart, 26 wide, of heights that step by 37 modulo 200.
                let dx = x.saturating_sub(40);
                let col = dx / 40;
                let height = col.saturating_mul(37).checked_rem(200).unwrap_or(0).saturating_add(40);
                if dx.checked_rem(40).unwrap_or(0) < 26 && y > 320_u32.saturating_sub(height) && y < 320 {
                    px = if col == 7 {
                        [239, 68, 68, 255]
                    } else {
                        [148, 163, 184, 255]
                    };
                }
            }
            rgba.extend_from_slice(&px);
        }
    }
    (w, h, rgba)
}

fn frame() -> (Option<ImageSource>, Option<Rc<Pixels>>) {
    let (w, h, rgba) = frame_rgba();
    (
        ImageSource::from_rgba(w, h, &rgba),
        Pixels::from_straight(w, h, &rgba).map(Rc::new),
    )
}

fn props() -> RegionCaptureProps {
    let (src, pixels) = frame();
    RegionCaptureProps {
        frame: src,
        pixels,
        ..RegionCaptureProps::default()
    }
    .alt("The billing dashboard".to_owned())
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let shots: Signal<Vec<(u32, ComposerFile)>> = Signal::new(Vec::new());
        let next = Signal::new(0_u32);
        let live = div()
            .width(560.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(region_capture(props().on_capture(move |r| {
                if let Some(img) = r.image {
                    let n = next.get_untracked();
                    next.set(n.saturating_add(1));
                    let name = format!("Region {}.png", n.saturating_add(1));
                    let bytes = u64::from(r.rect.width)
                        .saturating_mul(u64::from(r.rect.height))
                        .saturating_mul(4);
                    shots.update(|v| v.push((n, ComposerFile::new(name, "image/png", bytes).with_preview(img))));
                }
            })))
            .child(
                prompt_input(PromptInputProps::default().placeholder("Ask about this part\u{2026}")).attachments(
                    move || shots.with(|v| !v.is_empty()),
                    move || {
                        attachment_list(
                            None,
                            each(
                                move || shots.get(),
                                |(n, _)| *n,
                                move |row: gui::component::Row<(u32, ComposerFile), u32>| {
                                    gui::component::dynamic_view(
                                        move || row.with_item(|(_, f)| f.clone()),
                                        move |file: &ComposerFile| {
                                            let n = row.key();
                                            attachment(
                                                AttachmentProps::of(file)
                                                    .on_remove(move || shots.update(|v| v.retain(|(k, _)| *k != n))),
                                            )
                                        },
                                    )
                                },
                            ),
                        )
                    },
                ),
            );
        let states = div()
            .width(560.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(region_capture(props()).default_rect(Some(RegionRect::new(0.06, 0.25, 0.48, 0.55))))
            .child(region_capture(props()).default_rect(Some(RegionRect::new(0.4, 0.4, 0.02, 0.03))))
            .child(region_capture(
                props().error(Some(
                    "Screen capture was blocked. Allow screen sharing for this app in your system settings, then try \
                 again."
                        .to_owned(),
                )),
            ));
        page_frame(
            "Region capture",
            "Pick part of a screen frame: drag a selection with its size in frame pixels and capture it at full \
             resolution.",
            [
                example("Drag over the chart, then capture", live),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Draw a region on the first frame, nudge it by key, then capture.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    let (x, y) = crate::gallery::center_of(s, "region-capture-frame")?;
    s.drag((x - 120.0, y - 60.0), (x + 60.0, y + 50.0));
    s.settle()?;
    s.frame("selected")?;
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default().shift(true));
    s.settle()?;
    crate::gallery::click_named(s, "region-capture-capture")?;
    s.frame("captured")?;
    Ok(())
}
