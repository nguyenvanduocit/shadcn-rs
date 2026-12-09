//! A product site with interactive demos, API examples and a usage-based price calculator.
use super::parts::Source;
use super::parts::{TemplateLayout, action, button_label, col, heading, quiet, row, selected};
use crate::marketing::{
    ApiSnippetProps, ApiSnippetResponse, ApiSnippetSample, HeroLiveChatProps, PipelineDiagramProps,
    PipelineOrientation, PipelineStep, PricePlan, UsageMeter, UsagePriceCalculatorProps, UsageRate, UseCaseItem,
    UseCaseSwitcherProps, api_snippet, hero_live_chat, pipeline_diagram, usage_price_calculator, use_case_switcher,
};
use gui::Element;
use gui::component::once::component;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Div, FocusHandle, NamedKey, ScrollHandle, Signal};
use std::rc::Rc;
/// Intent emitted by a primary call to action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProductAction {
    /// The start case.
    Start,
    /// The sign in case.
    SignIn,
    /// The demo case.
    Demo,
    /// The sales case.
    Sales,
    /// The plan case.
    Plan(String),
}

/// A disclosure identified by a stable FAQ ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductFaq {
    /// Stable identifier.
    pub id: String,
    /// The question for this record.
    pub question: String,
    /// The answer for this record.
    pub answer: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Section {
    #[default]
    Home,
    Cases,
    Pipeline,
    Api,
    Pricing,
    Faq,
}
impl Section {
    const LINKS: [Self; 6] = [
        Self::Home,
        Self::Cases,
        Self::Pipeline,
        Self::Api,
        Self::Pricing,
        Self::Faq,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Cases => "Use cases",
            Self::Pipeline => "How it works",
            Self::Api => "Developers",
            Self::Pricing => "Pricing",
            Self::Faq => "FAQ",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Home => "product-nav-home",
            Self::Cases => "product-nav-cases",
            Self::Pipeline => "product-nav-pipeline",
            Self::Api => "product-nav-api",
            Self::Pricing => "product-nav-pricing",
            Self::Faq => "product-nav-faq",
        }
    }
    fn height(self, phone: bool) -> f32 {
        match (self, phone) {
            (Self::Home, false) => 710.0,
            (Self::Home, true) => 965.0,
            (Self::Cases, _) => 565.0,
            (Self::Pipeline, false) => 450.0,
            (Self::Pipeline, true) => 860.0,
            (Self::Api, _) => 630.0,
            (Self::Pricing, false) => 650.0,
            (Self::Pricing, true) => 870.0,
            (Self::Faq, _) => 560.0,
        }
    }
    fn offset(self, phone: bool) -> f32 {
        Self::LINKS
            .into_iter()
            .take_while(|item| *item != self)
            .map(|item| item.height(phone))
            .sum()
    }
}

fn site_faq() -> Vec<ProductFaq> {
    [
        (
            "sources",
            "Can I see where an answer came from?",
            "Each cited answer links to the related source passage.",
        ),
        (
            "deploy",
            "How do I integrate Fieldnote?",
            "Use the HTTP API or start from one of the examples above.",
        ),
        (
            "billing",
            "What happens when I exceed my included usage?",
            "The calculator shows overage rates and plan limits before checkout.",
        ),
    ]
    .into_iter()
    .map(|(id, q, a)| ProductFaq {
        id: id.into(),
        question: q.into(),
        answer: a.into(),
    })
    .collect()
}

fn example_run(question: &str, answer: &str) -> crate::Script {
    crate::script()
        .user(question)
        .assistant()
        .tool_call("Find source")
        .input(crate::Json::from("Fieldnote handbook"))
        .output(crate::Json::from("Matching section found"))
        .wait(std::time::Duration::from_millis(340))
        .text(answer)
        .build()
}

fn cases() -> Vec<UseCaseItem> {
    [
        (
            "support",
            "Support",
            "Answer policy questions with links to the handbook.",
            "What is our refund window?",
            "Requests qualify within 30 days under the Returns policy.",
        ),
        (
            "product",
            "Product",
            "Find launch decisions across project documents.",
            "Who signed off on the rollout?",
            "The launch brief records approval from Product and Support.",
        ),
        (
            "research",
            "Research",
            "Compare evidence while keeping the original context.",
            "What did interviewees ask for?",
            "Three participants requested an offline review mode.",
        ),
    ]
    .into_iter()
    .map(|(id, label, desc, question, answer)| UseCaseItem {
        id: id.into(),
        label: label.into(),
        description: desc.into(),
        icon: None,
        demo: Rc::new(move || {
            hero_live_chat(
                HeroLiveChatProps::default()
                    .height(360.0)
                    .stacked(true)
                    .run(example_run(question, answer)),
            )
        }),
    })
    .collect()
}

