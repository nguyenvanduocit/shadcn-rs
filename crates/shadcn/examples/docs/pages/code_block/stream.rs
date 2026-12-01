//! The two code-block demos that write themselves out: `CodeBlockStreamingDemo`
//! (five blocks typed three characters at a time) and `CodeBlockMarkdownDemo`
//! (a chat answer in Markdown, a word at a time, its fence a code block).

use gui::prelude::*;
use gui::{Div, Element, Icon, Signal, Span, div, icon, span, text};
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
use shadcn::{
    ButtonSize, ButtonVariant, CodeBlockContentProps, CodeBlockLineVariant, CodeBlockProps, MessageProps, button,
    code_block, code_block_copy_button, highlighted_lines, message,
};

use super::super::thread::{Script, frames, replay, user_turn};

struct Block {
    title: Option<&'static str>,
    language: &'static str,
    code: &'static str,
    line_numbers: bool,
    highlight: &'static [usize],
    /// Each row starts with `+`, `-` or a space, which is not part of the code.
    diff: bool,
}

const BLOCKS: [Block; 5] = [
    Block {
        title: Some("composables/useDebounce.ts"),
        language: "ts",
        line_numbers: true,
        highlight: &[],
        diff: false,
        code: "export function useDebounce<T>(value: Ref<T>, delay = 300) {
  const debounced = shallowRef(value.value)

  watch(value, (next, _, onCleanup) => {
    const timeout = setTimeout(() => (debounced.value = next), delay)
    onCleanup(() => clearTimeout(timeout))
  })

  return debounced
}",
    },
    Block {
        title: None,
        language: "bash",
        line_numbers: false,
        highlight: &[],
        diff: false,
        code: "pnpm dlx shadcn-vue@latest add code-block",
    },
    Block {
        title: Some("components/Search.vue"),
        language: "vue",
        line_numbers: true,
        highlight: &[],
        diff: true,
        code: r#" <script setup lang="ts">
 const query = ref("")
-const results = useSearch(query)
+const debounced = useDebounce(query, 300)
+const results = useSearch(debounced)
 </script>

 <template>
   <SearchResults :results="results" />
 </template>"#,
    },
    Block {
        title: Some("server/api/chat.post.ts"),
        language: "ts",
        line_numbers: true,
        highlight: &[5, 6, 7, 8],
        diff: false,
        code: r#"import { streamText } from "ai"

export default defineEventHandler(async (event) => {
  const { messages } = await readBody(event)

  const result = streamText({
    model: "anthropic/claude-sonnet-4.5",
    messages,
  })

  return result.toUIMessageStreamResponse()
})"#,
    },
    Block {
        title: Some(".env"),
        language: "bash",
        line_numbers: false,
        highlight: &[],
        diff: false,
        code: "AI_GATEWAY_API_KEY=your-api-key",
    },
];

/// How many characters the stream adds each tick, and how often (ms).
const STEP: usize = 3;
const TICK: u64 = 16;

/// `CodeBlockStreamingDemo`: how much of the blocks has been written.
#[derive(Clone)]
pub struct Streaming {
    length: Signal<usize>,
    script: Script,
}

fn total() -> usize {
    BLOCKS.iter().map(|b| b.code.len()).sum()
}

impl Streaming {
    /// Written out in full, as the demo opens.
    pub fn new() -> Self {
        Self {
            length: Signal::labeled("streamed length", total()),
            script: Script::new("streaming"),
        }
    }

    fn replay(&self) {
        let total = total();
        let steps = std::iter::successors(Some(0_usize), |n| (*n < total).then(|| n.saturating_add(STEP)))
            .map(|n| (if n == 0 { 0 } else { TICK }, n.min(total)))
            .collect();
        let length = self.length;
        self.script.play(frames(steps, move |n| length.set(*n)));
    }

