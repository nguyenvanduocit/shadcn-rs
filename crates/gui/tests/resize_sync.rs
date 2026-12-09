//! The presentation referee reads texture pixels and independent OS state.
#![expect(clippy::expect_used, reason = "a missing fixture frame fails the test")]

use gui::image::Pixels;
use gui::prelude::*;
use gui::testing::{ResizeVariant, VirtualFault, VirtualWindow};
use gui::{Color, Element, div};
use std::time::Duration;

const BACKGROUND: [u8; 4] = [12, 23, 34, 255];

fn size(image: &Pixels) -> (u32, u32) {
    (image.width(), image.height())
}

fn check_composite(
    window: (u32, u32),
    shown: Option<&Pixels>,
    cold: &Pixels,
    fallback: bool,
) -> Result<(), &'static str> {
    let shown = shown.ok_or("no frame joined the resize transaction")?;
    if size(shown) != window {
        return Err("texture has the wrong dimensions");
    }
    if !fallback && size(cold) != window {
        return Err("cold rebuild has the wrong dimensions");
    }
    for y in 0..window.1 {
        for x in 0..window.0 {
            let actual = shown.pixel(x, y).ok_or("missing presented pixel")?;
            let expected = cold.pixel(x, y).unwrap_or(BACKGROUND);
            if actual.into_iter().zip(expected).any(|(a, b)| a.abs_diff(b) > 1) {
                return Err("presented pixels differ from the cold rebuild");
            }
        }
    }
    Ok(())
}

#[test]
fn resize_sync_referee_rejects_each_broken_composite() {
    let mut old = Pixels::new(1, 1).expect("old canvas");
    let mut exact = Pixels::new(2, 1).expect("new canvas");
    let mut padded = exact.clone();
    old.fill([255, 0, 0, 255]);
    exact.fill([0, 255, 0, 255]);
    padded.data_mut().copy_from_slice(&[255, 0, 0, 255, 12, 23, 34, 255]);
    let mut scaled = exact.clone();
    scaled.fill([255, 0, 0, 255]);
    let window = (2, 1);
    assert_eq!(check_composite(window, Some(&exact), &exact, false), Ok(()));
    assert_eq!(check_composite(window, Some(&padded), &old, true), Ok(()));
    assert!(
        check_composite(window, Some(&padded), &exact, false).is_err(),
        "no hold"
    );
    assert!(
        check_composite(window, Some(&scaled), &old, true).is_err(),
        "scaled blit"
    );
    assert!(check_composite(window, None, &exact, false).is_err(), "no transaction");
    assert!(
        check_composite(window, Some(&old), &exact, false).is_err(),
        "render-thread present missed the OS transaction"
    );
}

const INTERVAL: Duration = Duration::from_nanos(16_666_667);
const TEST_TIMEOUT: Duration = Duration::from_secs(8);

#[test]
fn reversed_drag_keeps_exact_pixels() {
    let a = (64, 64);
    let b = (128, 64);
    let mut window = VirtualWindow::start(
        || {
            Box::new(|| {
                div()
                    .size(pct(100.0))
                    .background(Color::BLACK)
                    .child(div().width(pct(50.0)).height(pct(100.0)).background(Color::WHITE))
                    .into_element()
            })
        },
        a,
        1.0,
        INTERVAL,
    )
    .unwrap();
    let expected = window.wait_exact(a, TEST_TIMEOUT).unwrap().pixel(48, 20);
    let release_b = window.hold_next_layout(TEST_TIMEOUT).unwrap();
    let _hold_a = window.hold_next_layout(TEST_TIMEOUT).unwrap();
    assert_eq!(window.resize(b, 1.0), None);
    window.resize(a, 1.0);
    window.wait_exact(a, TEST_TIMEOUT).unwrap();
    release_b.send(()).unwrap();
    let deadline = gui::clock::current_time().saturating_add(Duration::from_millis(500));
    while gui::clock::current_time() < deadline {
        assert_eq!(window.visible_pixels().unwrap().pixel(48, 20), expected);
        std::thread::yield_now();
    }
}

