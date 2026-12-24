//! Frame-by-frame checks on the gallery's real roots.
#![cfg(debug_assertions)]

use super::{Page, pages};
use gui::{Modifiers, NamedKey, Scenario, testing::MotionCheck};

fn ticks(scene: &mut Scenario, page: &str, interaction: &str, seed: u64, count: u64) -> Result<(), String> {
    let start = gui::clock::current_nanos();
    let mut check = MotionCheck::new(page, interaction, seed);
    let duration = count.saturating_mul(1_000_000_000) / 60;
    let deadline = scene
        .motion_deadline()
        .map_or(150_000_000, |end| end.saturating_sub(start));
    // The caller schedules another input at the end of this window (for
    // example re-entry during exit). Never advance past that input.
    for offset in MotionCheck::sample_times(duration, deadline, seed)
        .into_iter()
        .take_while(|&at| at <= duration)
    {
        scene.check_motion_tick(&mut check, start.saturating_add(offset))?;
    }
    Ok(())
}

fn center(scene: &Scenario, name: &str) -> Result<(f32, f32), String> {
    let n = scene
        .last()
        .walk()
        .find(|n| n.name == Some(name))
        .ok_or_else(|| format!("missing {name}"))?;
    let b = n.bounds(gui::inspect::OUTSIDE);
    Ok((b.x + b.width / 2.0, b.y + b.height / 2.0))
}

fn walk(page: &Page, seed: u64) -> Result<(), Box<dyn std::error::Error>> {
    let mut s = Scenario::measuring(page.scenario_root(), 960, 640, 1.0)?;
    s.play_motion();
    s.settle()?;
    let label = match page.name {
        "accordion" => "What is your return policy?",
        "alert-dialog" => "Show Dialog",
        "dialog" => "Open Dialog",
        "sheet" | "dropdown-menu" => "Open",
        "drawer" => "Open Drawer",
        "popover" => "Open popover",
        "select" => "Select a fruit",
        "menubar" => "File",
        "combobox" => "Select framework...",
        "tabs" => "Analytics",
        _ => "",
    };
    if !label.is_empty() {
        s.click_text(label)?;
    } else {
        match page.name {
            "context-menu" => {
                let (x, y) = s.locate("Right click here")?;
                s.secondary_click(x, y);
            }
            "tooltip" | "hover-card" | "navigation-menu" => {
                let trigger = match page.name {
                    "tooltip" => "Hover",
                    "hover-card" => "Hover Here",
                    _ => "Getting started",
                };
                let (x, y) = s.locate(trigger)?;
                s.hover(x, y);
                if page.name == "tooltip" {
                    s.wait(std::time::Duration::from_millis(500));
                }
            }
            "sonner" => hover_sonner(&mut s, seed)?,
            "switch" | "carousel" => {
                let (x, y) = center(
                    &s,
                    if page.name == "carousel" {
                        "carousel-next"
                    } else {
                        "switch"
                    },
                )?;
                s.click(x, y);
            }
            "collapsible" => {
                let (_, y) = s.locate("Order #4189")?;
                s.click(350.0, y);
            }
            _ => {
                let hits = &s.compositor().committed().compositing.hits;
                let points: Vec<_> = hits
                    .iter()
                    .rev()
                    .map(|h| h.rect)
                    .filter(|r| r.width > 0.0 && r.height > 0.0 && r.y >= 0.0 && r.bottom() < 640.0)
                    .map(|r| (r.x + r.width / 2.0, r.y + r.height / 2.0))
                    .collect();
                if let Some(&(x, y)) = points.get(gui::testing::Rng::new(seed).index(points.len())) {
                    s.hover(x, y);
                }
                s.settle()?;
                let count = if s.motion_deadline().is_some() { 24 } else { 4 };
                ticks(&mut s, page.name, "hover", seed, count)?;
                s.leave();
                s.settle()?;
                ticks(&mut s, page.name, "leave", seed, count)?;
                return Ok(());
            }
        }
    }
    s.settle()?;
    ticks(
        &mut s,
        page.name,
        "enter",
        seed,
        if matches!(page.name, "tooltip" | "hover-card") {
            60
        } else {
            32
        },
    )?;
    s.leave();
    s.press(NamedKey::Escape, Modifiers::default());
    s.settle()?;
    ticks(&mut s, page.name, "exit", seed, 32)?;
    if matches!(page.name, "dropdown-menu" | "dialog" | "alert-dialog" | "drawer") {
        s.click_text(label)?;
        s.settle()?;
        ticks(&mut s, page.name, "reopen", seed, 6)?;
        s.press(NamedKey::Escape, Modifiers::default());
        s.settle()?;
        ticks(&mut s, page.name, "partial-exit", seed, 4)?;
        s.click_text(label)?;
        s.settle()?;
        ticks(&mut s, page.name, "reenter-during-exit", seed, 12)?;
    }
    if page.name == "sonner" {
        let (x, y) = center(&s, "toaster")?;
        s.hover(x, y);
        s.settle()?;
        ticks(&mut s, page.name, "expand", seed, 6)?;
        s.leave();
        s.settle()?;
        ticks(&mut s, page.name, "partial-collapse", seed, 4)?;
        s.hover(x, y);
        s.settle()?;
        ticks(&mut s, page.name, "reenter-during-collapse", seed, 32)?;
    }
    if page.name == "tabs" {
        s.resize(800, 600)?;
        s.settle()?;
        ticks(&mut s, page.name, "resize", seed, 4)?;
    }
    Ok(())
}

