use gui::prelude::*;
use gui::{Element, Signal, div, once, text};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

gui::engine_local! {
    // Signals belong to the UI thread. A click arms just the next frame there.
    [Fresh] static PENDING: std::cell::Cell<Option<Signal<()>>> = std::cell::Cell::new(None);
}

/// The observer drives one layout invalidation after an input frame has finished.
#[derive(Default)]
pub struct Redraw {
    wide: AtomicBool,
}

impl Redraw {
    pub fn after_frame(&self) {
        if let Some(probe) = PENDING.replace(None) {
            self.wide.fetch_xor(true, Ordering::Relaxed);
            gui::testing::invalidate_layout(probe);
        }
    }
}

pub fn view(redraw: Arc<Redraw>) -> Element {
    let probe = Signal::new(());
    let scroll = Signal::labeled("reshape on scroll", false);
    let progress = Signal::labeled("progress", false);
    let rows = Signal::labeled("details.key", vec![1u32]);
    let details = gui::component::Root::new(move || {
        gui::component::each(
            move || rows.get(),
            |key| *key,
            |_| once::component(|| div().children((0..96).map(|i| text(format!("Detail {i}"))))).named("Details"),
        )
    });
    let detail_view = details.resolve();
    let list = gui::ScrollHandle::new();
    gui::column(|col| {
        col.hug(
            div()
                .height(36.0)
                .width(220.0)
                .child(text("Reshape on scroll"))
                .on_click(move |_| {
                    gui::profile::page("Scroll");
                    scroll.update(|v| *v = !*v);
                }),
        );
        // Simulates an engine bug: a retained node lays out again in a steady frame.
        col.hug(
            div()
                .height(36.0)
                .width(220.0)
                .child(text("Steady redraw"))
                .on_click(move |_| {
                    gui::profile::page("Steady");
                    PENDING.set(Some(probe));
                }),
        );
        col.hug(
            div()
                .height(36.0)
                .width(220.0)
                .child(text("Remount details"))
                .on_click(move |_| {
                    gui::profile::page("Remount");
                    rows.set(Vec::new());
                    details.resolve();
                    rows.set(vec![1]);
                    details.resolve();
                }),
        );
        col.hug(
            div()
                .height(36.0)
                .width(220.0)
                .child(text("Progress tick"))
                .on_click(move |_| {
                    gui::profile::page("Progress");
                    progress.update(|v| *v = !*v);
                }),
        );
        col.hug(
            once::component(move || {
                div().height(3.0).width(move || {
                    probe.get();
                    if redraw.wide.load(Ordering::Relaxed) {
                        150.0
                    } else {
                        120.0
                    }
                })
            })
            .named("SteadyIndicator"),
        );
        col.hug(
            once::component(move || {
                div()
                    .height(280.0)
                    .width(360.0)
                    .overflow_y(gui::style::Overflow::Scroll)
                    .track_scroll(&list)
                    .child(gui::column(|rows| {
                        for key in 0..72 {
                            rows.hug(
                                once::component(move || {
                                    div().height(18.0).child(gui::text_bound(move || {
                                        if scroll.get() {
                                            format!("Record {key} at {}", list.offset().1)
                                        } else {
                                            format!("Record {key}")
                                        }
                                    }))
                                })
                                .named("ResultRow"),
                            );
                        }
                    }))
            })
            .named("Results"),
        );
        col.hug(
            once::component(move || {
                div().children((0..128).map(move |_| {
                    div()
                        .height(1.0)
                        .max_width(40.0)
                        .width(move || if progress.get() { 100.0 } else { 101.0 })
                }))
            })
            .named("ProgressLayout"),
        );
        col.hug(detail_view);
    })
    .into_element()
}
