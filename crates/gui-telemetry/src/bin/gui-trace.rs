//! Read a local frame trace (D489).
//!
//! `gui-trace report PATH`: frame rate, frame intervals, late and not-shown frames, jank by cause, worst frames.
//! `gui-trace perfetto PATH OUT.json`: a Chrome trace event file to open in ui.perfetto.dev.
//! `PATH` is a `.gtrace` file, or a telemetry or trace folder (its newest trace).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use gui_telemetry::trace::{self, Trace};

fn resolve(path: &Path) -> Option<PathBuf> {
    if path.is_dir() {
        trace::newest(path)
    } else {
        Some(path.to_path_buf())
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let usage = "usage: gui-trace report PATH | gui-trace perfetto PATH OUT.json";
    let (command, path) = match args {
        [command, path, ..] => (command.as_str(), Path::new(path)),
        _ => return Err(usage.to_owned()),
    };
    let file = resolve(path).ok_or_else(|| format!("no trace in {}", path.display()))?;
    let read = Trace::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    match (command, args.get(2)) {
        ("report", _) => {
            println!("{}\n{}", file.display(), trace::report(&read));
            Ok(())
        }
        ("perfetto", Some(out)) => {
            let json = serde_json::to_vec(&trace::perfetto(&read)).map_err(|e| e.to_string())?;
            std::fs::write(out, json).map_err(|e| format!("{out}: {e}"))?;
            println!(
                "wrote {out} from {}: open it in https://ui.perfetto.dev",
                file.display()
            );
            Ok(())
        }
        _ => Err(usage.to_owned()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
