mod stream;

use gui::prelude::*;
use gui::{Bind, Div, Icon, Model, ScenarioError, Signal, div, icon, span, text};
use shadcn::{
    Button, ButtonSize, ButtonVariant, CodeBlockContentProps, CodeBlockLineVariant, CodeBlockProps, CodeBlockSize,
    CodeBlockVariant, MessageProps, TraceStatus, button, code_block, code_block_copy_button, message, tabs, trace,
    trace_collapsible, trace_icon, trace_line, trace_title,
};

use super::thread::{user_turn, wait};
use crate::{Render, Shot, demo, page};

const COMMAND: &str = "pnpm add ai @ai-sdk/react zod";
const INSTALL: &str = "$ pnpm add ai @ai-sdk/react zod
Packages: +14
Progress: resolved 412, reused 398, downloaded 14, added 14, done
Done in 2.8s using pnpm v10.18.0";
const BUILD: &str = r#"$ pnpm build
> next build

 ✓ Compiled successfully in 4.2s
 ✓ Generating static pages (12/12)

Route (app)                Size  First Load JS
┌ ○ /                    1.9 kB         112 kB
├ ○ /_not-found           993 B         103 kB
└ ƒ /api/chat             141 B         102 kB"#;
const PACKAGE: &str = r#"{
  "name": "chat",
  "private": true,
  "scripts": {
    "dev": "next dev",
    "build": "next build"
  }
}"#;
const PATCH: &str = r#" export function Greeting({ name }: { name: string }) {
-  return <p>Hello, {name}</p>
+  return <p className="text-sm text-muted-foreground">
+    Hello, {name}!
+  </p>
 }"#;
const DEPENDENCIES: &str = r#"$ pnpm add ai @ai-sdk/react zod
Progress: resolved 412, reused 398, downloaded 14, added 14, done
dependencies:
+ @ai-sdk/react 3.0.12
+ ai 6.0.12
+ zod 4.1.12
Done in 2.8s using pnpm v10.18.0"#;
const ERROR: &str = r#"TypeError: Cannot read properties of undefined (reading 'map')
    at MessageList (components/message-list.tsx:18:22)
    at renderWithHooks (react-dom.development.js:16305:18)"#;
const OUTPUT: &str = r#"$ pnpm add ai @ai-sdk/react zod
Progress: resolved 412, reused 398, downloaded 14, added 14, done
Done in 2.8s using pnpm v10.18.0"#;
const TOO_LARGE: &str = "Error: The model \"anthropic/claude-sonnet-4.5\" returned an error: Request too large. The prompt is 212,431 tokens and the context window is 200,000 tokens. Remove some messages or summarize the conversation and try again.";
const NEXT_CONFIG: &str = r#"export default {
  experimental: {
    reactCompiler: true,
    viewTransition: true,
  },
  images: {
    remotePatterns: [{ hostname: "avatars.githubusercontent.com" }],
  },
}"#;
const PROJECTS: &str = r#"  if (!session) {
    redirect("/login")
  }

  const projects = await db.project.findMany({
    where: { ownerId: session.user.id },
    orderBy: { updatedAt: "desc" },
  })

  return <ProjectList projects={projects} />
}"#;
const CHAT_ROUTE: &str = r#"import { streamText } from "ai"

export async function POST(request: Request) {
  const { messages } = await request.json()

  const result = streamText({
    model: "anthropic/claude-sonnet-4.5",
    system: "You are a helpful assistant. Answer in one short paragraph.",
    messages,
  })

  return result.toUIMessageStreamResponse()
}"#;
const CHAT_ROUTE_SHORT: &str = r#"import { streamText } from "ai"

export async function POST(request: Request) {
  const { messages } = await request.json()

  const result = streamText({
    model: "anthropic/claude-sonnet-4.5",
    messages,
  })

  return result.toUIMessageStreamResponse()
}"#;
const CHAT_ROUTE_ONE_LINE: &str = r#"import { streamText } from "ai"

export async function POST(request: Request) {
  const { messages } = await request.json()
  const result = streamText({ model: "anthropic/claude-sonnet-4.5", messages })

  return result.toUIMessageStreamResponse()
}"#;
const LINT: &str = r#"$ pnpm lint
apps/web/components/message-list.tsx
  18:22  error  'messages' is possibly 'undefined'. Add a guard before calling map  @typescript-eslint/no-unsafe-call
  42:7   warning  React Hook React.useEffect has a missing dependency: 'scrollToBottom'  react-hooks/exhaustive-deps

