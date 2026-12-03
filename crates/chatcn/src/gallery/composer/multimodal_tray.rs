//! Multimodal tray: a café owner adds a counter photo, a voice note and a price list, then the states (nothing
//! attached, one of each, uploading and failed, an input unavailable on a phone, streaming, disabled) and the
//! sketch pad.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, ImageSource, Scenario, ScenarioError, Signal, div};

use crate::composer::{
    AttachmentStatus, MultimodalTrayProps, PromptInputProps, SendStatus, TrayItem, TrayItemKind, TrayKind,
    multimodal_tray,
};
use crate::gallery::{example, page_frame};

/// A small synthetic photo: warm bands, `seed` shifting the hue.
pub fn photo(seed: u8) -> Option<ImageSource> {
    let (w, h) = (56_u32, 56_u32);
    let mut rgba = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let band = u8::try_from((y / 7) % 4).unwrap_or(0);
            let shade = u8::try_from(x.saturating_mul(2)).unwrap_or(0);
            rgba.extend_from_slice(&[
                120_u8.wrapping_add(seed).wrapping_add(band.saturating_mul(20)),
                80_u8.wrapping_add(shade / 2),
                50_u8.wrapping_add(band.saturating_mul(10)),
                255,
            ]);
        }
    }
    ImageSource::from_rgba(w, h, &rgba)
}

fn peaks() -> Vec<u8> {
    (0..40_u32)
        .map(|i| u8::try_from((i.saturating_mul(53) % 200).saturating_add(30)).unwrap_or(0))
        .collect()
}

/// One of each kind.
pub fn one_of_each() -> Vec<TrayItem> {
    vec![
        TrayItem::new("photo", TrayItemKind::Photo, "counter.jpg").preview(photo(0)),
        TrayItem::new("sketch", TrayItemKind::Sketch, "Sketch.png").preview(photo(90)),
        TrayItem::new("voice", TrayItemKind::Voice, "Voice note")
            .duration(Some(Duration::from_secs(12)))
            .peaks(peaks()),
        TrayItem::new("prices", TrayItemKind::File, "Autumn prices 2026.xlsx")
            .size(Some(18_400))
            .media_type("application/vnd.ms-excel".to_owned()),
    ]
}

fn composer(placeholder: bool) -> PromptInputProps {
    if placeholder {
        PromptInputProps::default().placeholder("Ask anything, or add a photo, screen or sketch\u{2026}")
    } else {
        PromptInputProps::default()
    }
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let items = Signal::new(Vec::<TrayItem>::new());
        let next = Signal::new(0_u32);
        let demo = div().width(620.0).padding_top(110.0).child(
            multimodal_tray(MultimodalTrayProps::default().on_pick(move |kind| {
                let n = next.get_untracked();
                next.set(n.saturating_add(1));
                let item = match kind {
                    TrayKind::Camera => {
                        TrayItem::new(format!("p{n}"), TrayItemKind::Photo, "counter.jpg").preview(photo(0))
                    }
                    TrayKind::Screen => {
                        TrayItem::new(format!("s{n}"), TrayItemKind::Screen, "Screen.png").preview(photo(60))
                    }
                    TrayKind::Voice => TrayItem::new(format!("v{n}"), TrayItemKind::Voice, "Voice note")
                        .duration(Some(Duration::from_secs(12)))
                        .peaks(peaks()),
                    TrayKind::File | TrayKind::Sketch => {
                        TrayItem::new(format!("f{n}"), TrayItemKind::File, "Autumn prices 2026.xlsx").size(Some(18_400))
                    }
                };
                items.update(|v| v.push(item));
            }))
            .items(items),
        );
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .width(620.0)
            .child(multimodal_tray(MultimodalTrayProps::default()))
            .child(
                multimodal_tray(MultimodalTrayProps::default())
                    .default_items(one_of_each())
                    .default_value("Redo the chalkboard menu for autumn with these prices."),
            )
            .child(multimodal_tray(MultimodalTrayProps::default()).default_items(vec![
                    TrayItem::new("up", TrayItemKind::Photo, "menu-board.jpg")
                        .preview(photo(30))
                        .status(AttachmentStatus::Uploading)
                        .progress(0.4),
                    TrayItem::new("bad", TrayItemKind::File, "Supplier invoice October.pdf")
                        .status(AttachmentStatus::Error)
                        .error(Some("Over 20 MB. Export a smaller copy.".to_owned())),
                ]))
            .child(multimodal_tray(MultimodalTrayProps::default().unavailable(vec![(
                TrayKind::Screen,
                "Screen capture is not available on this phone".to_owned(),
            )])))
            .child(
                multimodal_tray(MultimodalTrayProps::default().input(composer(true).status(SendStatus::Streaming)))
                    .default_items(vec![
                        TrayItem::new("p", TrayItemKind::Photo, "counter.jpg").preview(photo(0)),
                    ]),
            )
            .child(multimodal_tray(
                MultimodalTrayProps::default().input(composer(true).disabled(true)),
            ));
        let sketch = div().width(620.0).padding_top(280.0).child(multimodal_tray(
            MultimodalTrayProps::default().default_sketch(vec![
                vec![(120, 30), (180, 22), (240, 30)],
                vec![(40, 70), (160, 66)],
                vec![(200, 68), (320, 70)],
                vec![(40, 100), (140, 98)],
                vec![(200, 100), (300, 98)],
                vec![(60, 140), (300, 138), (306, 170), (60, 176), (56, 142)],
            ]),
        ));
        page_frame(
            "Multimodal tray",
            "Camera, screen, file, voice and a sketch pad in one tray; everything attached sits above the text.",
            [
                example("A counter photo, a voice note and a price list", demo),
                example("States", states),
                example("Sketch pad", sketch),
            ],
        )
    })
    .into_element()
}

/// Open the tray, take a photo and a voice note, then open the sketch pad of the last example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "multimodal-tray-plus")?;
    s.frame("open")?;
    crate::gallery::click_named(s, "multimodal-tray-input")?;
    s.wait(Duration::from_millis(200));
    s.frame("photo")?;
    let pluses: Vec<(f32, f32)> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("multimodal-tray-plus"))
        .map(|n| {
            let b = n.bounds(gui::inspect::OUTSIDE);
            (b.x + b.width / 2.0, b.y + b.height / 2.0)
        })
        .collect();
    if let Some(&(x, y)) = pluses.last() {
        s.click(x, y);
        s.settle()?;
        s.press(gui::NamedKey::End, gui::Modifiers::default());
        s.settle()?;
        s.press(gui::NamedKey::Enter, gui::Modifiers::default());
        s.settle()?;
    }
    s.frame("sketch")?;
    Ok(())
}
