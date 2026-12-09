Status: CODED

# CHATCN-B51 Templates

B51 adds nine run-once templates, nine gallery pages and nine interaction scenarios. Shared entry points are pending verifier wiring. Cargo, scenarios, verdicts and score commands were not run.

## Wiring

In `crates/chatcn/src/templates/mod.rs`, add the following.

```rust
mod credits;
mod parts;
pub use parts::{TemplateAccount, TemplateLayout, TemplateProject};

mod observability_app;
pub use observability_app::{ObservabilityAppProps, ObsView, ObsTraceFilter, ObsAlertState, ObsTrace, ObsAlert, ObsIncident, ObsUsageData, observability_app};
mod eval_platform_app;
pub use eval_platform_app::{EvalPlatformAppProps, EvpView, EvpPlaygroundTab, EvpReviewTab, EvpRunState, EvpDataset, EvpExperiment, EvpScorerInfo, EvpReview, eval_platform_app};
mod knowledge_workspace_app;
pub use knowledge_workspace_app::{KnowledgeWorkspaceAppProps, KwView, KwPanel, KwSource, KwCitation, KwQuestion, KwAnswer, KwTurn, knowledge_workspace_app};
mod video_studio_app;
pub use video_studio_app::{VideoStudioAppProps, VsView, VsProject, VsModel, VideoStill, VideoTake, VsExportRequest, video_studio_app};
mod voice_agent_console;
pub use voice_agent_console::{VoiceAgentConsoleProps, ConsoleView, ConsoleTab, ConsoleDraft, ConsoleAgent, ConsoleModel, ConsoleScenario, ConsoleCall, voice_agent_console};
mod tts_studio_app;
pub use tts_studio_app::{TtsStudioAppProps, SpeechStudioView, SpeechVoicesTab, SpeechProject, SpeechUpgrade, SpeechExportRequest, tts_studio_app};
mod image_studio_app;
pub use image_studio_app::{ImageStudioAppProps, StudioImageAction, StudioImageCollection, StudioImageModel, StudioImageGroup, StudioImageUpgrade, StudioImageRequest, image_studio_app};
mod ai_saas_starter;
pub use ai_saas_starter::{AiSaasStarterProps, SaasRoute, SaasUser, ai_saas_starter};
mod ai_product_site;
pub use ai_product_site::{AiProductSiteProps, ProductAction, ProductFaq, ai_product_site};
```

The new `crates/chatcn/src/gallery/templates/mod.rs` declares all nine page modules and their `PAGES` entries. Add `pub mod templates;` to `crates/chatcn/src/gallery/mod.rs` and add `Category { title: "Templates", pages: templates::PAGES },` to its `PAGES` list. Add `mod templates;` to `crates/chatcn/tests/it/main.rs`. The crate already declares the Templates category.

## Elements and scenarios

