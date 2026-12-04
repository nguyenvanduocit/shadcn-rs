//! Playground: the elements of chatcn's Playground category, laid out as [`crate::composer`] is. Callers write
//! `chatcn::playground::generation_stats(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

mod parts;

mod generation_stats;

pub use generation_stats::{
    FinishReason, GENERATION_STAT_FIELDS, GenerationStatField, GenerationStatsProps, GenerationStatsVariant,
    generation_stats,
};
mod api_key_input;
pub use api_key_input::{
    ApiKeyCheck, ApiKeyInput, ApiKeySave, ApiKeySaved, ApiKeyStatus, ApiKeyValidation, CleanedKey, KeyDescription,
    KeyFormat, api_key_formats, api_key_input, clean_pasted_key, describe_key,
};
mod eval_results;
pub use eval_results::{
    EvalBaseline, EvalCase, EvalFigure, EvalFilter, EvalMetrics, EvalResults, EvalSort, EvalSortKey, EvalStatus,
    eval_delta, eval_figures, eval_order, eval_results,
};
mod model_parameters;
pub use model_parameters::{
    MODEL_PARAMETER_FIELDS, ModelParameterConfig, ModelParameterField, ModelParameterSpec, ModelParameters,
    ModelParametersDensity, ModelParametersPartial, ModelParametersPreset, ModelParametersValue,
    model_parameter_presets, model_parameters, parse_stop, show_stop,
};
mod response_compare;
pub use response_compare::{
    CompareBody, CompareResponse, CompareStatus, ResponseCompare, ResponseCompareVote, response_compare,
};
mod retrieved_chunks;
pub use retrieved_chunks::{
    ChunkSort, RetrievedChunk, RetrievedChunks, highlight_chunk_terms, query_terms, retrieved_chunks,
};
mod system_prompt_editor;
pub use system_prompt_editor::{PromptSave, PromptVersion, SystemPromptEditor, prompt_variables, system_prompt_editor};
mod prompt_template;
pub use prompt_template::{
    PromptTemplate, PromptTemplateLayout, PromptVariable, PromptVariableKind, TemplateVariable, fill_template,
    prompt_template, template_variables,
};

pub use parts::{format_cost, format_percent, format_speed, format_time, group_digits};