    pub fn view(&self) -> Div {
        let length = self.length;
        let mut offset = 0_usize;
        let mut blocks = Vec::new();
        for block in &BLOCKS {
            let start = offset;
            offset = offset.saturating_add(block.code.len());
            let end = offset;
            blocks.push(gui::component::show(
                move || length.get() > start,
                move || {
                    gui::component::dynamic_view(
                        move || length.get().min(end).saturating_sub(start),
                        move |&written| streamed(block, written, length, end),
                    )
                },
            ));
        }
        let me = self.clone();
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(pct(100.0))
            .max_width(448.0)
            .gap(16.0)
            .children(blocks)
            .child(
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .align_self(Align::Start)
                    .disabled(move || length.get() < total())
                    .child(icon(Icon::RotateCcw))
                    .child("Replay")
                    .on_click(move |_| me.replay()),
            )
    }
}

/// `block` with its first `written` bytes.
fn streamed(block: &Block, written: usize, length: Signal<usize>, end: usize) -> Div {
    let code = block.code.get(..written).unwrap_or(block.code);
    let rows: Vec<&str> = code.split('\n').collect();
    let source = if block.diff {
        rows.iter()
            .map(|r| r.get(1..).unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        code.to_owned()
    };
    let lines = highlighted_lines(&source, block.language)
        .into_iter()
        .enumerate()
        .map(|(i, mut line)| {
            line.variant = if block.diff {
                match rows.get(i).and_then(|r| r.chars().next()) {
                    Some('+') => CodeBlockLineVariant::Added,
                    Some('-') => CodeBlockLineVariant::Removed,
                    _ => CodeBlockLineVariant::Default,
                }
            } else if block.highlight.contains(&i) {
                CodeBlockLineVariant::Highlighted
            } else {
                CodeBlockLineVariant::Default
            };
            line
        });
    let p = CodeBlockProps::default();
    let c = CodeBlockContentProps {
        line_numbers: block.line_numbers,
        ..CodeBlockContentProps::default()
    };
    code_block(p, c, lines)
        .when_some(block.title, |b, title| {
            b.header(
                None,
                title,
                [code_block_copy_button(if block.diff {
                    block
                        .code
                        .lines()
                        .map(|r| r.get(1..).unwrap_or_default())
                        .collect::<Vec<_>>()
                        .join("\n")
                } else {
                    block.code.to_owned()
                })
                .disabled(move || length.get() < end)],
            )
        })
        .build()
}

const QUESTION: &str = "How do I debounce a search input in Vue?";
const RESPONSE: &str = "Wrap the value in a `useDebounce` composable. It returns the latest value once it stops changing for `delay` milliseconds.

```ts
export function useDebounce<T>(value: Ref<T>, delay = 300) {
  const debounced = shallowRef(value.value)

  watch(value, (next, _, onCleanup) => {
    const timeout = setTimeout(() => (debounced.value = next), delay)
    onCleanup(() => clearTimeout(timeout))
  })

  return debounced
}
```

Pass the debounced value to your fetch instead of the raw input.";

/// The demo streams the answer a word at a time, every 30 ms.
const WORD: u64 = 30;
/// typeset's `--typeset-leading` and `--typeset-flow` (in ems), at the
/// message's `text-sm`.
const SIZE: f32 = 14.0;
const LEADING: f32 = 1.75;
const FLOW: f32 = 1.25;

/// `CodeBlockMarkdownDemo`: the answer written so far (`None` before its
/// first word), while a replay runs.
#[derive(Clone)]
pub struct MarkdownChat {
    answer: Signal<Option<String>>,
    script: Script,
}

impl MarkdownChat {
    /// The whole exchange, as the demo opens.
    pub fn new() -> Self {
        Self {
            answer: Signal::labeled("markdown answer", Some(RESPONSE.to_owned())),
            script: Script::new("markdown replay"),
        }
    }

    fn replay(&self) {
        // JavaScript's `split(/(?<=\s)/)`: each chunk keeps the white space after it.
        let chunks: Vec<&'static str> = RESPONSE.split_inclusive(char::is_whitespace).collect();
        let count = chunks.len();
        // The demo's interval runs once more after the last word to stop itself.
        let steps = std::iter::once((0, 0))
            .chain((1..=count).map(|k| (WORD, k)))
            .chain(std::iter::once((WORD, count)))
            .collect();
        let answer = self.answer;
        self.script.play(frames(steps, move |k: &usize| {
            answer.set((*k > 0).then(|| chunks.get(..*k).unwrap_or_default().concat()));
        }));
    }

    pub fn view(&self) -> Div {
        let me = self.clone();
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .min_height(448.0)
            .width(pct(100.0))
            .max_width(448.0)
            .gap(16.0)
            .padding_y(24.0)
            .text_size(14.0)
            .line_height(20.0)
            .child(user_turn(QUESTION))
            .child({
                let answer = self.answer;
                gui::component::show(
                    move || answer.with(Option::is_some),
                    move || {
                        let p = MessageProps::default();
                        message(p, |root| {
                            root.content(|content| {
                                content.child(gui::component::dynamic_view(
                                    move || answer.get().unwrap_or_default(),
                                    move |source| typeset(source, answer),
                                ))
                            })
                        })
                    },
                )
            })
            .child(replay(&self.script, move || me.replay()).named("markdown-replay"))
    }
}

/// `source` as the demo's comark renders it inside `.typeset`: paragraphs
/// with inline code, and each fence as a code block whose copy button waits
/// for the closing fence while the answer streams.
fn typeset(source: &str, answer: Signal<Option<String>>) -> Div {
    let mut blocks: Vec<Element> = Vec::new();
    let mut runs: Vec<Span> = Vec::new();
    let mut fence: Option<(String, String)> = None;
    for event in Parser::new(source) {
        match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                let language = match kind {
                    CodeBlockKind::Fenced(l) => l.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                fence = Some((language, String::new()));
            }
            Event::Text(t) => match &mut fence {
                Some((_, code)) => code.push_str(&t),
                None => runs.push(span(t.to_string())),
            },
            Event::Code(c) => runs.push(inline_code(&c)),
            Event::SoftBreak | Event::HardBreak => runs.push(span(" ")),
            Event::End(TagEnd::Paragraph) => {
                blocks.push(text("").spans(std::mem::take(&mut runs)).into_element());
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some((language, code)) = fence.take() {
                    blocks.push(code_block_of(&language, &code, answer).into_element());
                }
            }
            _ => {}
        }
    }
    // A stream cut mid-block shows what has arrived.
    if let Some((language, code)) = fence.take() {
        blocks.push(code_block_of(&language, &code, answer).into_element());
    }
    if !runs.is_empty() {
        blocks.push(text("").spans(runs).into_element());
    }
    let gap = FLOW * SIZE;
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .min_width(0.0)
        .text_size(SIZE)
        .line_height(SIZE * LEADING)
        .text_color(crate::palette_color(shadcn::theme::ColorRole::Foreground))
        .children(
            blocks
                .into_iter()
                .enumerate()
                .map(|(i, b)| div().min_width(0.0).when(i > 0, |d| d.margin_top(gap)).child(b)),
        )
}