| Element file in `src/templates` | Public entry | Scenario in `tests/it/templates.rs` | Dependency or verification note |
| --- | --- | --- | --- |
| `observability_app.rs` | `observability_app`, `ObservabilityAppProps` | `observability_app_journey` | Observability and Shell are wired.  |
| `eval_platform_app.rs` | `eval_platform_app`, `EvalPlatformAppProps` | `eval_platform_app_journey` | Eval and Shell are wired. Imported datasets use a windowed read-only case view.  |
| `knowledge_workspace_app.rs` | `knowledge_workspace_app`, `KnowledgeWorkspaceAppProps` | `knowledge_workspace_app_journey` | B34 AudioOverview exports plus the wired Knowledge and Content categories. Citation tokens open through Markdown and the evidence rail. Check citation-to-PDF focus and source revision changes. Audio Overview comes from B34. |
| `video_studio_app.rs` | `video_studio_app`, `VideoStudioAppProps` | `video_studio_app_journey` | B35 Video, B28 CreditBalance/CreditTopUp. The mock render uses decoded stills and GUI-clock progress. Timeline export is host-owned. Check queue completion, placing an existing take on the edit timeline and invoking the export callback. Preview accepts decoded image sources. |
| `voice_agent_console.rs` | `voice_agent_console`, `VoiceAgentConsoleProps` | `voice_agent_console_journey` | Voice B32 exports and B34 SpeechSettings/VoiceLibrary. Calls use the wired transcript and audio player because the dedicated B33 call-detail fork has no published source or handoff in this checkout. Check handoff from a saved test to its transcript and audio, and verify the editing and publishing affordances under read-only access. |
| `tts_studio_app.rs` | `tts_studio_app`, `TtsStudioAppProps` | `tts_studio_app_journey` | B34 audio studio, speech settings, voice library/design/clone, A/B and waveform editor; B28 credit balance and top-up; B26 rate-limit banner. WAV encoding and actual synthesis/playout are host I/O. Check revision invalidation during synthesis, character charging and A/B playback. File output is requested through the supplied export callback. |
| `image_studio_app.rs` | `image_studio_app`, `ImageStudioAppProps` | `image_studio_app_journey` | B36 image generation, generation settings, style picker and image edit region, plus B28 purchase and paywall pieces. B38/B43 specialized feed, viewer, and dither pieces were absent when this template was written. The template composes B36 components and a windowed group view for the same flows. Check upfront charge, retry and cancellation, and the masked edit handoff. Decoded images are provided by the host. |
| `ai_saas_starter.rs` | `ai_saas_starter`, `AiSaasStarterProps` | `ai_saas_starter_journey` | Shell, Composer, Conversation, Markdown and API key input are wired. B26 settings panel, API keys, invoices, usage and rate-limit banner, and B28 credit balance/top-up/plan picker. The sign-in, billing and keys have explicit demo defaults and host integration hooks where supplied. Check keyboard submission and resend timing in the sign-in flow. The included verification code, checkout, and chat are local fixtures. |
| `ai_product_site.rs` | `ai_product_site`, `AiProductSiteProps` | `ai_product_site_journey` | Marketing hero_live_chat, use_case_switcher, pipeline_diagram, api_snippet and usage_price_calculator; pending B29 exports. Check scroll anchors and focus with both viewport layouts. The API snippet runs a fixture by default. |

## Cross-batch exports

- B26 Settings provides `settings_panel`, `api_keys`, `invoice_table`, `usage_meter` and `rate_limit_banner`. B28 Billing's CODED handoff lists `credit_balance`, `credit_top_up`, `in_app_plan_picker` and `limit_paywall`.
- B32 Voice and B34 Audio provide the console and audio building blocks. The console composes the available transcript and player for call details.
- B35 Video and B36 Media provide the parts the studio templates compose. The image studio keeps its bounded, keyed history and image preview within this batch while the specialized elements from B38 and B43 are unavailable.
- The product site uses the `crate::marketing` exports listed in B29's CODED handoff from `hero_live_chat`, `use_case_switcher`, `pipeline_diagram`, `api_snippet` and `usage_price_calculator`. B51 depends on those exports being wired.

## Engine gaps

No engine changes are required by the implementation. The media templates model jobs on the GUI clock and accept host inputs for decoded media, synthesis, and file export. Type checking and runtime verification remain with the verifier.

## Self-check

- Reviewed the nine template files, both shared helpers, gallery pages and scenarios against local signatures and the B26, B28, B29, B32, B34, B35 and B36 handoff exports. Checked run-once and view closure bounds, callback arguments, enum matches and test helper signatures.
- Qualified the dialog constructors and sizes through `crate::primitives::dialog`. Constructed the voice transcript line before mutating its list. Updated the scenario file to use `support::ok` and to check that the PDF viewer and voice library actually opened.
- Rustfmt and source inspection were the checks for this pass. Cargo, scenarios, verdicts and the scoreboard were left to the verifier. Wire the listed cross-batch exports before compiling the templates.
