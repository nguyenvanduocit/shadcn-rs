//! The two code-block demos that write themselves out: `CodeBlockStreamingDemo`
//! (five blocks typed three characters at a time) and `CodeBlockMarkdownDemo`
//! (a chat answer in Markdown, a word at a time, its fence a code block).

use std::ops::Range;
use std::rc::Rc;

use gui::prelude::*;
use gui::{Div, Icon, Signal, Span, div, icon, span};
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
use shadcn::{
    ButtonSize, ButtonVariant, CodeBlockContentProps, CodeBlockLineVariant, CodeBlockProps, MessageProps, button,
    code_block, code_block_copy_button, message,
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
                move || streamed(block, start, length, end),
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
fn streamed(block: &'static Block, start: usize, length: Signal<usize>, end: usize) -> Div {
    let source = move || {
        let written = length.get().min(end).saturating_sub(start);
        let code = block
            .code
            .get(..block.code.floor_char_boundary(written))
            .unwrap_or_default();
        if block.diff {
            code.split('\n')
                .map(|r| r.get(1..).unwrap_or_default())
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            code.to_owned()
        }
    };
    let prefixes: Vec<_> = block.code.lines().map(|line| line.chars().next()).collect();
    let p = CodeBlockProps::default();
    let c = CodeBlockContentProps::default().line_numbers(block.line_numbers);
    code_block(p, c, source)
        .language(block.language)
        .mark(move |i, _| {
            if block.diff {
                match prefixes.get(i) {
                    Some(Some('+')) => CodeBlockLineVariant::Added,
                    Some(Some('-')) => CodeBlockLineVariant::Removed,
                    _ => CodeBlockLineVariant::Default,
                }
            } else if block.highlight.contains(&i) {
                CodeBlockLineVariant::Highlighted
            } else {
                CodeBlockLineVariant::Default
            }
        })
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
    answer: Rc<MarkdownAnswer>,
    script: Script,
}

impl MarkdownChat {
    /// The whole exchange, as the demo opens.
    pub fn new() -> Self {
        Self {
            answer: Rc::new(MarkdownAnswer::new()),
            script: Script::new("markdown replay"),
        }
    }

    fn replay(&self) {
        // JavaScript's `split(/(?<=\s)/)`: each chunk keeps the white space after it.
        let mut offset = 0_usize;
        let steps = std::iter::once((0, 0))
            .chain(RESPONSE.split_inclusive(char::is_whitespace).map(|chunk| {
                offset = offset.saturating_add(chunk.len());
                (WORD, offset)
            }))
            .chain(std::iter::once((WORD, RESPONSE.len())))
            .collect();
        let answer = Rc::clone(&self.answer);
        self.script.play(frames(steps, move |end| answer.reveal(*end)));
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
                let answer = Rc::clone(&self.answer);
                let visible = answer.visible;
                gui::component::show(
                    move || visible.get() > 0,
                    move || {
                        let p = MessageProps::default();
                        message(p, |root| {
                            root.content(|content| content.child(typeset(Rc::clone(&answer))))
                        })
                    },
                )
            })
            .child(replay(&self.script, move || me.replay()).named("markdown-replay"))
    }
}

/// The replay has a fixed script. Parse it once and reveal its blocks by byte offset.
struct MarkdownAnswer {
    blocks: Vec<MarkdownBlock>,
    visible: Signal<usize>,
}

impl MarkdownAnswer {
    fn new() -> Self {
        let blocks = markdown_blocks(RESPONSE);
        Self {
            visible: Signal::new(blocks.len()),
            blocks,
        }
    }

    fn reveal(&self, cursor: usize) {
        let count = self.blocks.partition_point(|b| b.show_at <= cursor);
        // Update the previous tail and newly visible blocks. On a rewind only the
        // new tail survives partially revealed. A re-entering block is refreshed here.
        let start = self.visible.get_untracked().min(count).saturating_sub(1);
        gui::batch(|| {
            for block in self.blocks.get(start..count).unwrap_or_default() {
                block.progress.set(cursor.min(block.end));
            }
            self.visible.set(count);
        });
    }
}

struct MarkdownBlock {
    show_at: usize,
    end: usize,
    content: MarkdownContent,
    progress: Signal<usize>,
}

enum MarkdownContent {
    Paragraph(Vec<(Range<usize>, String, bool)>),
    Fence { language: String, body: Range<usize> },
}

