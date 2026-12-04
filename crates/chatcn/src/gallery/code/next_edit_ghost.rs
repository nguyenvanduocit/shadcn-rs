//! Next edit ghost: userId was renamed to accountId in the signature and the model suggests the call site: Tab
//! jumps to it, Tab again accepts, then a follow up completes at the cursor. Then a multi line completion, a far
//! edit out of view with its jump pill, a multi line replacement, thinking and suggestions off.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, NamedKey, Scenario, ScenarioError, Signal, div};

use crate::code::{Caret, NextEdit, NextEditGhostProps, next_edit_ghost};
use crate::gallery::{click_named, example, page_frame};

const SETTLE: &str = "import { ledgerFor } from \"./ledger\"
import { log } from \"@/lib/logger\"

export async function settle(accountId: string, until: Date) {
  const ledger = await ledgerFor(accountId)
  const entries = await ledger.entriesBefore(until)
  const total = entries.reduce((sum, e) => sum + e.amount, 0)

  if (total === 0) {
    log.info(\"nothing to settle\", { userId })
    return null
  }

  return ledger.settle(total)
}";

const RETRY: &str = "export async function retryWithBackoff<T>(
  run: () => Promise<T>,
  { attempts = 4, base = 200 }: RetryOptions = {},
): Promise<T> {
  for (let i = 0; ; i++) {
    try {
      return await run()
    } catch (error) {
      if (i + 1 >= attempts) throw error

    }
  }
}";

fn register() -> String {
    let mut lines = vec![String::new()];
    for i in 2..=40 {
        lines.push(if i == 4 {
            "export const RETRY_LIMIT = 3".to_owned()
        } else if i == 35 {
            "  queue.register(\"payout-35\", handlers.payout, { retries: 5 })".to_owned()
        } else {
            format!("  queue.register(\"payout-{i}\", handlers.payout)")
        });
    }
    lines.join("\n")
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let code = Signal::new(SETTLE.to_owned());
        let cursor = Signal::new(Caret::new(5, 43));
        let next = Signal::new(Some(NextEdit::Edit {
            start_line: 10,
            end_line: 10,
            text: "    log.info(\"nothing to settle\", { accountId })".to_owned(),
        }));
        let demo = next_edit_ghost(move || {
            NextEditGhostProps::new("src/payouts/settle.ts", code.get(), cursor.get()).suggestion(next.get())
        })
        .on_accept(move |c, at| {
            code.set(c);
            cursor.set(at);
            next.set(match next.get_untracked() {
                Some(NextEdit::Edit { .. }) => Some(NextEdit::Complete {
                    text: "\n    log.debug(\"settle skipped\", { until })".to_owned(),
                }),
                _ => None,
            });
        });
        let w = |e: crate::code::NextEditGhost| div().width(704.0).child(e);
        page_frame(
            "Next edit",
            "The model's next edit as a ghost in the editor. Tab jumps to a far edit, Tab again accepts.",
            [
                example("Next edit", w(demo)),
                example(
                    "Multi line completion at the cursor",
                    w(next_edit_ghost(
                        NextEditGhostProps::new("src/payouts/retry.ts", RETRY, Caret::new(10, 6)).suggestion(Some(
                            NextEdit::Complete {
                                text: "const delay = base * 2 ** i * Math.random()\n      await new Promise((r) => setTimeout(r, delay))"
                                    .to_owned(),
                            },
                        )),
                    )),
                ),
                example(
                    "Far edit, out of view",
                    w(next_edit_ghost(
                        NextEditGhostProps::new("src/queue/register.ts", register(), Caret::new(4, 28))
                            .height(Some(240.0))
                            .suggestion(Some(NextEdit::Edit {
                                start_line: 35,
                                end_line: 35,
                                text: "  queue.register(\"payout-35\", handlers.payout, { retries: RETRY_LIMIT })"
                                    .to_owned(),
                            })),
                    )),
                ),
                example(
                    "Replacing lines",
                    w(next_edit_ghost(
                        NextEditGhostProps::new("src/payouts/retry.ts", RETRY, Caret::new(9, 6)).suggestion(Some(
                            NextEdit::Edit {
                                start_line: 9,
                                end_line: 9,
                                text: "      if (i + 1 >= attempts || !isRetryable(error)) {\n        throw error\n      }"
                                    .to_owned(),
                            },
                        )),
                    )),
                ),
                example(
                    "Thinking",
                    div().width(340.0).child(next_edit_ghost(
                        NextEditGhostProps::new("src/payouts/retry.ts", RETRY, Caret::new(5, 26)).pending(true),
                    )),
                ),
                example(
                    "Suggestions off",
                    div().width(340.0).child(next_edit_ghost(
                        NextEditGhostProps::new("src/payouts/retry.ts", RETRY, Caret::new(5, 26)).disabled(true),
                    )),
                ),
            ],
        )
    })
    .into_element()
}

/// Click into the editor, Tab to the far edit, Tab to accept it, Tab to accept the follow up.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("suggest")?;
    click_named(s, "next-edit-editor")?;
    s.press(NamedKey::Tab, gui::Modifiers::default());
    s.settle()?;
    s.frame("jumped")?;
    s.press(NamedKey::Tab, gui::Modifiers::default());
    s.settle()?;
    s.frame("follow-up")?;
    s.press(NamedKey::Tab, gui::Modifiers::default());
    s.settle()?;
    s.frame("accepted")?;
    Ok(())
}
