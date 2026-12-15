Status: CODED (chatbot and coding_agent wired and verified; six blocks still unwired)

## Wired

`chatbot` and `coding_agent` are declared in `blocks/mod.rs`, listed in the gallery's Blocks category and tested
in `tests/it/blocks.rs` (plain and `GUI_COLD_CHECK=1`). Their fixes: the composer test clicks
`prompt-input-textarea`; `chat_surface` uses `ToolRenderers::all()` (the media renderers are unwired); clippy
findings; `ChatSlots::key` is a `KeyHook`. Still unwired, for their verifier: ai_product_hero, ai_pricing, faq,
research_agent, agent_ops, app_builder. Their scenarios wait in `tests/it/blocks_unwired.rs` (not declared).

## Wiring

Add the following declarations to `crates/chatcn/src/blocks/mod.rs`.

```rust
mod chatbot;
pub use chatbot::{BlockSlot, BlockPrompt, BlockAttachment, BlockUpload, BlockChatActions, ChatbotHeader, ChatbotProps, chatbot};
mod ai_product_hero;
pub use ai_product_hero::{HeroRunStep, HeroRunMetric, AiProductHeroRun, AiProductHeroProps, ai_product_hero};
mod ai_pricing;
pub use ai_pricing::{AiPricingBilling, AiPricingPlan, AiPricingModel, AiPricingSelection, AiPricingQuote, ai_pricing_quote, AiPricingProps, ai_pricing};
mod faq;
pub use faq::{FaqLink, FaqItem, FaqAskStatus, FaqAsked, FaqLayout, FaqVariant, FaqSize, FaqType, FaqLabels, FaqProps, faq};
mod coding_agent;
pub use coding_agent::{CodingWorkspaceTab, CodingWorkspace, CodingAgentProps, coding_agent};
mod research_agent;
pub use research_agent::{ResearchView, ResearchToolKind, ResearchSearch, ResearchState, ResearchAgentProps, research_agent};
mod agent_ops;
pub use agent_ops::{AgentOpsRun, AgentOpsNotification, AgentOpsProps, agent_ops};
mod app_builder;
pub use app_builder::{AppBuilderView, AppBuilderFile, AppBuilderVersion, AppBuilderPreview, AppBuilderPromptFormat, AppBuilderProps, app_builder};
```

The new [gallery module](../../crates/chatcn/src/gallery/blocks/mod.rs) contains all eight pages and its `PAGES` slice. Add `pub mod blocks;` to `crates/chatcn/src/gallery/mod.rs` and add the category entry below.

```rust
Category {
    title: "Blocks",
    pages: blocks::PAGES,
},
```

Add `mod blocks;` to `crates/chatcn/tests/it/main.rs`. The crate already declares `pub mod blocks;`.

## Elements

