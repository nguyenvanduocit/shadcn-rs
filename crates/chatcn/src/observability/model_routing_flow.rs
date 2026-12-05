//! How requests move from product features to models and outcomes.

use std::collections::BTreeMap;

use gui::component::each;
use gui::component::once::component;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, Role, text_bound};

use crate::agents::format_count;
use crate::data::{
    ChartHeadline, DataTone, SankeyChartProps, SankeyFlow, SankeyLink, SankeyLinkColor, SankeyNode, SankeyNodeValue,
    sankey_chart,
};
use crate::theme::use_chatcn;

use super::parts::{col, fd64};

/// Request count traveling along one complete route.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoutingFlow {
    /// Product feature that originated the request.
    pub feature: String,
    /// Model that handled the request.
    pub model: String,
    /// Result of the request.
    pub outcome: String,
    /// Number of requests on this route.
    pub requests: u64,
}

/// The data and presentation of a routing flow.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ModelRoutingFlowProps {
    /// Full routes and their request counts.
    pub flows: Vec<RoutingFlow>,
    /// Outcomes drawn in the failure tone by default.
    pub failure_outcomes: Vec<String>,
    /// Tone overrides keyed by outcome label.
    pub outcome_tones: BTreeMap<String, DataTone>,
    /// Chart caption.
    pub title: String,
    /// Override for the headline figure.
    pub headline: Option<ChartHeadline>,
    /// Names for the three chart columns.
    pub columns: [String; 3],
    /// When to mark the ribbon direction.
    pub flow: SankeyFlow,
    /// How ribbons take their colours.
    pub link_color: SankeyLinkColor,
    /// Quantity displayed alongside node labels.
    pub node_value: SankeyNodeValue,
    /// Chart height in pixels.
    pub height: f32,
}

impl Default for ModelRoutingFlowProps {
    fn default() -> Self {
        Self {
            flows: Vec::new(),
            failure_outcomes: vec!["Failed".to_owned()],
            outcome_tones: BTreeMap::new(),
            title: "Model routing".to_owned(),
            headline: None,
            columns: ["Feature".to_owned(), "Model".to_owned(), "Outcome".to_owned()],
            flow: SankeyFlow::default(),
            link_color: SankeyLinkColor::default(),
            node_value: SankeyNodeValue::default(),
            height: 320.0,
        }
    }
}

impl ModelRoutingFlowProps {
    setters!(
        flows: Vec<RoutingFlow>,
        failure_outcomes: Vec<String>,
        outcome_tones: BTreeMap<String, DataTone>,
        title: String,
        headline: Option<ChartHeadline>,
        columns: [String; 3],
        flow: SankeyFlow,
        link_color: SankeyLinkColor,
        node_value: SankeyNodeValue,
        height: f32,
    );

    fn chart(&self) -> SankeyChartProps {
        let mut nodes = BTreeMap::new();
        let mut links = BTreeMap::<_, u64>::new();
        let mut outcomes = BTreeMap::<_, u64>::new();
        let mut requests = 0_u64;
        for route in self.flows.iter().filter(|route| route.requests != 0) {
            let feature = format!("feature:{}", route.feature);
            let model = format!("model:{}", route.model);
            let outcome = format!("outcome:{}", route.outcome);
            nodes.insert(feature.clone(), (&route.feature, false));
            nodes.insert(model.clone(), (&route.model, false));
            nodes.insert(outcome.clone(), (&route.outcome, true));
            for edge in [(feature, model.clone()), (model, outcome)] {
                let weight = links.entry(edge).or_default();
                *weight = weight.saturating_add(route.requests);
            }
            let weight = outcomes.entry(&route.outcome).or_default();
            *weight = weight.saturating_add(route.requests);
            requests = requests.saturating_add(route.requests);
        }
        let leader = outcomes
            .iter()
            .filter(|(name, _)| !self.failure_outcomes.iter().any(|failure| failure == **name))
            .max_by_key(|(_, count)| *count)
            .map(|(name, _)| *name);
        let nodes = nodes
            .into_iter()
            .map(|(id, (label, outcome))| {
                let tone = outcome.then(|| {
                    self.outcome_tones.get(label).copied().unwrap_or_else(|| {
                        if self.failure_outcomes.contains(label) {
                            DataTone::Bad
                        } else if leader == Some(label) {
                            DataTone::Good
                        } else {
                            DataTone::Warn
                        }
                    })
                });
                SankeyNode::new(id, label).tone(tone)
            })
            .collect();
        SankeyChartProps::default()
            .nodes(nodes)
            .links(
                links
                    .into_iter()
                    .map(|((from, to), count)| SankeyLink::new(from, to, fd64(count)))
                    .collect(),
            )
            .columns(self.columns.to_vec())
            .flow(self.flow)
            .link_color(self.link_color)
            .node_value(self.node_value)
            .height(self.height)
            .title(&self.title)
            .unit("requests")
            .headline(
                self.headline
                    .clone()
                    .or_else(|| Some(ChartHeadline::new(format_count(requests), "requests"))),
            )
    }
}

/// Draw the request ribbons and expose the original routes to assistive technology.
pub fn model_routing_flow<M>(props: impl IntoValue<ModelRoutingFlowProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        col(0.0)
            .named("model-routing-flow")
            .position(Position::Relative)
            .child(sankey_chart(move || data.with(ModelRoutingFlowProps::chart)))
            .child(
                col(0.0)
                    .role(Role::Table)
                    .aria_label("Request paths")
                    .size(1.0)
                    .overflow(Overflow::Hidden)
                    .position(Position::Absolute)
                    .opacity(0.0)
                    .pass_through()
                    .text_color(move || c.get().fg)
                    .child(each(
                        move || data.with(|p| p.flows.clone().into_iter().enumerate().collect::<Vec<_>>()),
                        |(index, _)| *index,
                        move |item| {
                            col(0.0).role(Role::Row).child(
                                text_bound(move || {
                                    item.with_item(|(_, route)| {
                                        format!(
                                            "{} to {} to {}: {} requests",
                                            route.feature,
                                            route.model,
                                            route.outcome,
                                            format_count(route.requests)
                                        )
                                    })
                                })
                                .role(Role::Cell),
                            )
                        },
                    )),
            )
    })
    .into_element()
}
