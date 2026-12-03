//! Agent config editor: a draft two changes away from Production, with the prompt's word diff; then a draft that
//! matches Production, and a publish that fails with how to fix it.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::agents::{AgentConfig, AgentConfigEditorProps, AgentConfigVersion, ConfigOption, agent_config_editor};
use crate::gallery::agents::samples::stack;
use crate::gallery::{click_named, example, page_frame};

const HOUR: u64 = 3_600;
const NOW: Duration = Duration::from_secs(30 * 24 * HOUR);

const PROMPT: &str = "You are the support agent for an online store. Answer from the help center first and cite the \
                      article. Never promise refunds; open a ticket for a person instead. Keep answers under 120 words.";

/// The production config.
pub fn production() -> AgentConfig {
    AgentConfig::new("Support agent", "sonnet")
        .prompt(PROMPT.to_owned())
        .tools(vec!["search_docs".to_owned(), "create_ticket".to_owned()])
}

/// v13 (Staging), v12 (Production), v11.
pub fn versions() -> Vec<AgentConfigVersion> {
    vec![
        AgentConfigVersion::new("v13", "v13", production().temperature(0.5))
            .tag(Some("Staging".to_owned()))
            .author("Ines Moreau".to_owned())
            .saved_at(NOW.saturating_sub(Duration::from_secs(3 * HOUR))),
        AgentConfigVersion::new("v12", "v12", production())
            .tag(Some("Production".to_owned()))
            .author("Tomas Lind".to_owned())
            .saved_at(NOW.saturating_sub(Duration::from_secs(2 * 24 * HOUR))),
        AgentConfigVersion::new("v11", "v11", production().max_tokens(600))
            .author("Tomas Lind".to_owned())
            .saved_at(NOW.saturating_sub(Duration::from_secs(9 * 24 * HOUR))),
    ]
}

/// The models and tools offered.
pub fn options() -> (Vec<ConfigOption>, Vec<ConfigOption>) {
    (
        vec![
            ConfigOption::new("sonnet", "Claude Sonnet 5.5"),
            ConfigOption::new("haiku", "Claude Haiku 5"),
        ],
        ["search_docs", "create_ticket", "query_postgres", "refund_order"]
            .into_iter()
            .map(|t| ConfigOption::new(t, t))
            .collect(),
    )
}

fn props() -> AgentConfigEditorProps {
    let (models, tools) = options();
    AgentConfigEditorProps::new(versions(), models, tools).now(Some(NOW))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let draft = Signal::new(
            production()
                .prompt(PROMPT.replace("120 words.", "90 words. Ask one clarifying question when the order number is missing."))
                .tools(vec!["search_docs".to_owned(), "create_ticket".to_owned(), "query_postgres".to_owned()]),
        );
        let live = stack(820.0, 0.0).child(
            agent_config_editor(props().on_publish(|_, reply| reply.done("Published v14 to Production.")))
                .model(draft),
        );
        let states = stack(820.0, 40.0)
            .child(agent_config_editor(props().on_publish(|_, reply| reply.done("Published."))).default_value(production()))
            .child(
                agent_config_editor(props().on_publish(|_, reply| {
                    reply.failed("Couldn\u{2019}t publish: refund_order needs an approval rule. Add one in Policies, then publish again.");
                }))
                .default_value(production().temperature(0.9)),
            );
        page_frame(
            "Agent config editor",
            "An agent's prompt, model, tools and parameters with versions, a diff against Production and publish.",
            [example("Agent config editor", live), example("States", states)],
        )
    })
    .into_element()
}

/// Publish the draft.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "agent-config-publish")?;
    s.frame("published")?;
    Ok(())
}