- [chatbot.rs](../../crates/chatcn/src/blocks/chatbot.rs) exports `BlockSlot, BlockPrompt, BlockAttachment, BlockUpload, BlockChatActions, ChatbotHeader, ChatbotProps, chatbot`. Scenario `chatbot_starter_submits_once_while_awaiting_the_runtime`. Windowed conversation, model and effort controls, tool dispatch, file policy, approvals, delayed thinking and response actions.
- [ai_product_hero.rs](../../crates/chatcn/src/blocks/ai_product_hero.rs) exports `HeroRunStep, HeroRunMetric, AiProductHeroRun, AiProductHeroProps, ai_product_hero`. Scenario `ai_product_hero_script_reaches_approval_and_replay_resets_the_metric`. Scripted approvals, run status, named steps and metric recovery with a replay control.
- [ai_pricing.rs](../../crates/chatcn/src/blocks/ai_pricing.rs) exports `AiPricingBilling, AiPricingPlan, AiPricingModel, AiPricingSelection, AiPricingQuote, ai_pricing_quote, AiPricingProps, ai_pricing`. Scenario `ai_pricing_quote_applies_monthly_credits_and_rounds_minor_unit_overage`. Exact minor-unit checkout estimates, model and billing selection, limits, a credit meter and a model comparison.
- [faq.rs](../../crates/chatcn/src/blocks/faq.rs) exports `FaqLink, FaqItem, FaqAskStatus, FaqAsked, FaqLayout, FaqVariant, FaqSize, FaqType, FaqLabels, FaqProps, faq`. Scenario `faq_arrows_move_focus_and_single_disclosure_closes_previous_answer`. Keyed disclosures, link fragments, keyboard navigation, Markdown answers and one in-flight Ask gate.
- [coding_agent.rs](../../crates/chatcn/src/blocks/coding_agent.rs) exports `CodingWorkspaceTab, CodingWorkspace, CodingAgentProps, coding_agent`. Scenario `coding_agent_enter_queues_a_request_while_the_active_run_continues`. File and terminal panels from tool parts, queue, context meter, permission modes, and activity follow.
- [research_agent.rs](../../crates/chatcn/src/blocks/research_agent.rs) exports `ResearchView, ResearchToolKind, ResearchSearch, ResearchState, ResearchAgentProps, research_agent`. Scenario `research_agent_materializes_the_latest_report_data_part`. Plan, search and report with lists and tables from typed parts, windowed search groups, found/read/cited source filters, mode-aware composer and view tabs.
- [agent_ops.rs](../../crates/chatcn/src/blocks/agent_ops.rs) exports `AgentOpsRun, AgentOpsNotification, AgentOpsProps, agent_ops`. Scenario `agent_ops_chooses_the_run_that_needs_input_and_can_open_another`. Run inbox, composite approval identity, guarded decisions across panes, responsive detail and notification delivery.
- [app_builder.rs](../../crates/chatcn/src/blocks/app_builder.rs) exports `AppBuilderView, AppBuilderFile, AppBuilderVersion, AppBuilderPreview, AppBuilderPromptFormat, AppBuilderProps, app_builder`. Scenario `app_builder_publish_tracks_live_version_availability`. Versioned file tree and source, host preview, selection and comment tools, restore and guarded publish.

## Dependencies and engine gaps

- The shared conversation extends the standard tool map with `crate::media::tool_image_gen_renderers`, as listed in the [B36 handoff](handoff-CHATCN-B36.md). Wire B36 first. The remaining dependencies are existing component paths.
- Chat creation/reset and native file selection, upload and byte access stay with the host. The runtime adapter exposes no public reset or file-send API, so the New chat action uses the callback, and attachment-aware send uses `BlockChatActions`. File picker completion uses `FileDrop`; uploads are reconciled by attachment id.
- The hero can delay startup through a host visibility input. The current stream API supports replay and stop, so resuming an offscreen script from its cursor needs a visibility and pause/resume contract. The host also owns external links, FAQ fragment navigation and live preview rendering. Desktop preview accepts version-address or HTML metadata without executing it.
- Pricing amounts are minor units. The block includes currency scale and decimal-separator handling. Full locale-specific formatting and sticky first-column comparison need follow-up.
- Verify native focus return after narrow pane changes, live-region timing, section content and exact demo geometry after wiring. Responsive panes use the existing splitter. The chat draft is owned by the block so hiding a pane retains text. Full viewport resize and mobile keyboard overlap depend on the host window.

## Verification

The eight element modules, gallery pages and focused scenarios are unwired. Rustfmt was applied to the new Rust files. Compilation, plain and cold scenarios, and visual comparison remain for the verifier. No Cargo, tests, scoreboard or verdict ran.

## Self-check

- Coding Agent, Research Agent and App Builder now transfer existing reactive values through `ChatbotProps` fields. App Builder passes the preview error through a getter and explicitly collects context chips and versions as vectors.
- The Coding Agent gallery now supplies the context meter's required breakdown argument. Removed unused imports from FAQ and App Builder.
- Checked the local declarations, callback and enum types, gallery script APIs and scenario helpers. The files remain unwired and compilation and scenarios remain for the verifier.
