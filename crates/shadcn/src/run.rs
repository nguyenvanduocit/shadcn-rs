//! Running an app in a window, with telemetry on (D281).

pub use gui_telemetry as telemetry;

/// Open a window titled `title` and run the app until it is closed, as [`gui::run`], with telemetry on.
///
/// `app` is `gui::field::app!()` written in the app's crate. The session, frame timings and incidents go to the
/// Datadog whose client token the app was built or run with (`GUI_TELEMETRY_CLIENT_TOKEN`; nothing is sent without
/// one); with a RUM application (`GUI_TELEMETRY_RUM_APPLICATION`) so does what the user does, typed text included and
/// password fields left out. Field reports are kept in the app's per-user data folder
/// ([`telemetry::Config::for_app`]), or in `GUI_FIELD` when set. [`run_with`] takes another config; `GUI_TELEMETRY=off`
/// switches it off whatever the app asks.
pub fn run<C>(
    app: gui::field::App,
    title: &str,
    setup: impl FnOnce() -> C + Send + 'static,
    options: gui::RunOptions,
) -> !
where
    C: FnOnce() -> gui::Element + Clone + 'static,
{
    run_with(title, setup, options, telemetry::Config::for_app(app))
}

/// [`run`] with the app's own telemetry config: another folder, its own token, or `.enabled(false)` to opt out.
pub fn run_with<C>(
    title: &str,
    setup: impl FnOnce() -> C + Send + 'static,
    options: gui::RunOptions,
    telemetry: telemetry::Config,
) -> !
where
    C: FnOnce() -> gui::Element + Clone + 'static,
{
    // Held until gui::run ends the process; the worker sends as the app runs.
    let telemetry = telemetry::Telemetry::start(telemetry);
    let options = telemetry.attach(options);
    gui::run(title, setup, options)
}
