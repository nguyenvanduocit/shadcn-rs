//! Blocks assembled from the chatcn components.
use super::Page;

/// agent ops example.
pub mod agent_ops;
/// ai pricing example.
pub mod ai_pricing;
/// ai product hero example.
pub mod ai_product_hero;
/// app builder example.
pub mod app_builder;
/// chatbot example.
pub mod chatbot;
/// coding agent example.
pub mod coding_agent;
/// faq example.
pub mod faq;
/// research agent example.
pub mod research_agent;

/// Block gallery entries in batch order.
pub const PAGES: &[Page] = &[
    Page::new("chatbot", chatbot::render, chatbot::script),
    Page::new("ai-product-hero", ai_product_hero::render, ai_product_hero::script),
    Page::new("ai-pricing", ai_pricing::render, ai_pricing::script),
    Page::new("faq", faq::render, faq::script),
    Page::new("coding-agent", coding_agent::render, coding_agent::script),
    Page::new("research-agent", research_agent::render, research_agent::script),
    Page::new("agent-ops", agent_ops::render, agent_ops::script),
    Page::new("app-builder", app_builder::render, app_builder::script),
];