✖ 2 problems (1 error, 1 warning)"#;
const TESTS: &str = "$ pnpm test
\x1B[32m\u{2713}\x1B[39m src/format.test.ts \x1B[2m(4 tests)\x1B[22m
\x1B[32m\u{2713}\x1B[39m src/parse.test.ts \x1B[2m(7 tests)\x1B[22m
\x1B[31m\u{2717}\x1B[39m src/stream.test.ts \x1B[2m(3 tests | 1 failed)\x1B[22m

\x1B[31mAssertionError: expected 'hello' to be 'hello world'\x1B[39m

Tests  \x1B[31m1 failed\x1B[39m | \x1B[32m13 passed\x1B[39m (14)";
const WEATHER: &str = r#"{
  "location": "San Francisco",
  "temperature": 18,
  "unit": "celsius",
  "conditions": ["fog", "wind"]
}"#;
const SAMPLES: [(&str, &str, &str); 3] = [
    (
        "css",
        "app/globals.css",
        r#"@import "tailwindcss";

:root {
  --radius: 0.625rem;
}"#,
    ),
    (
        "python",
        "main.py",
        r#"def greet(name: str) -> str:
    return f"Hello, {name}!""#,
    ),
    (
        "text",
        "notes.txt",
        "A language that is not in the list renders as plain text.",
    ),
];
const CHAT_COMPONENT: &str = r#""use client"

import * as React from "react"
import { useChat } from "@ai-sdk/react"

import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"

export function Chat() {
  const [input, setInput] = React.useState("")
  const { messages, sendMessage, status } = useChat()

  return (
    <div className="flex flex-col gap-4">
      {messages.map((message) => (
        <div key={message.id}>
          {message.parts.map((part, index) =>
            part.type === "text" ? <p key={index}>{part.text}</p> : null
          )}
        </div>
      ))}
      <form
        onSubmit={(event) => {
          event.preventDefault()
          sendMessage({ text: input })
          setInput("")
        }}
      >
        <Input value={input} onChange={(event) => setInput(event.target.value)} />
        <Button disabled={status !== "ready"}>Send</Button>
      </form>
    </div>
  )
}"#;
/// `CodeBlockTabsDemo`'s files: value, title, language, code.
const FILES: [(&str, &str, &str, &str); 3] = [
    ("route", "app/api/chat/route.ts", "ts", CHAT_ROUTE_ONE_LINE),
    (
        "chat",
        "components/chat.tsx",
        "tsx",
        r#""use client"

import { useChat } from "@ai-sdk/react"

export function Chat() {
  const { messages } = useChat()

  return <MessageList messages={messages} />
}"#,
    ),
    ("env", ".env.local", "bash", "AI_GATEWAY_API_KEY=your-api-key"),
];
const INSTALL_AND_RUN: &str = "pnpm add ai @ai-sdk/react zod
pnpm dev";
const NODE_VERSION: &str = "$ node --version
v24.18.0";
const ADDRESS_IN_USE: &str = "$ pnpm dev
Error: listen EADDRINUSE: address already in use :::3000
    at Server.setupListenHandle [as _listen2] (node:net:1908:16)";

/// `w-full max-w-md`.
fn frame() -> Div {
    div().width(pct(100.0)).max_width(448.0)
}

fn plain() -> CodeBlockContentProps {
    CodeBlockContentProps::default()
}

fn wrapped() -> CodeBlockContentProps {
    plain().wrap(true)
}

fn numbered() -> CodeBlockContentProps {
    plain().line_numbers(true)
}

/// A block with a header: title (and icon), a copy button, then the code.
fn titled(
    p: CodeBlockProps,
    glyph: Option<Icon>,
    title: &str,
    copy: Option<&str>,
    c: CodeBlockContentProps,
    code: &str,
    language: &str,
) -> Div {
    code_block(p, c, code)
        .language(language)
        .header(glyph, title, copy.map(code_block_copy_button))
        .build()
}

/// The wrap toggle: `aria-pressed:text-foreground`.
fn wrap_button(wrap: &Signal<bool>) -> Button {
    let toggle = *wrap;
    let button = button(ButtonVariant::Ghost, ButtonSize::IconXs);
    let interaction = button.interaction();
    let th = shadcn::use_theme();
    button
        .named("wrap-lines")
        .text_color(move || {
            if interaction.hovered() {
                Some(th.colors().accent_foreground)
            } else if toggle.get() {
                Some(th.colors().foreground)
            } else {
                None
            }
        })
        .child(icon(Icon::WrapText).size(12.0))
        .on_click(move |_| toggle.update(|w| *w = !*w))
}

/// With wrapping enabled the code cells inherit white-space from the viewport.
fn wrap_content(content: Div, wrap: Signal<bool>) -> Div {
    content
        .nowrap(move || !wrap.get())
        .overflow_x(move || if wrap.get() { Overflow::Hidden } else { Overflow::Scroll })
        .mask(move || {
            Some(gui::style::MaskImage::ScrollFade(
                ScrollFade::new(if wrap.get() { Axis::Vertical } else { Axis::Horizontal })
                    .start(true)
                    .end(true)
                    .size(None),
            ))
        })
}

/// The download button. Vue saves the code as a file; `gui` has no way to
/// save one yet, so it is drawn and takes focus but saves nothing.
fn download_button() -> Button {
    button(ButtonVariant::Ghost, ButtonSize::IconXs).child(icon(Icon::Download).size(12.0))
}

/// `output` without its ANSI escapes (`/\x1B\[[\d;]*m/g`), as the copy button copies it.
fn ansi_plain(output: &str) -> String {
    let mut plain = String::with_capacity(output.len());
    let mut rest = output;
    while let Some(at) = rest.find("\x1B[") {
        plain.push_str(rest.get(..at).unwrap_or_default());
        let after = rest.get(at.saturating_add(2)..).unwrap_or_default();
        let params = after
            .find(|c: char| !(c.is_ascii_digit() || c == ';'))
            .unwrap_or(after.len());
        rest = match after.get(params..) {
            Some(tail) if tail.starts_with('m') => tail.get(1..).unwrap_or_default(),
            _ => {
                plain.push_str("\x1B[");
                after
            }
        };
    }
    plain.push_str(rest);
    plain
}

/// `[01] GET /api/chat 200 in 12ms`, forty of them.
fn logs() -> String {
    (1..=40_usize)
        .map(|n| {
            let ms = 12_usize.saturating_add(n.saturating_sub(1).saturating_mul(7) % 40);
            format!("[{n:02}] GET /api/chat 200 in {ms}ms")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `CodeBlockShowMoreDemo` (`scroll: false`) and `CodeBlockShowMoreScrollDemo`:
/// the Vue file folded to `max-h-64`; expanded it shows in full, or scrolls
/// inside `max-h-96`.
fn show_more(expanded: &Signal<bool>, scroll: bool) -> Div {
    let p = CodeBlockProps::default();
    let expanded = *expanded;
    let block = code_block(p, numbered(), CHAT_COMPONENT)
        .language("tsx")
        .content_style(move |content| {
            content
                .max_height(move || {
                    if !expanded.get() {
                        Length::Px(256.0)
                    } else if scroll {
                        Length::Px(384.0)
                    } else {
                        Length::Auto
                    }
                })
                .overflow_y(move || {
                    if expanded.get() && scroll {
                        Overflow::Scroll
                    } else {
                        Overflow::Hidden
                    }
                })
                .mask(move || {
                    (!expanded.get() || scroll).then_some(gui::style::MaskImage::ScrollFade(
                        ScrollFade::new(Axis::Vertical).start(true).end(true).size(None),
                    ))
                })
        });
    let toggle = expanded;
    frame().child(
        block
            .header(None, "components/chat.tsx", [code_block_copy_button(CHAT_COMPONENT)])
            .footer(|footer| {
                footer.justify_content(Justify::Center).child(
                    button(ButtonVariant::Ghost, ButtonSize::Xs)
                        .child(icon(Icon::ChevronDown).rotate(move || if expanded.get() { 180.0 } else { 0.0 }))
                        .child(gui::text_bound(move || {
                            if expanded.get() { "Show less" } else { "Show more" }.to_owned()
                        }))
                        .on_click(move |_| toggle.update(|o| *o = !*o)),
                )
            }),
    )
}

/// One step of `CodeBlockTraceDemo`: a command, open on its output.
fn ran(open: &Signal<bool>, failed: bool, title: &str, output: &str) -> gui::Element {
    let p = CodeBlockProps::default().size(CodeBlockSize::Sm).variant(if failed {
        CodeBlockVariant::Destructive
    } else {
        CodeBlockVariant::Default
    });
    let line = trace_line(failed.then_some(TraceStatus::Error))
        .child(trace_icon(icon(Icon::Terminal)))
        .child(trace_title(title));
    trace_collapsible()
        .model(Model::bind(*open))
        .trigger(failed, line)
        .content(|c| {
            c.child(
                code_block(p, wrapped(), output)
                    .content_style(|c| c.max_height(256.0))
                    .build(),
            )
        })
        .into_element()
}

/// typeset's inline code at `size` px: `0.85em`, `bg-muted`,
/// `padding: 0.125em 0.3em`, `border-radius: min(var(--radius) * 0.6, 0.35em)`.
fn typeset_code(code: &str, size: f32) -> gui::Span {
    let em = 0.85 * size;
    span(code)
        .font_family(FontFamily::GEIST_MONO)
        .text_size(em)
        .line_height(em)
        .background(crate::palette_color(shadcn::theme::ColorRole::Muted))
        .radius((10.0_f32 * 0.6).min(0.35 * em))
        .padding_x(0.3 * em)
        .padding_y(0.125 * em)
}

/// `CodeBlockTypesetDemo`: `.typeset` at 16px, its heading, prose with
/// inline code, and a code block placed in the flow.
fn typeset() -> Div {
    const SIZE: f32 = 16.0;
    let flow = 1.25 * SIZE;
    let p = CodeBlockProps::default();
    let prose = |d: gui::Text| d.line_height(1.75 * SIZE);
    frame()
        .text_size(SIZE)
        .line_height(1.75 * SIZE)
        .child(
            text("Stream a response")
                .text_size(1.125 * SIZE)
                .line_height(1.125 * SIZE * 1.45)
                .font_weight(600),
        )
        .child(
            prose(text("Create a route handler that calls "))
                .span(typeset_code("streamText", SIZE))
                .span(" and returns the stream to the client.")
                // `h3 + *`: the heading owns `1em` below it.
                .margin_top(SIZE),
        )
        .child(
            code_block(p, numbered(), CHAT_ROUTE_ONE_LINE)
                .language("ts")
                // A component in the flow takes the flow above it, in its own `text-sm`.
                .margin_top(1.25 * 14.0)
                .header(
                    Some(Icon::FileCode),
                    "app/api/chat/route.ts",
                    vec![code_block_copy_button(CHAT_ROUTE_ONE_LINE).into_element()],
                )
                .build(),
        )
        .child(
            prose(text("The "))
                .span(typeset_code("useChat", SIZE))
                .span(" hook reads the stream on the client and renders the answer while it is written.")
                .margin_top(flow),
        )
}

/// The demo's state, kept across renders.
struct State {
    wrap: Signal<bool>,
    wrap_lint: Signal<bool>,
    more: Signal<bool>,
    more_scroll: Signal<bool>,
    ran: Signal<bool>,
    failed: Signal<bool>,
    streaming: stream::Streaming,
    markdown: stream::MarkdownChat,
}

pub fn render() -> Render {
    let s = State {
        wrap: Signal::labeled("chat route wrap", false),
        wrap_lint: Signal::labeled("lint wrap", true),
        more: Signal::labeled("show more", false),
        more_scroll: Signal::labeled("show more scroll", false),
        ran: Signal::new(true),
        failed: Signal::new(true),
        streaming: stream::Streaming::new(),
        markdown: stream::MarkdownChat::new(),
    };
    let d = CodeBlockProps::default();
    let sm = d.size(CodeBlockSize::Sm);
    let destructive = d.variant(CodeBlockVariant::Destructive);
    let patch_lines: Vec<_> = PATCH.lines().collect();
    let patch = patch_lines
        .iter()
        .map(|line| line.get(1..).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");
    page(
        "Code block",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(32.0)
            .child(demo(
                "CodeBlockHeaderDemo.vue",
                div().width(pct(100.0)).max_width(448.0).child(titled(
                    d,
                    Some(Icon::Terminal),
                    "Terminal",
                    Some(COMMAND),
                    plain(),
                    INSTALL,
                    "",
                )),
            ))
            .child(demo(
                "CodeBlockBasicDemo.vue",
                frame().child(code_block(d, plain(), BUILD).build()),
            ))
            .child(demo(
                "CodeBlockLineNumbersDemo.vue",
                frame().child(code_block(d, numbered(), PACKAGE).build()),
            ))
            .child(demo(
                "CodeBlockDiffDemo.vue",
                frame().child(
                    code_block(d, plain(), patch)
                        .mark(
                            move |i, _| match patch_lines.get(i).and_then(|line| line.chars().next()) {
                                Some('+') => CodeBlockLineVariant::Added,
                                Some('-') => CodeBlockLineVariant::Removed,
                                _ => CodeBlockLineVariant::Default,
                            },
                        )
                        .header(None, "components/greeting.tsx", [code_block_copy_button(PATCH)])
                        .build(),
                ),
            ))
            .child(demo(
                "CodeBlockFloatingActionsDemo.vue",
                frame().child(
                    code_block(d, plain(), DEPENDENCIES)
                        .floating_actions(|actions| [actions.copy_button(DEPENDENCIES)])
                        .build(),
                ),
            ))
            .child(demo(
                "CodeBlockDestructiveDemo.vue",
                frame().child(titled(destructive, None, "Error", Some(ERROR), wrapped(), ERROR, "")),
            ))
            .child(demo(
                "CodeBlockSizeDemo.vue",
                frame()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(titled(
                        d,
                        Some(Icon::Terminal),
                        "Terminal",
                        Some(OUTPUT),
                        wrapped(),
                        OUTPUT,
                        "",
                    ))
                    .child(titled(
                        sm,
                        Some(Icon::Terminal),
                        "Terminal",
                        Some(OUTPUT),
                        wrapped(),
                        OUTPUT,
                        "",
                    )),
            ))
            .child(demo(
                "CodeBlockWrapDemo.vue",
                frame()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(code_block(d, plain(), TOO_LARGE).build())
                    .child(code_block(d, wrapped(), TOO_LARGE).build()),
            ))
            .child(demo(
                "CodeBlockHighlightedLinesDemo.vue",
                frame().child(
                    code_block(d, numbered(), NEXT_CONFIG)
                        .mark(|i, _| {
                            if matches!(i, 2 | 3) {
                                CodeBlockLineVariant::Highlighted
                            } else {
                                CodeBlockLineVariant::Default
                            }
                        })
                        .build(),
                ),
            ))
            .child(demo(
                "CodeBlockStartLineDemo.vue",
                frame().child(titled(
                    d,
                    None,
                    "app/dashboard/page.tsx",
                    None,
                    numbered().start_line(995),
                    PROJECTS,
                    "tsx",
                )),
            ))
            .child(demo("CodeBlockDemo.vue", {
                let signal = s.wrap;
                let p = d;
                div().width(pct(100.0)).max_width(512.0).child(
                    code_block(p, numbered().wrap(true), CHAT_ROUTE)
                        .language("ts")
                        .mark(|i, _| {
                            if (5..=9).contains(&i) {
                                CodeBlockLineVariant::Highlighted
                            } else {
                                CodeBlockLineVariant::Default
                            }
                        })
                        .content_style(move |content| wrap_content(content, signal))
                        .header(
                            Some(Icon::FileCode),
                            "app/api/chat/route.ts",
                            vec![
                                wrap_button(&signal).into_element(),
                                download_button().into_element(),
                                code_block_copy_button(CHAT_ROUTE).into_element(),
                            ],
                        )
                        .build(),
                )
            }))
            .child(demo("CodeBlockActionsDemo.vue", {
                let signal = s.wrap_lint;
                let p = d;
                frame().child(
                    code_block(p, plain().wrap(true), LINT)
                        .content_style(move |content| wrap_content(content, signal))
                        .header(
                            Some(Icon::Terminal),
                            "Terminal",
                            vec![
                                wrap_button(&signal).into_element(),
                                download_button().into_element(),
                                code_block_copy_button(LINT).into_element(),
                            ],
                        )
                        .build(),
                )
            }))
            .child(demo(
                "CodeBlockAnsiDemo.vue",
                frame().child(titled(
                    d,
                    Some(Icon::Terminal),
                    "Terminal",
                    Some(&ansi_plain(TESTS)),
                    wrapped(),
                    TESTS,
                    "ansi",
                )),
            ))
            .child(demo("CodeBlockHeightDemo.vue", {
                let p = d;
                let logs = logs();
                frame().child(
                    code_block(p, plain(), &logs)
                        .header(None, "Logs", vec![code_block_copy_button(logs.clone()).into_element()])
                        .content_style(|c| {
                            c.max_height(192.0)
                                .mask(ScrollFade::new(Axis::Vertical).start(true).end(true).size(None))
                        })
                        .build(),
                )
            }))
            .child(demo(
                "CodeBlockHighlightingDemo.vue",
                frame().child(titled(d, None, "getWeather output", None, plain(), WEATHER, "json")),
            ))
            .child(demo(
                "CodeBlockLanguagesDemo.vue",
                frame()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .children(
                        SAMPLES.map(|(language, title, code)| titled(d, None, title, None, plain(), code, language)),
                    ),
            ))
            .child(demo("CodeBlockChatDemo.vue", {
                let p = MessageProps::default();
                frame()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .text_size(14.0)
                    .line_height(20.0)
                    .child(user_turn("How do I stream a response?"))
                    .child(message(p, |root| {
                        root.content(|content| {
                            content
                                .gap(12.0)
                                .child(text("Create a route handler that returns the stream:"))
                                .child(titled(
                                    d,
                                    None,
                                    "app/api/chat/route.ts",
                                    Some(CHAT_ROUTE_SHORT),
                                    plain(),
                                    CHAT_ROUTE_SHORT,
                                    "ts",
                                ))
                                .child(text("The client reads it with useChat."))
                        })
                    }))
            }))
            .child(demo("CodeBlockShowMoreDemo.vue", show_more(&s.more, false)))
            .child(demo("CodeBlockShowMoreScrollDemo.vue", show_more(&s.more_scroll, true)))
            .child(demo(
                "CodeBlockTabsDemo.vue",
                tabs(Bind::default_value("route".to_owned()), move |cx| {
                    std::iter::once(cx.list(|l| {
                        FILES
                            .map(|(value, title, _, _)| l.trigger(value, title.rsplit('/').next().unwrap_or(title)))
                            .into_iter()
                            .collect()
                    }))
                    .chain(FILES.iter().map(move |(value, title, language, code)| {
                        cx.content(*value)
                            .child(titled(d, None, title, Some(code), numbered(), code, language))
                            .finish()
                    }))
                    .collect::<Vec<_>>()
                })
                .width(pct(100.0))
                .max_width(448.0),
            ))
            .child(demo(
                "CodeBlockTraceDemo.vue",
                frame().child(
                    trace()
                        .child(ran(&s.ran, false, "Ran node --version", NODE_VERSION))
                        .child(ran(&s.failed, true, "Failed to run pnpm dev", ADDRESS_IN_USE)),
                ),
            ))
            .child(demo(
                "CodeBlockRTLDemo.vue",
                frame()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .text_size(14.0)
                    .line_height(20.0)
                    .direction(Direction::Rtl)
                    .child(text("ثبّت الحزم، ثم شغّل خادم التطوير."))
                    .child(titled(
                        d,
                        Some(Icon::Terminal),
                        "الطرفية",
                        Some(INSTALL_AND_RUN),
                        numbered(),
                        INSTALL_AND_RUN,
                        "bash",
                    )),
            ))
            .child(demo("CodeBlockTypesetDemo.vue", typeset()))
            .child(demo("CodeBlockStreamingDemo.vue", s.streaming.view()))
            .child(demo("CodeBlockMarkdownDemo.vue", s.markdown.view())),
    )
}

/// The centre of the first node named `name` in the last frame.
fn named(s: &Shot, name: &str) -> Result<(f32, f32), ScenarioError> {
    s.last()
        .nodes
        .iter()
        .find(|n| n.name == Some(name))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .map(|b| (b.x + b.width / 2.0, b.y + b.height / 2.0))
        .ok_or_else(|| ScenarioError::TextNotFound(name.to_owned()))
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = named(s, "code-block-copy-button")?;
    s.hover(x, y);
    s.frame("hover copy")?;
    s.click(x, y);
    s.frame("copied")?;
    if gui::clipboard::paste().as_deref() != Some(COMMAND) {
        return Err(ScenarioError::Unhandled(
            "the copy button did not put the command on the clipboard".to_owned(),
        ));
    }
    let (x, y) = named(s, "wrap-lines")?;
    s.click(x, y);
    s.frame("chat route wrapped")?;
    s.click_text("Show more")?;
    s.frame("shown in full")?;
    s.click_text("chat.tsx")?;
    s.frame("chat tab")?;
    s.click_text("Ran node --version")?;
    s.frame("output folded")?;
    s.click_text("Replay")?;
    wait(s, 400);
    s.frame("blocks streaming")?;
    let (x, y) = named(s, "markdown-replay")?;
    s.click(x, y);
    wait(s, 900);
    s.frame("answer streaming")?;
    Ok(())
}
