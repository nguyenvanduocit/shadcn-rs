//! Sandbox: a sandbox boots (installing, then ready), its ports open and its logs stream; then starting,
//! stopped and failed to start.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{PortState, SandboxPort, SandboxProps, SandboxStatus, sandbox};
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

/// The boot script's lines.
const BOOT: &[&str] = &[
    "\u{1b}[2m$ pnpm install\u{1b}[0m\n",
    "Packages: +412\n",
    "\u{1b}[32mDone\u{1b}[0m in 6.2s\n",
    "\u{1b}[2m$ pnpm dev\u{1b}[0m\n",
    "  \u{1b}[1m▲ Next.js 15\u{1b}[0m\n",
    "  - Local: http://localhost:3000\n",
    " \u{1b}[32m✓\u{1b}[0m Ready in 1.4s\n",
];

fn port(ready: bool) -> Vec<SandboxPort> {
    vec![
        SandboxPort::new(3000)
            .label(Some("next dev".to_owned()))
            .url(Some("https://3000-sb-7f3a2c.example.dev".to_owned()))
            .state(if ready { PortState::Open } else { PortState::Opening }),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let shown = Signal::new(0_usize);
        tick(Duration::from_millis(400), move || {
            let n = shown.get_untracked();
            if n >= BOOT.len() {
                return false;
            }
            shown.set(n.saturating_add(1));
            true
        });
        let demo = sandbox(move || {
            let n = shown.get();
            let ready = n >= BOOT.len();
            SandboxProps::new(
                "sb-7f3a2c",
                if ready {
                    SandboxStatus::Ready
                } else {
                    SandboxStatus::Starting
                },
            )
            .status_text((!ready).then(|| {
                if n < 3 {
                    "Installing dependencies"
                } else {
                    "Starting dev server"
                }
                .to_owned()
            }))
            .meta(Some("Node 22, iad1".to_owned()))
            .cpu(Some(0.34))
            .memory(Some((1_200_000_000, 2_100_000_000)))
            .ports(port(ready))
            .logs(BOOT.iter().take(n).copied().collect::<String>())
            .file_count(Some(214))
        })
        .default_logs_open(true)
        .on_stop(|| {})
        .on_restart(|| {})
        .on_open_files(|| {});
        let states = div()
            .display(Display::Flex)
            .gap(16.0)
            .align_items(Align::Start)
            .child(
                div().width(300.0).child(
                    sandbox(SandboxProps::new("sb-91c0", SandboxStatus::Starting).meta(Some("Python 3.12".to_owned())))
                        .on_stop(|| {}),
                ),
            )
            .child(
                div()
                    .width(300.0)
                    .child(sandbox(SandboxProps::new("sb-4e21", SandboxStatus::Stopped)).on_start(|| {})),
            )
            .child(
                div().width(300.0).child(
                    sandbox(SandboxProps::new("sb-0b7d", SandboxStatus::Error).error(Some(
                        "Port 3000 is already in use. Stop the other server, then start again.".to_owned(),
                    )))
                    .on_start(|| {}),
                ),
            );
        page_frame(
            "Sandbox",
            "The machine an agent works in: status, meters, ports, logs and files.",
            [
                example("Sandbox", div().width(480.0).child(demo)),
                example("Starting, stopped and failed", states),
            ],
        )
    })
    .into_element()
}

/// Let it boot, then fold the logs.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("booting")?;
    s.wait(Duration::from_millis(3_200));
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "sandbox-logs")?;
    s.frame("logs folded")?;
    Ok(())
}
