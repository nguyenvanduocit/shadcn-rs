//! Composer: the elements of chatcn's Composer category. Callers write `chatcn::composer::send_button(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

mod attachment;
mod drop_zone;
mod files;
pub(crate) mod glyphs;
mod pie;
mod prompt_input;
mod send_button;

pub use attachment::{AttachmentProps, AttachmentStatus, AttachmentVariant, attachment, attachment_list};
pub use drop_zone::{
    DropState, DropZoneLabels, DropZoneProps, DropZoneVariant, drop_zone, drop_zone_overlay, drop_zone_page,
};
pub use files::{Accept, ComposerFile, FileDrop, FileRejection, FileRules, FileSource, RejectReason};
pub use prompt_input::{
    PromptInput, PromptInputButton, PromptInputHandle, PromptInputProps, PromptInputVariant, PromptSubmit, SubmitOn,
    prompt_input, prompt_input_attach_button, prompt_input_button, prompt_input_submit, use_prompt_input,
};
pub use send_button::{SendButtonLabels, SendButtonProps, SendButtonShape, SendButtonSize, SendStatus, send_button};

// Pickers and meters: each element adds its `mod` and `pub use` lines below this one.
mod model_picker;
mod picker_parts;
pub use model_picker::{
    ModelCapability, ModelOption, ModelPicker, ModelPickerLabels, ModelPickerProps, ModelPickerSize, ModelProvider,
    ProviderMark, model_picker,
};
mod reasoning_effort;
pub use reasoning_effort::{
    EffortOption, ReasoningEffort, ReasoningEffortProps, ReasoningEffortSize, ThinkToggle, ThinkToggleProps,
    reasoning_effort, think_toggle,
};
mod mode_switcher;
pub use mode_switcher::{
    ComposerMode, ModeChips, ModeChipsProps, ModeSwitcher, ModeSwitcherProps, composer_modes, mode_chips,
    mode_placeholder, mode_switcher,
};
mod context_chips;
pub use context_chips::{ContextChipsProps, ContextItem, ContextKind, context_chips};
mod character_counter;
pub use character_counter::{
    CharacterCounterProps, CounterMode, CounterState, CounterVariant, Estimate, character_counter, counter_state,
    estimate_tokens, grapheme_count,
};
mod token_estimate;
pub use token_estimate::{TokenEstimateLabels, TokenEstimateProps, TokenModel, TokenStatus, token_estimate};
mod dictation_button;
pub use dictation_button::{DictationButtonProps, DictationError, DictationSize, DictationState, dictation_button};
mod persona_picker;
pub use persona_picker::{
    Persona, PersonaPicker, PersonaPickerLabels, PersonaPickerProps, PersonaSubmit, PersonaTool, ToolAccess,
    persona_picker,
};
mod schedule_send;
pub use schedule_send::{
    Repeat, Schedule, SchedulePreset, ScheduleSend, ScheduleSendLabels, ScheduleSendProps, ScheduleSubmit,
    schedule_send, when_text,
};
pub(crate) mod zone;
pub use zone::{DaylightRule, ScheduleZone};

// Rich text and menus: each element adds its `mod` and `pub use` lines below this one.
mod inline_chip;
pub use inline_chip::{InlineChipKind, InlineChipProps, inline_chip};
pub use prompt_input::{PromptEditor, TextBox};
mod mention_menu;
pub use mention_menu::{
    MentionItem, MentionMenuHandle, MentionMenuProps, MenuSide, Trigger, fuzzy, mention_menu, trigger_at,
    trigger_dismissal,
};
mod slash_menu;
pub use slash_menu::{SlashCommand, SlashKind, SlashMenuProps, slash_argument_hint, slash_menu};
pub(crate) mod rich_prompt_input;
pub use rich_prompt_input::{
    CommandUse, RichChip, RichPromptInput, RichPromptInputHandle, RichPromptInputProps, RichPromptValue, RichSegment,
    rich_prompt_input, rich_prompt_input_menu_button, use_rich_prompt_input,
};
mod prompt_autocomplete;
pub use prompt_autocomplete::{
    AcceptHow, CompletionRequest, PromptAutocomplete, PromptAutocompleteLabels, PromptAutocompleteProps,
    prompt_autocomplete,
};
mod template_composer;
pub use template_composer::{
    ComposerTemplate, Slot, SlotInfo, TemplateComposer, TemplateComposerLabels, TemplateComposerProps, TemplatePart,
    TemplateSubmit, template_blanks, template_composer, template_draft,
};
mod prompt_enhancer;
pub use prompt_enhancer::{
    DiffPart, EnhanceRequest, PromptChange, PromptDiff, PromptEnhancer, PromptEnhancerLabels, PromptEnhancerProps,
    Reviewed, compose_prompt, diff_prompt, prompt_enhancer,
};

// Composites: each element adds its `mod` and `pub use` lines below this one.
mod upload_queue;
pub use upload_queue::{
    UploadQueue, UploadQueueFile, UploadQueueProps, UploadQueueVariant, UploadStatus, format_bytes_of, format_speed,
    format_time_left, upload_queue, upload_queue_item,
};
mod multimodal_tray;
pub use multimodal_tray::{
    MultimodalTray, MultimodalTrayLabels, MultimodalTrayProps, TrayItem, TrayItemKind, TrayKind, TraySketch,
    TraySubmit, multimodal_tray,
};
mod region_capture;
pub use region_capture::{
    PixelRect, RegionCapture, RegionCaptureLabels, RegionCaptureProps, RegionCaptureResult, RegionRect, region_capture,
};
mod pill_composer;
pub use pill_composer::{PillAlign, PillAnchor, PillComposer, PillComposerLabels, PillComposerProps, pill_composer};
mod search_composer;
pub use search_composer::{
    SearchComposer, SearchComposerLabels, SearchComposerProps, SearchRecency, SearchScope, SearchSubmit,
    search_composer, search_recencies, search_scopes,
};
mod steer_input;
pub use steer_input::{SteerInput, SteerInputLabels, SteerInputProps, SteerSubmit, middle_cut, steer_input};
mod cli_composer;
pub use cli_composer::{
    CliCommand, CliCommandCall, CliComposer, CliComposerLabels, CliComposerProps, CliSubmit, cli_composer,
    parse_command,
};
mod inline_edit_box;
pub(crate) use inline_edit_box::rebase;
pub use inline_edit_box::{
    DefaultEdit, EditAccepted, EditRequest, InlineEditBox, InlineEditBoxLabels, InlineEditBoxProps, inline_edit_box,
};
mod voice_first_composer;
pub use voice_first_composer::{
    VoiceFirstComposer, VoiceFirstComposerProps, VoiceFirstLabels, VoiceFirstSubmit, VoiceMode, voice_first_composer,
};
