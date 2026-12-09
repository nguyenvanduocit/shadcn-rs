//! Frames gallery.
use crate::frames::*;
use crate::gallery::{Page, example};
use gui::prelude::*;
use gui::{NamedKey, div, text, text_bound};
use std::time::Duration;
/// annotated screenshot examples.
pub mod annotated_screenshot;
/// car display examples.
pub mod car_display;
/// control glow examples.
pub mod control_glow;
/// device stack examples.
pub mod device_stack;
/// home widgets examples.
pub mod home_widgets;
/// inbox frame examples.
pub mod inbox_frame;
/// issue thread examples.
pub mod issue_thread;
/// keyboard examples.
pub mod keyboard;
/// meeting grid examples.
pub mod meeting_grid;
/// menubar popover examples.
pub mod menubar_popover;
/// paper frame examples.
pub mod paper_frame;
/// phone keyboard examples.
pub mod phone_keyboard;
/// plain screen examples.
pub mod plain_screen;
/// search page examples.
pub mod search_page;
/// site widget examples.
pub mod site_widget;
/// spatial window examples.
pub mod spatial_window;
/// team chat frame examples.
pub mod team_chat_frame;
/// text thread examples.
pub mod text_thread;
/// touch playback examples.
pub mod touch_playback;
/// zoom inset examples.
pub mod zoom_inset;
/// og templates examples.
pub mod og_templates;
/// lock screen notification examples.
pub mod lock_screen_notification;
/// editor window examples.
pub mod editor_window;
/// device preview examples.
pub mod device_preview;
/// phone island examples.
pub mod phone_island;
/// exploded screen examples.
pub mod exploded_screen;
/// fold frame examples.
pub mod fold_frame;
/// phone frame examples.
pub mod phone_frame;
/// tablet frame examples.
pub mod tablet_frame;
/// laptop frame examples.
pub mod laptop_frame;
/// monitor frame examples.
pub mod monitor_frame;
/// watch frame examples.
pub mod watch_frame;
/// browser frame examples.
pub mod browser_frame;
/// app window examples.
pub mod app_window;
/// terminal window examples.
pub mod terminal_window;
/// device tilt examples.
pub mod device_tilt;
/// screen recording examples.
pub mod screen_recording;
/// chat share card examples.
pub mod chat_share_card;
/// Registered frame preview pages.
pub const PAGES: &[Page] = &[
    Page::new("plain-screen", plain_screen::render, plain_screen::script),
    Page::new("site-widget", site_widget::render, site_widget::script),
    Page::new("phone-keyboard", phone_keyboard::render, phone_keyboard::script),
    Page::new("search-page", search_page::render, search_page::script),
    Page::new("text-thread", text_thread::render, text_thread::script),
    Page::new("issue-thread", issue_thread::render, issue_thread::script),
    Page::new("control-glow", control_glow::render, control_glow::script),
    Page::new("touch-playback", touch_playback::render, touch_playback::script),
    Page::new("inbox-frame", inbox_frame::render, inbox_frame::script),
    Page::new("home-widgets", home_widgets::render, home_widgets::script),
    Page::new("meeting-grid", meeting_grid::render, meeting_grid::script),
    Page::new("car-display", car_display::render, car_display::script),
    Page::new("keyboard", keyboard::render, keyboard::script),
    Page::new("spatial-window", spatial_window::render, spatial_window::script),
    Page::new("team-chat-frame", team_chat_frame::render, team_chat_frame::script),
    Page::new("menubar-popover", menubar_popover::render, menubar_popover::script),
    Page::new("paper-frame", paper_frame::render, paper_frame::script),
    Page::new("device-stack", device_stack::render, device_stack::script),
    Page::new(
        "annotated-screenshot",
        annotated_screenshot::render,
        annotated_screenshot::script,
    ),
    Page::new("zoom-inset", zoom_inset::render, zoom_inset::script),
    Page::new("og-templates", og_templates::render, og_templates::script),
    Page::new("lock-screen-notification", lock_screen_notification::render, lock_screen_notification::script),
    Page::new("editor-window", editor_window::render, editor_window::script),
    Page::new("device-preview", device_preview::render, device_preview::script),
    Page::new("phone-island", phone_island::render, phone_island::script),
    Page::new("exploded-screen", exploded_screen::render, exploded_screen::script),
    Page::new("fold-frame", fold_frame::render, fold_frame::script),
    Page::new("phone-frame", phone_frame::render, phone_frame::script),
    Page::new("tablet-frame", tablet_frame::render, tablet_frame::script),
    Page::new("laptop-frame", laptop_frame::render, laptop_frame::script),
    Page::new("monitor-frame", monitor_frame::render, monitor_frame::script),
    Page::new("watch-frame", watch_frame::render, watch_frame::script),
    Page::new("browser-frame", browser_frame::render, browser_frame::script),
    Page::new("app-window", app_window::render, app_window::script),
    Page::new("terminal-window", terminal_window::render, terminal_window::script),
    Page::new("device-tilt", device_tilt::render, device_tilt::script),
    Page::new("screen-recording", screen_recording::render, screen_recording::script),
    Page::new("chat-share-card", chat_share_card::render, chat_share_card::script),
];
fn col(gap: f32) -> gui::Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
}
fn sample_screen() -> gui::Div {
    let c = crate::use_chatcn();
    col(10.0)
        .padding(30.0)
        .text_color(move || c.get().fg)
        .child(text("Project notes").font_weight(650).text_size(22.0))
        .child(text("The review is scheduled for Thursday."))
        .child(text("Please add feedback before the meeting."))
}
fn sample_stream() -> crate::ChatcnStream {
    crate::ChatcnStream::play(
        crate::script()
            .user("When is the review?")
            .assistant()
            .wait(Duration::from_millis(700))
            .text("The review is Thursday.")
            .build(),
    )
}
