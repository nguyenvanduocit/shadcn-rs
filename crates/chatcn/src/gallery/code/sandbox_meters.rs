//! Sandbox meters: a test suite runs and memory climbs toward 8 GB until the warning offers to raise it; then
//! disk almost full, compact in a status bar, starting, stopped and metrics unavailable.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{MeterKind, MetersState, MetersVariant, SandboxMeterData, SandboxMetersProps, sandbox_meters};
use crate::gallery::code::tick;
use crate::gallery::{example, page_frame};

/// A gentle wave around `mid`, `n` samples long, `amp` high.
fn wave(n: usize, mid: u64, amp: u64, phase: usize) -> Vec<u64> {
    const SHAPE: [u64; 8] = [4, 6, 8, 6, 4, 2, 0, 2];
    (0..n)
        .map(|i| {
            let k = SHAPE
                .get(i.saturating_add(phase).checked_rem(SHAPE.len()).unwrap_or(0))
                .copied()
                .unwrap_or(4);
            mid.saturating_sub(amp).saturating_add(amp.saturating_mul(k) / 4)
        })
        .collect()
}

fn meters(memory: Vec<u64>, disk: u64) -> Vec<SandboxMeterData> {
    vec![
        SandboxMeterData::new(MeterKind::Cpu, wave(40, 2_000, 400, 0), 4_000),
        SandboxMeterData::new(MeterKind::Memory, memory, 8_000_000_000),
        SandboxMeterData::new(MeterKind::Disk, vec![disk; 40], 40_000_000_000),
        SandboxMeterData::new(MeterKind::Network, wave(40, 2_400_000, 1_200_000, 3), 6_000_000)
            .sent(wave(40, 600_000, 100_000, 1)),
    ]
}

fn spec() -> Option<String> {
    Some("4 vCPU, 8 GB, us-east".to_owned())
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let n = Signal::new(0_u64);
        tick(Duration::from_millis(500), move || {
            let k = n.get_untracked();
            if k >= 30 {
                return false;
            }
            n.set(k.saturating_add(1));
            true
        });
        let demo = sandbox_meters(move || {
            let k = n.get();
            let memory: Vec<u64> = (0..40_u64)
                .map(|i| 4_000_000_000_u64.saturating_add(i.saturating_add(k).saturating_mul(95_000_000)))
                .collect();
            SandboxMetersProps::new("sbx-payouts-7f3a", meters(memory, 12_000_000_000))
                .spec(spec())
                .uptime_s(Some(185))
        })
        .on_raise_limit(|_| {});
        let full = sandbox_meters(SandboxMetersProps::new("sbx-payouts-7f3a", meters(vec![3_900_000_000; 40], 39_200_000_000)).spec(spec()))
            .on_raise_limit(|_| {});
        let near: Vec<u64> = vec![7_700_000_000; 40];
        page_frame(
            "Sandbox meters",
            "CPU, memory, disk and network as live lines against their limits.",
            [
                example("Sandbox meters", div().width(600.0).child(demo)),
                example("Disk almost full", div().width(600.0).child(full)),
                example(
                    "Compact, in a status bar",
                    div().width(600.0).child(sandbox_meters(
                        SandboxMetersProps::new("sbx-payouts-7f3a", meters(near, 12_000_000_000))
                            .variant(MetersVariant::Compact),
                    )),
                ),
                example(
                    "Starting",
                    div().width(600.0).child(sandbox_meters(
                        SandboxMetersProps::new("sbx-payouts-7f3a", Vec::new())
                            .spec(spec())
                            .state(MetersState::Starting),
                    )),
                ),
                example(
                    "Stopped",
                    div().width(600.0).child(
                        sandbox_meters(
                            SandboxMetersProps::new("sbx-payouts-7f3a", meters(vec![3_900_000_000; 40], 12_000_000_000))
                                .spec(spec())
                                .state(MetersState::Stopped),
                        )
                        .on_restart(|| {}),
                    ),
                ),
                example(
                    "Metrics unavailable",
                    div().width(600.0).child(sandbox_meters(
                        SandboxMetersProps::new("sbx-payouts-7f3a", Vec::new()).spec(spec()).error(Some(
                            "The metrics agent in the sandbox stopped responding. Restart the sandbox; your files are kept."
                                .to_owned(),
                        )),
                    )),
                ),
            ],
        )
    })
    .into_element()
}

/// Let memory climb past the warning.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("running")?;
    s.wait(Duration::from_millis(15_500));
    s.settle()?;
    s.frame("near the limit")?;
    Ok(())
}