fn page() -> Element {
    div()
        .size(pct(100.0))
        .background(Color::hex(0x0c1722))
        .child(div().width(pct(50.0)).height(pct(50.0)).background(Color::WHITE))
        .child(
            div()
                .position(Position::Absolute)
                .bottom(2.0)
                .right(2.0)
                .height(4.0)
                .width(6.0)
                .background(Color::BLACK),
        )
        .into_element()
}

fn cold(physical: (u32, u32), scale: u16) -> Pixels {
    // Scenario clocks are scripted. Keep that clock off the platform
    // thread, whose condvar measures a real display interval.
    std::thread::spawn(move || {
        let scale_int = u32::from(scale);
        let mut scenario = gui::Scenario::measuring(
            page,
            physical.0.checked_div(scale_int).expect("nonzero scale"),
            physical.1.checked_div(scale_int).expect("nonzero scale"),
            f32::from(scale),
        )
        .expect("independent cold mount");
        scenario.frame("cold viewport").expect("cold layout");
        scenario.shot(false).expect("cold pixels")
    })
    .join()
    .expect("cold thread")
}

#[test]
fn resize_sync_seeded_matches_fresh_scenario() {
    gui::testing::run_seeded(2, &[], |seed| {
        let mut rng = gui::testing::Rng::new(seed);
        let initial = (64, 64);
        let mut window = VirtualWindow::start(|| Box::new(page), initial, 1.0, INTERVAL).expect("virtual window");
        window.wait_exact(initial, TEST_TIMEOUT).expect("first frame");
        window.take_presents();
        let mut previous = initial;
        let mut joined_any = false;
        for step in 0..8 {
            let w = 36_u32.saturating_add(u32::try_from(rng.below(50)).expect("small") << 1);
            let h = 40_u32.saturating_add(u32::try_from(rng.below(30)).expect("small") << 1);
            let next = if step == 4 { previous } else { (w, h) };
            let scale = if step < 4 { 1 } else { 2 };
            let joined = window.resize(next, f32::from(scale));
            let expected = cold(next, scale);
            if joined.is_some() {
                joined_any = true;
                assert_eq!(joined, Some(next));
                let composite = window.composite_pixels().expect("committed drawable");
                assert_eq!(check_composite(next, Some(&composite), &expected, false), Ok(()));
            }
            let exact = window.wait_exact(next, TEST_TIMEOUT).expect("matching frame");
            assert_eq!(
                check_composite(next, Some(&exact), &expected, false),
                Ok(()),
                "seed {seed} step {step}"
            );
            let presents = window.take_presents();
            assert!(presents.iter().all(|p| p.window == p.texture), "{presents:?}");
            previous = next;
        }
        assert!(joined_any, "seed {seed} never joined a resize transaction");
    });
}

#[test]
fn resize_sync_timeout_pins_then_expose_survives() {
    let initial = (64, 64);
    let next = (108, 84);
    let old = cold(initial, 1);
    let mut window = VirtualWindow::start(|| Box::new(page), initial, 1.0, INTERVAL).expect("virtual window");
    window.wait_exact(initial, TEST_TIMEOUT).expect("first frame");
    window.take_presents();
    let release = window
        .hold_next_layout(Duration::from_millis(170))
        .expect("hold the UI");
    assert_eq!(window.resize(next, 1.0), None);
    let pinned = window.composite_pixels().expect("previous drawable remains visible");
    assert_eq!(pinned, old);
    window.expose();
    let fallback = window.wait_fallback(next, TEST_TIMEOUT).expect("fallback present");
    assert_eq!(check_composite(next, Some(&fallback), &old, true), Ok(()));
    release.send(()).ok();
    let exact = window.wait_exact(next, TEST_TIMEOUT).expect("matching frame");
    assert_eq!(check_composite(next, Some(&exact), &cold(next, 1), false), Ok(()));
}

