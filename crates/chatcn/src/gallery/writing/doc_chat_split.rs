//! Doc chat split gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::writing::{DocBlock, DocBlockKind, DocChatSplitProps, DocChatStatus, DocMessage, DocQuote, doc_chat_split};

fn blocks() -> Vec<DocBlock> {
    vec![
        DocBlock::new("h", "Offline sync: rollout plan").kind(DocBlockKind::Heading),
        DocBlock::new(
            "b1",
            "The beta reached 1,140 inspectors across four regions. Sync failures fell from 4.1 % to 0.6 % after the \
             retry queue shipped.",
        ),
        DocBlock::new(
            "b2",
            "Nearly every remaining failure is a photo upload over 12 MB on a 3G connection. Text records sync fine.",
        ),
        DocBlock::new(
            "b3",
            "We release to 10 % of inspectors on the 16th and to the remaining regions two weeks later if failures stay \
             under 1 %.",
        ),
    ]
}

fn thread() -> Vec<DocMessage> {
    let quote = DocQuote::new(
        "quote-1",
        "b2",
        "Nearly every remaining failure is a photo upload over 12 MB on a 3G connection.",
    );
    vec![
        DocMessage::user("m1", "What would fix this before the 16th?").context(vec![quote]),
        DocMessage::assistant(
            "m2",
            "Compress photos on the device to 2,048 px on the long edge and keep the original until the upload is \
             confirmed. That brings a typical photo under 1.5 MB.",
        )
        .insertable(true),
    ]
}

/// A thread with an insertable answer, then empty, streaming, an error that keeps the question and read only.
pub fn render() -> Element {
    let doc = Signal::new(blocks());
    let messages = Signal::new(thread());
    let status = Signal::new(DocChatStatus::Idle);
    let title = "Offline sync rollout";
    page_frame(
        "Doc chat split",
        "Quote a passage, ask about it, and insert the answer where it belongs.",
        [
            example(
                "Ask about a passage",
                doc_chat_split(move || {
                    DocChatSplitProps::new(title, doc.get(), messages.get())
                        .meta(Some("Edited 2 min ago".into()))
                        .status(status.get())
                        .on_send(move |send| {
                            messages.update(|m| {
                                let n = m.len().saturating_add(1);
                                m.push(DocMessage::user(format!("m{n}"), send.text).context(send.context));
                            });
                        })
                        .on_insert(move |msg, after| {
                            doc.update(|d| {
                                let at = d
                                    .iter()
                                    .position(|b| b.id == after)
                                    .map_or(d.len(), |i| i.saturating_add(1));
                                d.insert(at, DocBlock::new(format!("ins-{}", msg.id), msg.text).inserted(true));
                            });
                        })
                        .on_keep_insert(move |id| {
                            doc.update(|d| {
                                for b in d.iter_mut().filter(|b| b.id == id) {
                                    b.inserted = false;
                                }
                            });
                        })
                        .on_undo_insert(move |id| doc.update(|d| d.retain(|b| b.id != id)))
                }),
            ),
            example(
                "A new document",
                doc_chat_split(DocChatSplitProps::new(title, blocks(), Vec::new())),
            ),
            example(
                "Streaming",
                doc_chat_split(
                    DocChatSplitProps::new(title, blocks(), {
                        let mut t = thread();
                        if let Some(last) = t.last_mut() {
                            last.text = "Compress photos on the device to 2,048 px".into();
                            last.streaming = true;
                            last.insertable = false;
                        }
                        t
                    })
                    .status(DocChatStatus::Streaming)
                    .on_stop(|| {}),
                ),
            ),
            example(
                "An error that keeps the question",
                doc_chat_split(
                    DocChatSplitProps::new(title, blocks(), thread().into_iter().take(1).collect())
                        .status(DocChatStatus::Error)
                        .error(Some(
                            "The answer could not be written. Check your connection and retry.".into(),
                        ))
                        .on_retry(|| {}),
                ),
            ),
            example(
                "Read only",
                doc_chat_split(DocChatSplitProps::new(title, blocks(), thread()).disabled(true)),
            ),
        ],
    )
    .into_element()
}

/// Insert the answer, then keep it.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "doc-chat-split-insert")?;
    s.frame("inserted")?;
    click_named(s, "doc-chat-split-keep")?;
    s.frame("kept")?;
    Ok(())
}
