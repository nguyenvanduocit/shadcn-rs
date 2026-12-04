//! Stack trace: a server error with app frames in front and dependency frames folded; a browser trace; a worker
//! error where every frame is a dependency (its groups open by themselves); the compact variant.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::code::{StackTraceProps, StackTraceVariant, stack_trace};
use crate::gallery::{click_named, example, page_frame};

/// A Node server error.
pub const SERVER: &str = "TypeError: Cannot read properties of undefined (reading 'cents')
    at toInvoiceLine (/Users/mira/code/checkout/src/lib/invoices.ts:42:18)
    at Array.map (<anonymous>)
    at buildInvoice (/Users/mira/code/checkout/src/lib/invoices.ts:31:22)
    at Layer.handle [as handle_request] (/Users/mira/code/checkout/node_modules/express/lib/router/layer.js:95:5)
    at next (/Users/mira/code/checkout/node_modules/express/lib/router/route.js:149:13)
    at jsonParser (/Users/mira/code/checkout/node_modules/body-parser/lib/types/json.js:110:7)
    at POST (/Users/mira/code/checkout/src/app/api/invoices/route.ts:18:20)
    at process.processTicksAndRejections (node:internal/process/task_queues:95:5)";

const BROWSER: &str = "Error: Network request failed
fetchRuns@https://checkout.example.dev/assets/runs-4f2a.js:118:15
loadMore@https://checkout.example.dev/assets/runs-4f2a.js:201:9
dispatch@https://checkout.example.dev/assets/react-dom-91c0.js:4122:16";

const WORKER: &str = "RangeError: Maximum call stack size exceeded
    at walk (/srv/app/node_modules/fast-glob/out/readers/sync.js:18:9)
    at walk (/srv/app/node_modules/fast-glob/out/readers/sync.js:24:16)
    at Worker.run (node:internal/worker:233:12)";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let demo = stack_trace(StackTraceProps::new(SERVER).app_root(Some("/Users/mira/code/checkout".to_owned())))
            .get_frame_href(|f| {
                f.app
                    .then(|| format!("vscode://file/{}:{}", f.file, f.line.unwrap_or(1)))
            })
            .on_open_link(|_| {});
        let variants = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(stack_trace(StackTraceProps::new(BROWSER)))
            .child(stack_trace(StackTraceProps::new(WORKER)))
            .child(stack_trace(
                StackTraceProps::new(SERVER)
                    .app_root(Some("/Users/mira/code/checkout".to_owned()))
                    .variant(StackTraceVariant::Compact),
            ));
        page_frame(
            "Stack trace",
            "An error stack that leads with your code; dependency frames fold by package.",
            [
                example("Stack trace", demo),
                example("Browser, worker and compact", variants),
            ],
        )
    })
    .into_element()
}

/// Open the folded dependency frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("folded")?;
    click_named(s, "stack-trace-group")?;
    s.frame("opened")?;
    Ok(())
}