#[test]
fn resize_sync_referee_detects_wrong_presenter_and_missing_transaction() {
    let initial = (64, 64);
    let next = (96, 80);
    let expected = cold(next, 1);
    for variant in [ResizeVariant::NoTransaction, ResizeVariant::RenderPresents] {
        let mut window = VirtualWindow::start(|| Box::new(page), initial, 1.0, INTERVAL).expect("virtual window");
        window.wait_exact(initial, TEST_TIMEOUT).expect("first frame");
        window.break_resize(variant);
        assert_eq!(window.resize(next, 1.0), None);
        assert!(
            check_composite(next, window.composite_pixels().as_ref(), &expected, false).is_err(),
            "{variant:?}"
        );
        window.wait_exact(next, TEST_TIMEOUT).expect("later exact present");
    }
}

#[test]
fn resize_sync_render_panic_and_occlusion_release_the_waiter() {
    let initial = (64, 64);
    let next = (92, 76);
    let mut window = VirtualWindow::start(|| Box::new(page), initial, 1.0, INTERVAL).expect("virtual window");
    window.wait_exact(initial, TEST_TIMEOUT).expect("first frame");
    window.visible(false);
    assert_eq!(window.resize(next, 1.0), None);
    assert_eq!(size(&window.composite_pixels().expect("pinned while hidden")), initial);
    window.visible(true);
    window.wait_exact(next, TEST_TIMEOUT).expect("exact frame after reveal");
    window.fault(VirtualFault::RenderPanic);
    let final_size = (100, 90);
    window.resize(final_size, 1.0);
    let exact = window
        .wait_exact(final_size, TEST_TIMEOUT)
        .expect("exact frame after recovery");
    assert_eq!(
        check_composite(final_size, Some(&exact), &cold(final_size, 1), false),
        Ok(())
    );
}

#[test]
fn resize_sync_ui_panic_leaves_a_fallback_and_allows_close() {
    let initial = (64, 64);
    let next = (110, 88);
    let old = cold(initial, 1);
    let mut window = VirtualWindow::start(|| Box::new(page), initial, 1.0, INTERVAL).expect("virtual window");
    window.wait_exact(initial, TEST_TIMEOUT).expect("first frame");
    window.panic_next_layout();
    assert_eq!(window.resize(next, 1.0), None);
    let fallback = window
        .wait_fallback(next, TEST_TIMEOUT)
        .expect("fallback after UI panic");
    assert_eq!(check_composite(next, Some(&fallback), &old, true), Ok(()));
    drop(window);
}

#[test]
fn resize_sync_surface_and_device_recovery_converge() {
    let mut current = (64, 64);
    let mut window = VirtualWindow::start(|| Box::new(page), current, 1.0, INTERVAL).expect("virtual window");
    window.wait_exact(current, TEST_TIMEOUT).expect("first frame");
    for fault in [
        VirtualFault::Outdated,
        VirtualFault::LostSurface,
        VirtualFault::LostDevice,
        VirtualFault::Timeout,
    ] {
        window.fault(fault);
        current.0 = current.0.saturating_add(8);
        current.1 = current.1.saturating_add(4);
        window.resize(current, 1.0);
        let exact = window
            .wait_exact(current, TEST_TIMEOUT)
            .expect("matching frame after fault");
        assert_eq!(
            check_composite(current, Some(&exact), &cold(current, 1), false),
            Ok(()),
            "{fault:?}"
        );
    }
}

#[test]
fn resize_sync_latest_size_wins_after_an_overrun() {
    let initial = (64, 64);
    let superseded = (96, 80);
    let latest = (80, 100);
    let mut window = VirtualWindow::start(|| Box::new(page), initial, 1.0, INTERVAL).expect("virtual window");
    window.wait_exact(initial, TEST_TIMEOUT).expect("first frame");
    window.take_presents();
    let release = window
        .hold_next_layout(Duration::from_secs(2))
        .expect("hold the next layout");
    assert_eq!(window.resize(superseded, 1.0), None);
    assert_eq!(window.resize(latest, 1.0), None);
    release.send(()).expect("let the old layout finish");
    let exact = window.wait_exact(latest, TEST_TIMEOUT).expect("latest exact frame");
    assert_eq!(check_composite(latest, Some(&exact), &cold(latest, 1), false), Ok(()));
    let presented = window.take_presents();
    assert!(
        presented.iter().filter(|p| !p.fallback).all(|p| p.texture == latest),
        "{presented:?}"
    );
}