/// The demo's `MarkdownCode`: `rounded-sm bg-muted px-1 py-0.5 font-mono text-[0.9em]`.
fn inline_code(code: &str) -> Span {
    let em = 0.9 * SIZE;
    span(code.to_owned())
        .font_family(FontFamily::GEIST_MONO)
        .text_size(em)
        .line_height(em * LEADING)
        .background(crate::palette_color(shadcn::theme::ColorRole::Muted))
        .radius(6.0)
        .padding_x(4.0)
        .padding_y(2.0)
}

/// The demo's `MarkdownCodeBlock`: the language as its title, a copy button
/// that waits for the closing fence (`incomplete`), the highlighted lines.
fn code_block_of(language: &str, code: &str, answer: Signal<Option<String>>) -> Div {
    let p = CodeBlockProps::default();
    let code = code.strip_suffix('\n').unwrap_or(code);
    let title = if language.is_empty() { "text" } else { language };
    code_block(p, CodeBlockContentProps::default(), highlighted_lines(code, language))
        .header(
            None,
            title,
            [code_block_copy_button(move || {
                answer.with_untracked(|answer| {
                    answer
                        .as_deref()
                        .unwrap_or_default()
                        .lines()
                        .skip_while(|l| !l.starts_with("```"))
                        .skip(1)
                        .take_while(|l| !l.starts_with("```"))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
            })
            .disabled(move || {
                answer.with(|answer| {
                    answer
                        .as_deref()
                        .unwrap_or_default()
                        .lines()
                        .filter(|l| l.starts_with("```"))
                        .count()
                        < 2
                })
            })],
        )
        .build()
}
