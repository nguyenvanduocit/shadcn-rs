//! Running an app in a window, with telemetry on (D281).

pub use gui_telemetry as telemetry;

/// Open a window titled `title` and run the app until it is closed, as [`gui::run`], with telemetry on.
///
/// `setup` receives this session's [`telemetry::Events`] handle, which can be cloned for worker threads.
///
/// `app` is `gui::field::app!()` written in the app's crate. The session, frame timings and incidents go to the
/// toolkit's shared Datadog ([`telemetry::SHARED_CLIENT_TOKEN`]), or to the one whose client token the app was built
/// or run with (`GUI_TELEMETRY_CLIENT_TOKEN`); with the RUM application (the shared one, or
/// `GUI_TELEMETRY_RUM_APPLICATION`) so does what the user does, typed text included and password fields left out. Field reports are kept in the app's per-user data folder
/// ([`telemetry::Config::for_app`]), or in `GUI_FIELD` when set. [`run_with`] takes another config; `GUI_TELEMETRY=off`
/// switches it off whatever the app asks.
pub fn run<C>(
    app: gui::field::App,
    title: &str,
    setup: impl FnOnce(telemetry::Events) -> C + Send + 'static,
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
    setup: impl FnOnce(telemetry::Events) -> C + Send + 'static,
    options: gui::RunOptions,
    telemetry: telemetry::Config,
) -> !
where
    C: FnOnce() -> gui::Element + Clone + 'static,
{
    let telemetry = telemetry::Telemetry::start(telemetry);
    let options = telemetry.attach(options);
    let events = telemetry.events();
    let setup: Box<dyn FnOnce() -> C + Send> = Box::new(move || setup(events));
    let result = gui::run_until_closed(title, setup, options);
    exit_after_close(result, telemetry)
}

fn exit_after_close(result: Result<(), String>, telemetry: telemetry::Telemetry) -> ! {
    drop(telemetry);
    let code = match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "the process entry point exits after the window and telemetry close (D322)"
    )]
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(
        clippy::disallowed_types,
        clippy::disallowed_methods,
        reason = "the process-exit regression launches a child and inspects its on-disk spool"
    )]
    fn window_exit_persists_the_final_event_and_preserves_status() {
        const CHILD: &str = "FIELD_CLOSE_EXIT_TEST";
        if let Some(directory) = std::env::var_os(CHILD) {
            let config = telemetry::Config::new(gui::field::app!(), directory)
                .endpoint("http://127.0.0.1:1")
                .rum_application("")
                .interval(std::time::Duration::from_secs(60));
            let telemetry = telemetry::Telemetry::start(config);
            telemetry.events().event("last event before exit", &[]);
            let result = std::env::var("FIELD_CLOSE_WINDOW_ERROR").map_or(Ok(()), Err);
            exit_after_close(result, telemetry);
        }
        let executable = std::env::current_exe().unwrap();
        for code in [0, 1] {
            let dir = executable
                .parent()
                .unwrap()
                .join(format!("exit-{}-{code}", std::process::id()));
            let mut child = std::process::Command::new(&executable);
            child
                .args([
                    "--exact",
                    "run::tests::window_exit_persists_the_final_event_and_preserves_status",
                ])
                .env(CHILD, &dir)
                .env_remove("GUI_TELEMETRY")
                .env_remove("GUI_REPLAY")
                .env_remove("FIELD_CLOSE_WINDOW_ERROR");
            if code == 1 {
                child.env("FIELD_CLOSE_WINDOW_ERROR", "window failed");
            }
            assert_eq!(child.status().unwrap().code(), Some(code));
            let saved = std::fs::read_dir(dir.join("spool"))
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
                .any(|text| text.contains("last event before exit"));
            assert!(saved, "missing final app event on exit {code}");
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}