#[test]
fn resize_sync_referee_detects_scaling_the_held_texture() {
    let initial = (64, 64);
    let next = (100, 96);
    let old = cold(initial, 1);
    let mut window = VirtualWindow::start(|| Box::new(page), initial, 1.0, INTERVAL).expect("virtual window");
    window.wait_exact(initial, TEST_TIMEOUT).expect("first frame");
    window.visible(false);
    window.break_resize(ResizeVariant::ScaledBlit);
    assert_eq!(window.resize(next, 1.0), None);
    let scaled = window.composite_pixels().expect("scaled drawable");
    assert_eq!(size(&scaled), next);
    assert_eq!(
        check_composite(next, Some(&scaled), &old, true),
        Err("presented pixels differ from the cold rebuild")
    );
}

#[test]
fn resize_sync_referee_detects_a_blit_before_the_bound() {
    let initial = (64, 64);
    let next = (100, 96);
    let mut window = VirtualWindow::start(|| Box::new(page), initial, 1.0, INTERVAL).expect("virtual window");
    window.wait_exact(initial, TEST_TIMEOUT).expect("first frame");
    window.take_presents();
    let release = window
        .hold_next_layout(Duration::from_secs(2))
        .expect("hold the next layout");
    window.break_resize(ResizeVariant::NoHold);
    let deadline = gui::clock::current_time().saturating_add(INTERVAL.saturating_mul(2));
    assert_eq!(window.resize(next, 1.0), None);
    release.send(()).expect("let layout complete");
    assert!(
        window.take_presents().iter().any(|p| p.fallback && p.at < deadline),
        "the broken variant must produce a prerender before the platform bound"
    );
}

fn animated_scroll_page() -> Element {
    div()
        .size(pct(100.0))
        .position(Position::Relative)
        .child(
            div()
                .size(pct(100.0))
                .overflow_y(Overflow::Scroll)
                .child(div().height(600.0).background(Color::hex(0x0c1722))),
        )
        .child(
            div()
                .position(Position::Absolute)
                .top(0.0)
                .left(0.0)
                .width(pct(50.0))
                .height(6.0)
                .background(Color::WHITE)
                .duration_ms(250.0)
                .animation(Animation::enter().fade(0.15)),
        )
        .into_element()
}

#[test]
fn resize_sync_during_compositor_animation_and_fling() {
    use gui::compositor::WheelPhase;

    let initial = (64, 64);
    let next = (112, 86);
    let mut window = VirtualWindow::start(|| Box::new(animated_scroll_page), initial, 1.0, INTERVAL)
        .expect("virtual animated window");
    window.wait_exact(initial, TEST_TIMEOUT).expect("first frame");
    window.take_presents();
    window.wheel((16.0, 24.0), (0.0, 18.0), WheelPhase::Began);
    window.wheel((16.0, 24.0), (0.0, 26.0), WheelPhase::Changed);
    window.wheel((16.0, 24.0), (0.0, 0.0), WheelPhase::Ended);
    window.resize(next, 1.0);
    window.wait_exact(next, TEST_TIMEOUT).expect("resize while motion runs");
    let presented = window.take_presents();
    assert!(!presented.is_empty());
    assert!(presented.iter().all(|p| p.texture == p.window), "{presented:?}");

    let expected = std::thread::spawn(move || {
        let mut cold =
            gui::Scenario::measuring(animated_scroll_page, next.0, next.1, 1.0).expect("cold animated window");
        cold.frame("layout at rest").expect("cold frame");
        cold.shot(false).expect("cold pixels")
    })
    .join()
    .expect("cold thread");
    // The animation is compositor-owned and continues without a UI frame.
    // The scrolled region has uniform paint, so its offset does not affect
    // the cold comparison when the opacity animation ends.
    let deadline = gui::clock::current_time().saturating_add(TEST_TIMEOUT);
    loop {
        let current = window.visible_pixels().expect("visible texture");
        if check_composite(next, Some(&current), &expected, false).is_ok() {
            break;
        }
        assert!(
            gui::clock::current_time() < deadline,
            "animation never matched the cold layout"
        );
        std::thread::yield_now();
    }
}
