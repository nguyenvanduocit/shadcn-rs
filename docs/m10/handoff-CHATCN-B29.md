Status: CODED

# CHATCN-B29 · Marketing

All twelve manifest elements have a source module, a gallery `render` and `script`, and scenarios in `crates/chatcn/tests/it/marketing.rs`. The files are unwired. Only standalone rustfmt was run. Cargo, scenarios, cold checks and visual verdict remain for the verifier.

## Wiring

Append to `crates/chatcn/src/marketing/mod.rs`:

```rust
mod section;
pub use section::Slot as MarketingSlot;
mod sticky_device_story;
pub use sticky_device_story::{StickyDeviceFrame, StickyDeviceSide, StickyDeviceStep, StickyDeviceStoryProps, sticky_device_story};
mod hero_voice;
pub use hero_voice::{HeroVoiceOrb, HeroVoiceOrbState, HeroVoiceProps, HeroVoiceTurn, hero_voice};
mod hero_composer;
pub use hero_composer::{HeroComposerProps, HeroComposerSubmit, hero_composer};
mod hero_live_chat;
pub use hero_live_chat::{HeroLiveChatProps, HeroLiveChatReply, hero_live_chat};
mod hero_prompt_to_image;
pub use hero_prompt_to_image::{HeroPromptToImageProps, PromptToImagePreset, hero_prompt_to_image};
mod hero_terminal_agent;
pub use hero_terminal_agent::{HeroTerminalAgentProps, TerminalAgentBeat, TerminalAgentKind, hero_terminal_agent};
mod hero_ascii;
pub use hero_ascii::{HeroAsciiProps, hero_ascii};
mod hero_dithered;
pub use hero_dithered::{HeroDitherAlgorithm, HeroDitheredProps, HeroDitheredStat, hero_dithered};
mod use_case_switcher;
pub use use_case_switcher::{UseCaseItem, UseCaseSwitcherProps, use_case_switcher};
mod pipeline_diagram;
pub use pipeline_diagram::{PipelineDiagramProps, PipelineOrientation, PipelineStep, pipeline_diagram};
mod api_snippet;
pub use api_snippet::{ApiSnippetProps, ApiSnippetRequest, ApiSnippetResponse, ApiSnippetSample, api_snippet};
mod usage_price_calculator;
pub use usage_price_calculator::{PricePlan, Usage, UsageMeter, UsagePriceCalculatorProps, UsagePriceLabels, UsagePricePeriod, UsagePriceQuote, UsageRate, quote_plan, recommend_plan, usage_price_calculator};
```

`crates/chatcn/src/gallery/marketing/mod.rs` is new and already contains the twelve module declarations and their `PAGES` entries.

In `crates/chatcn/src/gallery/mod.rs`, add `pub mod marketing;` and add to `PAGES`:

```rust
Category {
    title: "Marketing",
    pages: marketing::PAGES,
},
```

In `crates/chatcn/tests/it/main.rs`, add `mod marketing;`.

## Per element

Each source file is under `crates/chatcn/src/marketing/`. Its gallery file uses the same basename under `crates/chatcn/src/gallery/marketing/`. The export block above lists the public items per file.

| File | Scenarios | Verifier focus |
| --- | --- | --- |
| `sticky_device_story.rs` | `sticky_device_story_step_centers_its_screen` | Uses a windowed, dedicated scroll panel. Check first/last centering, keyboard focus through windowed rows and the compact inline branch. |
| `hero_voice.rs` | `hero_voice_interrupt_cancels_the_pending_turn` | Explicit host callbacks bridge audio synthesis and microphone metering. Check cancellation and one completed caption per turn with a real host. |
| `hero_composer.rs` | `hero_composer_example_submits_the_selected_text`, `hero_composer_disabled_binding_retains_the_draft` | Reuses PromptInput's IME guard and model picker. The placeholder changes in place. Check disabled controls, attachment picker response and focus on chip activation. |
| `hero_live_chat.rs` | `hero_live_chat_replay_keeps_one_recorded_prompt` | The transcript uses Conversation's windowed scroller. Check replay and draft takeover together with tool calls and sources. |
| `hero_prompt_to_image.rs` | `hero_prompt_to_image_announces_the_ready_preset` | Presets supply decoded image and reveal stages. Check window visibility pause and width/height stability across image loads. |
| `hero_terminal_agent.rs` | `hero_terminal_agent_skip_finishes_once` | Uses windowed beats, conditionally rendered diff/step parts and follow state. Check first view start and skip/replay in both motion modes. |
| `hero_ascii.rs` | `hero_ascii_completion_is_reported_once` | Caller supplies decoded screenshots and character rows. Compare reveal pacing and theme crossfade with the previews. |
| `hero_dithered.rs` | `hero_dithered_custom_media_keeps_the_caption` | Accepts a precomputed pair or processes Pixels with Atkinson or Bayer 8. Compare hover/focus opacity and ordered cell spacing. |
| `use_case_switcher.rs` | `use_case_switcher_removes_the_previous_demo` | Uses the tabs primitive for responsive orientation with the same selection and the same mounted panel across the width breakpoint. Check narrow arrow keys and wide arrow keys after resize. |
| `pipeline_diagram.rs` | `pipeline_diagram_pause_keeps_the_current_step` | Uses a shared clock sample per leg for packets and line fill. Check RTL placement, reduced motion and controlled pause. |
| `api_snippet.rs` | `api_snippet_stopping_cancels_the_scripted_reply`, `api_snippet_ignores_a_stopped_request_then_holds_the_new_loader` | Real requests echo the request sequence to a GUI port. Check duplicate, stale and slow replies and Ctrl/Cmd+Enter from the code pane. |
| `usage_price_calculator.rs` | `usage_price_calculator_recommends_the_cheapest_covering_plan`, `usage_price_calculator_quotes_yearly_overage_after_discount` | Uses the slider primitive to expose meter-specific labels and value text. Check log endpoints, Home/End, controlled refusal and period formatting. |

## Engine gaps and known differences

- Sticky device story pins the device beside an internal scroll list. Discovering and tracking an arbitrary ancestor's scrollport, and smooth scroll-to-row for pointer activation, need engine support. Centered activation currently uses a windowed-list jump.
- Visibility-sensitive sections use the measured window intersection and host-provided visibility where exposed. The measurement does not account for every nested scroll clip. Confirm its behavior in the gallery scroller.
- Hero live chat starts when visible. The stream API has start and stop but no pause/resume or rate override for an existing script. The entry run uses its authored timing, while speed applies to takeover replies.
- Hero voice uses a native meter visualization by default and accepts a custom orb. The host owns microphone consent, capture and speech output. No recording or speech synthesis is built into the element.
- Hero composer hands file picking to the host. Placeholder rotation is a bound text swap. API snippets use a port for live replies, so a stopped or superseded run ignores the response even when transport proceeds.
- Hero ASCII takes typed text rows with the decoded image. Prompt-to-image takes typed reveal frames. Native forced-colors detection and arbitrary image URL decoding were not available to these components.
- The calculator uses the existing ISO minor-unit formatter, with German and French separators handled locally. General locale data and digit-roll animation remain differences from the web demo.

## Self-check

- Matched the 27 owned Rust files against the GUI, primitives, shadcn, and chatcn source signatures. Checked the gallery builders and scenario calls against their definitions and the test support module.
- Fixed the live-region type, the signal writes for the stream handle without equality, and gallery title arguments that must be owned strings. Added missing public API documentation and made the touched index and timer arithmetic explicit.
- Standalone rustfmt passed. Cargo and scenarios remain pending verifier execution.