fn pipeline_steps() -> Vec<PipelineStep> {
    [
        (
            "index",
            "Index",
            "Import and index your sources.",
            "PDFs, docs and links",
        ),
        (
            "retrieve",
            "Retrieve",
            "Rank passages against the current question.",
            "Hybrid search",
        ),
        (
            "answer",
            "Answer",
            "Generate an answer and attach source citations.",
            "Evidence checked",
        ),
    ]
    .into_iter()
    .map(|(id, label, desc, item)| PipelineStep {
        id: id.into(),
        label: label.into(),
        description: desc.into(),
        icon: None,
        items: vec![item.into()],
        meta: String::new(),
    })
    .collect()
}
fn samples() -> Vec<ApiSnippetSample> {
    [("curl","cURL","bash","curl https://api.example.com/v1/answers -H 'Content-Type: application/json' -d '{\"query\": \"How do refunds work?\"}'"),
     ("js","JavaScript","javascript","await fetch('/v1/answers', { method: 'POST', body: JSON.stringify({ query: 'How do refunds work?' }) });"),
     ("py","Python","python","httpx.post('/v1/answers', json={'query': 'How do refunds work?'})")]
     .into_iter().map(|(id,label,language,code)|ApiSnippetSample{id:id.into(),label:label.into(),language:language.into(),code:code.into()}).collect()
}
fn pricing() -> (Vec<UsageMeter>, Vec<PricePlan>) {
    let meters = [
        ("answers", "Answers", "answers", 100_000.0, 1_000.0),
        ("storage", "Indexed storage", "GB", 200.0, 5.0),
    ]
    .into_iter()
    .map(|(id, label, unit, max, initial)| UsageMeter {
        id: id.into(),
        label: label.into(),
        unit: unit.into(),
        min: 0.0,
        max,
        default_value: initial,
        log: false,
        step: 1.0,
        hint: String::new(),
    })
    .collect();
    let plans = [
        ("starter", "Starter", 12.0, 1_000.0, 5.0, 10_000.0),
        ("team", "Team", 59.0, 15_000.0, 20.0, 100_000.0),
    ]
    .into_iter()
    .map(|(id, label, base, answers, storage, max)| PricePlan {
        id: id.into(),
        label: label.into(),
        base,
        included: [("answers".into(), answers), ("storage".into(), storage)]
            .into_iter()
            .collect(),
        rates: [
            (
                "answers".into(),
                UsageRate {
                    amount: 1.0,
                    per: 1000.0,
                },
            ),
            ("storage".into(), UsageRate { amount: 0.5, per: 1.0 }),
        ]
        .into_iter()
        .collect(),
        limits: [("answers".into(), max)].into_iter().collect(),
    })
    .collect();
    (meters, plans)
}
fn section(kind: Section, phone: impl Fn() -> bool + 'static, focus: FocusHandle) -> Div {
    col(14.0)
        .key(gui::key_of(kind.name()))
        .width(pct(100.0))
        .padding(22.0)
        .height(move || kind.height(phone()))
        .flex_shrink(0.0)
        .overflow(Overflow::Auto)
        .track_focus(focus)
        .tab_stop(false)
}
/// Inputs for [`ai_product_site`].
#[derive(Clone)]
#[non_exhaustive]
pub struct AiProductSiteProps {
    /// The product for this configuration.
    pub product: String,
    /// The tagline for this configuration.
    pub tagline: String,
    /// The description for this configuration.
    pub description: String,
    /// The layout for this configuration.
    pub layout: TemplateLayout,
    /// The customers for this configuration.
    pub customers: Vec<String>,
    /// The faq for this configuration.
    pub faq: Vec<ProductFaq>,
    /// Callback invoked for action.
    pub on_action: Option<gui::Callback<ProductAction>>,
}
impl Default for AiProductSiteProps {
    fn default() -> Self {
        Self {
            product: "Fieldnote".into(),
            tagline: "Answers your team can trace back to the source".into(),
            description: "Give teams evidence they can check and decisions they can share.".into(),
            layout: Default::default(),
            customers: vec!["Northstar".into(), "Outpost".into(), "Rivermark".into()],
            faq: site_faq(),
            on_action: Default::default(),
        }
    }
}
impl AiProductSiteProps {
    setters!(product: String, tagline: String, description: String, layout: TemplateLayout, customers: Vec<String>, faq: Vec<ProductFaq>, on_action: Option<gui::Callback<ProductAction>>);
}
/// Build the ai product site.
pub fn ai_product_site<M>(props: impl IntoValue<AiProductSiteProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let source = Source::new(props);
        let colors = crate::use_chatcn();
        let phone = move || match source.read(|p| p.layout) {
            TemplateLayout::Mobile => true,
            TemplateLayout::Desktop => false,
            TemplateLayout::Auto => gui::environment::window_size().is_some_and(|(width, _)| width < 768.0),
        };
        let target = Signal::new(Section::Home);
        let menu = Signal::new(false);
        let menu_focus = FocusHandle::new();
        let scroller = ScrollHandle::new();
        let anchors: [FocusHandle; 6] = std::array::from_fn(|_| FocusHandle::new());
        let current = Computed::new(move || {
            let (_, top) = scroller.offset();
            Section::LINKS
                .into_iter()
                .rev()
                .find(|kind| kind.offset(phone()) <= top + 1.0)
                .unwrap_or(Section::Home)
        });
        let visible = move |kind: Section| {
            let mobile = phone();
            let start = kind.offset(mobile);
            let top = scroller.offset().1;
            let viewport = scroller.layout().map_or(0.0, |layout| layout.bounds.height);
            top < start + kind.height(mobile) && (start == 0.0 || top + viewport > start)
        };
        let go = move |kind: Section| {
            target.set(kind);
            menu.set(false);
            let key = gui::key_of(kind.name());
            let offset = scroller
                .layout()
                .and_then(|layout| {
                    layout
                        .children
                        .iter()
                        .find(|child| child.key == Some(key))
                        .map(|child| child.bounds.y)
                })
                .unwrap_or_else(|| kind.offset(gui::untrack(phone)));
            scroller.scroll_to((0.0, offset));
            if let Some((_, handle)) = Section::LINKS
                .iter()
                .zip(anchors.iter())
                .find(|(item, _)| **item == kind)
            {
                handle.focus();
            }
        };
        let _layout = gui::watch(phone, move |mobile, _| {
            scroller.scroll_to((0.0, target.get_untracked().offset(*mobile)))
        });
        let emit = move |event: ProductAction| {
            if let Some(action) = source.now(|p| p.on_action.clone()) {
                action.call(event);
            }
        };
        let links = move || {
            Section::LINKS.into_iter().fold(row(6.0).flex_wrap(true), |nav, item| {
                nav.child(selected(
                    action(item.name(), item.label(), move || go(item)),
                    move || current.get() == item,
                ))
            })
        };
        let open_faq = Signal::new(Vec::<String>::new());
        let (meters, plans) = pricing();
        let mut hero = HeroLiveChatProps::default();
        hero.stacked = true;
        hero.height = 555.0;
        hero.run = example_run(
            "Can I change my billing contact?",
            "Yes. Open Workspace settings, then choose Billing contacts.",
        );
        hero.takeover_reply = Some(Rc::new(|_| "Try the API examples to connect your own sources.".into()));
        let hero_content = section(Section::Home, phone, anchors[0])
            .child(heading(1, move || source.read(|p| p.tagline.clone())))
            .child(quiet(colors, move || source.read(|p| p.description.clone())))
            .child(
                row(6.0)
                    .child(action("product-start", "Get started", move || {
                        emit(ProductAction::Start)
                    }))
                    .child(action("product-request-demo", "Book a demo", move || {
                        emit(ProductAction::Demo)
                    })),
            )
            .child(hero_live_chat(hero.visible(move || visible(Section::Home))))
            .child(row(12.0).flex_wrap(true).aria_label("Customers").child(each(
                move || {
                    source.read(|p| {
                        let mut seen = std::collections::HashSet::new();
                        p.customers.iter().filter(|name| seen.insert(*name)).cloned().collect()
                    })
                },
                String::clone,
                move |name| quiet(colors, move || name.item()),
            )));
        let pricing_content = usage_price_calculator(
            UsagePriceCalculatorProps::default()
                .meters(meters)
                .plans(plans)
                .yearly_discount(0.18)
                .on_select_plan(move |plan, _| emit(ProductAction::Plan(plan))),
        );
        let faq_content = section(Section::Faq, phone, anchors[5])
            .child(heading(2, || "Frequently asked questions".into()))
            .child(each(
                move || {
                    source.read(|p| {
                        let mut seen = std::collections::HashSet::new();
                        p.faq.iter().filter(|item| seen.insert(&item.id)).cloned().collect()
                    })
                },
                |item| item.id.clone(),
                move |item| {
                    let is_open = move || item.with_item(|q| open_faq.with(|all| all.contains(&q.id)));
                    col(4.0)
                        .child(
                            button_label(
                                "product-faq-disclosure",
                                move || item.with_item(|q| q.question.clone()),
                                move || {
                                    let pressed_id = item.key();
                                    open_faq.update(|all| {
                                        if let Some(at) = all.iter().position(|id| id == &pressed_id) {
                                            all.remove(at);
                                        } else {
                                            all.push(pressed_id.clone());
                                        }
                                    })
                                },
                            )
                            .aria_expanded(move || Some(is_open())),
                        )
                        .child(show(is_open, move || {
                            quiet(colors, move || item.with_item(|q| q.answer.clone()))
                        }))
                },
            ));
        let nav = row(8.0)
            .role(gui::Role::Navigation)
            .aria_label("Product navigation")
            .flex_wrap(true)
            .padding(10.0)
            .background(move || colors.get().surface)
            .flex_shrink(0.0)
            .child(heading(2, move || source.read(|p| p.product.clone())))
            .child(show(move || !phone(), links))
            .child(show(phone, move || {
                button_label(
                    "product-menu",
                    move || if menu.get() { "Close menu".into() } else { "Menu".into() },
                    move || menu.update(|b| *b = !*b),
                )
                .track_focus(menu_focus)
                .aria_expanded(move || Some(menu.get()))
            }))
            .child(action("product-sign-in", "Sign in", move || {
                emit(ProductAction::SignIn)
            }));
        col(0.0)
            .width(pct(100.0))
            .height(pct(100.0))
            .min_height(300.0)
            .named("ai-product-site")
            .on_key_down(move |e| {
                if e.is(NamedKey::Escape) && menu.get_untracked() {
                    menu.set(false);
                    menu_focus.focus();
                    true
                } else {
                    false
                }
            })
            .child(nav)
            .child(show(move || phone() && menu.get(), links))
            .child(
                col(0.0)
                    .min_height(0.0)
                    .flex_grow(1.0)
                    .overflow(Overflow::Auto)
                    .track_scroll(&scroller)
                    .child(hero_content)
                    .child(
                        section(Section::Cases, phone, anchors[1])
                            .child(heading(2, || "Where teams use it".into()))
                            .child(use_case_switcher(
                                UseCaseSwitcherProps::default()
                                    .items(cases())
                                    .height(420.0)
                                    .autoplay(false)
                                    .visible(move || visible(Section::Cases)),
                            )),
                    )
                    .child(
                        section(Section::Pipeline, phone, anchors[2])
                            .child(heading(2, || "From question to evidence".into()))
                            .child(pipeline_diagram(
                                PipelineDiagramProps::default()
                                    .steps(pipeline_steps())
                                    .orientation(PipelineOrientation::Auto)
                                    .visible(move || visible(Section::Pipeline)),
                            )),
                    )
                    .child(
                        section(Section::Api, phone, anchors[3])
                            .child(heading(2, || "Build with the answers API".into()))
                            .child(api_snippet(
                                ApiSnippetProps::default()
                                    .endpoint("/v1/answers")
                                    .samples(samples())
                                    .height(465.0)
                                    .response(ApiSnippetResponse {
                                        status: 200,
                                        body: "{\"answer\":\"Within 30 days\",\"citations\":[\"Returns policy\"]}"
                                            .into(),
                                        latency_ms: Some(62),
                                        hint: String::new(),
                                    }),
                            )),
                    )
                    .child(
                        section(Section::Pricing, phone, anchors[4])
                            .child(heading(2, || "Estimate your usage".into()))
                            .child(pricing_content)
                            .child(action("product-sales", "Talk to sales", move || {
                                emit(ProductAction::Sales)
                            })),
                    )
                    .child(faq_content)
                    .child(
                        col(10.0)
                            .role(gui::Role::ContentInfo)
                            .padding(20.0)
                            .flex_shrink(0.0)
                            .child(heading(2, || "Bring your own sources".into()))
                            .child(action("product-footer-start", "Start your workspace", move || {
                                emit(ProductAction::Start)
                            }))
                            .child(action("product-footer-home", "Back to the top", move || {
                                go(Section::Home)
                            }))
                            .child(quiet(colors, || "API and dashboard status: operational".into())),
                    ),
            )
            .into_element()
    })
    .into_element()
}
