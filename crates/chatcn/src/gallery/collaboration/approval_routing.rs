//! Approval routing gallery.

use super::{agent, person};
use crate::collaboration::{ApprovalRoutingProps, ApprovalStep, ApprovalStepStatus, CollabMember, approval_routing};
use crate::gallery::{example, page_frame};
use gui::{Element, Scenario, ScenarioError};

/// Render the examples.
pub fn render() -> Element {
    gui::prelude::IntoElement::into_element(gui::component::once::component(|| {
        let examples = {
            let props = ApprovalRoutingProps::default()
                .requester(agent())
                .action("void the second charge".into())
                .rule("Billing operations, then finance".into())
                .current_user_id(person().id)
                .steps(vec![
                    ApprovalStep {
                        id: "ops".into(),
                        approvers: vec![person()],
                        label: Some("Billing operations".into()),
                        status: ApprovalStepStatus::Waiting,
                        ..ApprovalStep::default()
                    },
                    ApprovalStep {
                        id: "fin".into(),
                        approvers: vec![CollabMember::new("noor", "Noor Haddad")],
                        label: Some("Finance".into()),
                        ..ApprovalStep::default()
                    },
                ]);
            [
                example("Your decision", approval_routing(props.clone())),
                example(
                    "Declined",
                    approval_routing(props.steps(vec![ApprovalStep {
                        id: "decision".into(),
                        approvers: vec![person()],
                        status: ApprovalStepStatus::Declined,
                        decided_by: Some(person()),
                        note: Some("The charge already settled.".into()),
                        ..ApprovalStep::default()
                    }])),
                ),
            ]
        };
        page_frame("Approval routing", "", examples)
    }))
}

/// Drive the gallery preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "approval-routing-approve")?;
    s.frame("finance-next")?;
    Ok(())
}
