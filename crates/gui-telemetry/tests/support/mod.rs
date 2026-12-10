use gui_telemetry::{Config, Telemetry};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub fn spooled(directory: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(directory.join("spool"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        .collect()
}

/// Wire-level assertions need an intake answer. Keep a replay worker alive until
/// it has applied the ACK for every group the original session left on disk.
pub fn replay(config: Config) {
    let pending = spooled(config.directory());
    if pending.is_empty() {
        return;
    }
    let worker = Telemetry::start(config);
    let start = Instant::now();
    while pending.iter().any(|path| path.exists()) {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "timed out draining original groups"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(worker);
}
