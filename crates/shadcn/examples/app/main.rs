//! The MVP sample app (APP): a real app built from shadcn components only,
//! on the run-once model (ADR-0026, ADR-0037).
//!
//! Acme has eight pages for customer operations, finance and workspace administration.
//! The header opens account actions, notifications and a searchable command palette.
//!
//! `cargo run -p shadcn --example app` opens the window; `-- --smoke` builds
//! the app headless, walks every page for a few frames and exits 0.
//!
//! Every page and the shell are run-once bodies: state is made once in the
//! body, values change through bindings, structure through `show`,
//! `dynamic_view` and the windowed `each`. What was hard to write as an app
//! author is in `docs/m10/app-notes.md`.

mod dashboard;
mod data;
mod form;
mod palette;
mod record;
mod shell;
#[cfg(test)]
mod tests;
mod workplace;

use std::process::ExitCode;

use gui::{RunOptions, Scenario, ScenarioError};

/// The window's size, in logical pixels, for the headless runs.
pub const SIZE: (u32, u32) = (1280, 800);

/// Build the app headless and walk each page, sorting, filtering and
/// scrolling the 100,000 rows on the way: the root builds, every page
/// mounts and settles. Prints what each step's frame took (build, layout,
/// paint, as the frame report times them).
fn smoke() -> Result<(), ScenarioError> {
    let mut s = Scenario::measuring(shell::app, SIZE.0, SIZE.1, 1.0)?;
    s.settle()?;
    let step = |s: &mut Scenario, name: &str| -> Result<(), ScenarioError> {
        let t = s.frame(name)?.timings;
        println!(
            "{name:<28} build {:>7.2?}  layout {:>7.2?}  paint {:>7.2?}",
            t.build, t.layout, t.paint
        );
        s.settle()
    };
    s.click_text("Form")?;
    step(&mut s, "open the form")?;
    s.click_text("Data")?;
    step(&mut s, "open 100,000 rows")?;
    s.click_text("Name")?;
    step(&mut s, "sort by name")?;
    s.click_text("Name ↑")?;
    step(&mut s, "sort by name, descending")?;
    let (x, y) = s.locate("Filter by name or email...")?;
    s.click(x, y);
    s.settle()?;
    s.type_text("o");
    step(&mut s, "filter: one letter")?;
    s.type_text("livia");
    step(&mut s, "filter: a name")?;
    s.wheel(4000.0);
    step(&mut s, "scroll")?;
    for title in ["Inbox", "Assistant", "Analytics", "Settings", "Onboarding"] {
        s.click_text(title)?;
        step(&mut s, title)?;
    }
    s.click_text("Dashboard")?;
    step(&mut s, "open the dashboard")?;
    // What the frame report does not time: the data page's own work, done
    // on the UI thread as a sort or a keystroke changes the view.
    let at = std::time::Instant::now();
    let all = data::customers();
    println!("{:<28} {:>7.2?}", "make 100,000 customers", at.elapsed());
    for (name, query, column) in [
        ("view: sort by name", "", data::Column::Name),
        ("view: sort by spent", "", data::Column::Spent),
        ("view: filter \"o\"", "o", data::Column::Id),
        ("view: filter \"olivia\"", "olivia", data::Column::Id),
    ] {
        let at = std::time::Instant::now();
        let n = data::shown(
            &all,
            query,
            data::Sort {
                column,
                ascending: true,
            },
        )
        .len();
        println!("{name:<28} {:>7.2?}  ({n} rows)", at.elapsed());
    }
    Ok(())
}

fn main() -> ExitCode {
    let smoke_only = std::env::args().skip(1).any(|a| a == "--smoke");
    if smoke_only {
        return match smoke() {
            Ok(()) => {
                println!("app: smoke ok");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("app: smoke failed: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if std::env::args().skip(1).any(|a| a == "--record") {
        return match record::record() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("app: record failed: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let field = std::env::var_os("GUI_FIELD")
        .filter(|directory| !directory.is_empty())
        .map(|directory| gui::field::FieldConfig::new(directory, gui::field::app!()));
    gui::run("shadcn-rs app", || shell::app, RunOptions::default().field(field));
}