fn markdown_blocks(source: &str) -> Vec<MarkdownBlock> {
    let mut blocks = Vec::new();
    let mut runs = Vec::new();
    let mut fence = None;
    for (event, range) in Parser::new(source).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                let (language, start) = match kind {
                    CodeBlockKind::Fenced(l) => {
                        let start = source
                            .get(range.clone())
                            .and_then(|s| s.find('\n'))
                            .map_or(range.end, |i| range.start.saturating_add(i).saturating_add(1));
                        (l.into_string(), start)
                    }
                    CodeBlockKind::Indented => (String::new(), range.start),
                };
                fence = Some((language, start..start));
            }
            Event::Text(text) => match &mut fence {
                Some((_, body)) => body.end = range.end,
                None => runs.push((range, text.into_string(), false)),
            },
            Event::Code(code) => runs.push((range, code.into_string(), true)),
            Event::SoftBreak | Event::HardBreak => runs.push((range, " ".to_owned(), false)),
            Event::End(TagEnd::Paragraph) => blocks.push(MarkdownBlock {
                show_at: range.start.saturating_add(1),
                end: range.end,
                progress: Signal::new(range.end),
                content: MarkdownContent::Paragraph(std::mem::take(&mut runs)),
            }),
            Event::End(TagEnd::CodeBlock) => {
                if let Some((language, body)) = fence.take() {
                    blocks.push(MarkdownBlock {
                        show_at: body.start,
                        end: range.end,
                        progress: Signal::new(range.end),
                        content: MarkdownContent::Fence { language, body },
                    });
                }
            }
            _ => {}
        }
    }
    blocks
}

fn typeset(answer: Rc<MarkdownAnswer>) -> Div {
    let count = answer.visible;
    let gap = FLOW * SIZE;
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .min_width(0.0)
        .text_size(SIZE)
        .line_height(SIZE * LEADING)
        .text_color(crate::palette_color(shadcn::theme::ColorRole::Foreground))
        .child(gui::component::each(
            move || (0..count.get()).collect(),
            |index| *index,
            move |row| {
                let index = row.key();
                let Some(block) = answer.blocks.get(index) else {
                    return div();
                };
                let end = block.end;
                let progress = block.progress;
                let content = match &block.content {
                    MarkdownContent::Paragraph(runs) => {
                        let runs = runs.clone();
                        gui::text_spans(move || {
                            let cursor = progress.get();
                            runs.iter()
                                .take_while(|(r, _, _)| r.start < cursor)
                                .map(|(r, text, code)| {
                                    if cursor < r.end {
                                        span(RESPONSE.get(r.start..cursor).unwrap_or_default().to_owned())
                                    } else if *code {
                                        inline_code(text)
                                    } else {
                                        span(text.clone())
                                    }
                                })
                                .collect()
                        })
                        .into_element()
                    }
                    MarkdownContent::Fence { language, body } => {
                        let range = body.clone();
                        let source = move || {
                            RESPONSE
                                .get(range.start..progress.get().clamp(range.start, range.end))
                                .unwrap_or_default()
                                .to_owned()
                        };
                        code_block_of(language, source, move || progress.get() < end).into_element()
                    }
                };
                div()
                    .min_width(0.0)
                    .when(index > 0, |d| d.margin_top(gap))
                    .child(content)
            },
        ))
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
fn code_block_of(
    language: &str,
    code: impl Fn() -> String + Clone + 'static,
    incomplete: impl Fn() -> bool + 'static,
) -> Div {
    let p = CodeBlockProps::default();
    let title = if language.is_empty() { "text" } else { language };
    code_block(p, CodeBlockContentProps::default(), code.clone())
        .language(language)
        .header(
            None,
            title,
            [code_block_copy_button(move || {
                let text = code();
                text.strip_suffix('\n').unwrap_or(&text).to_owned()
            })
            .disabled(incomplete)],
        )
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_a_fence_keeps_its_block_and_hides_future_bytes() -> Result<(), gui::ScenarioError> {
        let header = RESPONSE.find("```ts\n").expect("scripted TypeScript fence");
        let body = header.saturating_add("```ts\n".len());
        let answer = Rc::new(MarkdownAnswer::new());
        answer.reveal(header.saturating_add(4));
        let view = Rc::clone(&answer);
        let mut scene = gui::Scenario::measuring(move || typeset(Rc::clone(&view)), 448, 320, 1.0)?;
        let block_id = |s: &gui::Scenario| {
            s.last()
                .nodes
                .iter()
                .find(|n| n.name == Some("code-block"))
                .map(|n| n.id)
        };
        scene.settle()?;
        assert_eq!(block_id(&scene), None, "the language is still arriving");
        scene.act("finish the header", || answer.reveal(body));
        scene.settle()?;
        let id = block_id(&scene).expect("one mounted fence");
        scene.act("append the first source token", || {
            answer.reveal(body.saturating_add(6))
        });
        scene.settle()?;
        assert_eq!(block_id(&scene), Some(id));
        let text: Vec<_> = scene
            .last()
            .nodes
            .iter()
            .filter_map(|n| match &n.content {
                gui::layout::Content::Text { content, .. } => Some(content.as_ref()),
                _ => None,
            })
            .collect();
        assert!(text.contains(&"export"), "visible text after the first chunk: {text:?}");
        assert!(
            text.iter()
                .all(|s| !s.contains("const debounced") && !s.starts_with("Pass the debounced"))
        );
        Ok(())
    }
}
