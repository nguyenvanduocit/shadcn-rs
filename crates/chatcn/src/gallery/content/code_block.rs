//! Code block: a highlighted file with a title and marked lines, a long block that collapses, and files under tabs.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, div};

use crate::content::{CodeBlockProps, CodeFile, code_block, code_block_tabs};
use crate::gallery::{example, page_frame};

const RETRY: &str = "export async function retry<T>(run: () => Promise<T>, times = 3): Promise<T> {\n  let last: unknown;\n  for (let i = 0; i < times; i++) {\n    try {\n      return await run();\n    } catch (error) {\n      last = error;\n      await sleep(2 ** i * 100);\n    }\n  }\n  throw last;\n}";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let single = code_block(
            CodeBlockProps::default()
                .code(RETRY.to_owned())
                .language("ts".to_owned())
                .filename(Some("lib/retry.ts".to_owned()))
                .highlight_lines(vec![7, 8]),
        );
        let long = (1..=40).map(|i| format!("print(\"line {i}\")")).collect::<Vec<_>>().join("\n");
        let collapsed = code_block(CodeBlockProps::default().code(long).language("py".to_owned()).show_line_numbers(true));
        let tabs = code_block_tabs(vec![
            CodeFile {
                name: "retry.ts".to_owned(),
                code: RETRY.to_owned(),
                ..CodeFile::default()
            },
            CodeFile {
                name: "retry.py".to_owned(),
                code: "def retry(run, times=3):\n    for i in range(times):\n        try:\n            return run()\n        except Exception:\n            sleep(2 ** i / 10)".to_owned(),
                ..CodeFile::default()
            },
        ]);
        page_frame(
            "Code block",
            "Highlighted code with a header, copy and wrap, marked lines, a collapse for long blocks and tabs.",
            [
                example("File", div().width(620.0).child(single)),
                example("Collapsed", div().width(620.0).child(collapsed)),
                example("Tabs", div().width(620.0).child(tabs)),
            ],
        )
    })
    .into_element()
}