#[test]
fn field_detect_class20_gallery_interactions() -> Result<(), Box<dyn std::error::Error>> {
    for (page, trigger) in [
        ("tabs", "Analytics"),
        ("select", "Select a fruit"),
        ("accordion", "What is your return policy?"),
    ] {
        let page = pages::ALL.iter().find(|p| p.name == page).ok_or("missing page")?;
        let mut scene = Scenario::measuring(page.scenario_root(), 960, 640, 1.0)?;
        scene.settle()?;
        scene.click_text(trigger)?;
        for _ in 0..4 {
            let r = scene.frame("ordinary gallery input")?;
            let bytes = r.record.encode();
            assert_eq!(
                &bytes[256..260],
                &[0; 4],
                "{} frame {} causes {} layout {} recorded {}",
                page.name,
                r.number,
                r.record.cause_bits(),
                r.layout.misses,
                r.paint.recorded
            );
        }
    }
    Ok(())
}

#[test]
fn motion_check_sonner_hover() -> Result<(), Box<dyn std::error::Error>> {
    let page = pages::ALL
        .iter()
        .find(|p| p.name == "sonner")
        .ok_or("missing Sonner page")?;
    let mut s = Scenario::measuring(page.scenario_root(), 960, 640, 1.0)?;
    s.play_motion();
    s.settle()?;
    hover_sonner(&mut s, 17)
}

fn hover_sonner(s: &mut Scenario, seed: u64) -> Result<(), Box<dyn std::error::Error>> {
    for label in ["Show Toast", "Success", "Info"] {
        s.click_text(label)?;
        s.settle()?;
    }
    s.wait(std::time::Duration::from_millis(450));
    s.settle()?;
    let at = gui::clock::current_nanos();
    let mut check = MotionCheck::new("sonner", "hover-stack", seed);
    check.expect_start(at, s.shot(false)?);
    let (x, y) = center(s, "toaster")?;
    s.hover(x, y);
    s.settle()?;
    s.check_motion_tick(&mut check, at)?;
    Ok(())
}

#[test]
fn motion_check_docs_pages() {
    let mut failures = Vec::new();
    let selected = std::env::var("MOTION_CHECK_PAGE").ok();
    let mut ran = 0_usize;
    for page in pages::ALL {
        if selected.as_deref().is_some_and(|name| page.name != name) {
            continue;
        }
        ran = ran.saturating_add(1);
        if let Err(error) = walk(page, 17) {
            eprintln!("{}: {error}", page.name);
            failures.push(format!("{}: {error}", page.name));
        }
    }
    assert!(ran > 0, "unrecognized page {selected:?}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

macro_rules! engine_regression {
    ($name:ident, $page:literal) => {
        #[test]
        fn $name() -> Result<(), Box<dyn std::error::Error>> {
            let page = pages::ALL
                .iter()
                .find(|p| p.name == $page)
                .ok_or("missing gallery page")?;
            walk(page, 17)
        }
    };
}
mod motion_check_overlay {
    use super::*;

    engine_regression!(motion_check_alert_dialog_endpoint, "alert-dialog");
    engine_regression!(motion_check_dialog_endpoint, "dialog");
    engine_regression!(motion_check_drawer_effect_region, "drawer");
    engine_regression!(motion_check_sonner_endpoint, "sonner");
    engine_regression!(motion_check_sheet, "sheet");
    engine_regression!(motion_check_popover, "popover");
    engine_regression!(motion_check_dropdown_menu, "dropdown-menu");
    engine_regression!(motion_check_hover_card, "hover-card");
}
