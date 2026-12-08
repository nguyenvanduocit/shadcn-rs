//! Marketing: the elements of chatcn's Marketing category, laid out as [`crate::composer`] is.

mod api_snippet;
mod hero_ascii;
mod hero_composer;
mod hero_dithered;
mod hero_live_chat;
mod hero_prompt_to_image;
mod hero_terminal_agent;
mod hero_voice;
mod pipeline_diagram;
mod section;
mod sticky_device_story;
mod usage_price_calculator;
mod use_case_switcher;

pub use api_snippet::{ApiSnippetProps, ApiSnippetRequest, ApiSnippetResponse, ApiSnippetSample, api_snippet};
pub use hero_ascii::{HeroAsciiProps, hero_ascii};
pub use hero_composer::{HeroComposerProps, HeroComposerSubmit, hero_composer};
pub use hero_dithered::{HeroDitherAlgorithm, HeroDitheredProps, HeroDitheredStat, hero_dithered};
pub use hero_live_chat::{HeroLiveChatProps, HeroLiveChatReply, hero_live_chat};
pub use hero_prompt_to_image::{HeroPromptToImageProps, PromptToImagePreset, hero_prompt_to_image};
pub use hero_terminal_agent::{HeroTerminalAgentProps, TerminalAgentBeat, TerminalAgentKind, hero_terminal_agent};
pub use hero_voice::{HeroVoiceOrb, HeroVoiceOrbState, HeroVoiceProps, HeroVoiceTurn, hero_voice};
pub use pipeline_diagram::{PipelineDiagramProps, PipelineOrientation, PipelineStep, pipeline_diagram};
pub use section::Slot as MarketingSlot;
pub use sticky_device_story::{
    StickyDeviceFrame, StickyDeviceSide, StickyDeviceStep, StickyDeviceStoryProps, sticky_device_story,
};
pub use usage_price_calculator::{
    PricePlan, Usage, UsageMeter, UsagePriceCalculatorProps, UsagePriceLabels, UsagePricePeriod, UsagePriceQuote,
    UsageRate, quote_plan, recommend_plan, usage_price_calculator,
};
pub use use_case_switcher::{UseCaseItem, UseCaseSwitcherProps, use_case_switcher};
