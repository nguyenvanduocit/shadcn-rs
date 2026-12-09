//! Issue detail frame with a windowed activity rail and check summaries.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, ListState, Role, text_bound};
/// State of an issue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IssueFrameStatus {
    /// Backlog.
    Backlog,
    /// To do.
    #[default]
    Todo,
    /// Work started.
    InProgress,
    /// Awaiting review.
    InReview,
    /// Complete.
    Done,
    /// Closed without completion.
    Cancelled,
}
impl IssueFrameStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Backlog => "◌ Backlog",
            Self::Todo => "○ Todo",
            Self::InProgress => "◐ In progress",
            Self::InReview => "◕ In review",
            Self::Done => "✓ Done",
            Self::Cancelled => "× Cancelled",
        }
    }
}
/// Person or agent in the activity log.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct IssueFrameActor {
    /// Name.
    pub name: String,
    /// Avatar initials.
    pub initials: String,
    /// Whether the actor is an agent.
    pub agent: bool,
}
/// Check result attached to a pull request.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct IssueFrameCheck {
    /// Display label.
    pub name: String,
    /// None while pending, or the result.
    pub passed: Option<bool>,
}
/// Activity event content.
#[derive(Clone, PartialEq, Eq)]
pub enum IssueFrameEventKind {
    /// Issue created.
    Created,
    /// Assignment changed.
    Assigned(String),
    /// Status changed.
    Status(IssueFrameStatus),
    /// Label added.
    Label(String),
    /// Discussion reply.
    Comment {
        /// Comment text.
        body: String,
        /// The comment is still arriving.
        streaming: bool,
    },
    /// Linked change and its checks.
    PullRequest {
        /// Change number.
        number: u64,
        /// Change title.
        title: String,
        /// Branch label.
        branch: String,
        /// Checks.
        checks: Vec<IssueFrameCheck>,
    },
}
impl Default for IssueFrameEventKind {
    fn default() -> Self {
        Self::Created
    }
}
/// Stable row in an issue activity feed.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct IssueFrameEvent {
    /// Stable event id.
    pub id: String,
    /// Who performed the action.
    pub actor: IssueFrameActor,
    /// Time label.
    pub at: String,
    /// What happened.
    pub kind: IssueFrameEventKind,
}
/// Issue title and project metadata.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct IssueFrameIssue {
    /// Issue key.
    pub key: String,
    /// Title.
    pub title: String,
    /// Project.
    pub project: String,
    /// Description.
    pub description: String,
}
/// Configuration for IssueThread.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct IssueThreadProps {
    /// The issue.
    pub issue: IssueFrameIssue,
    /// The events.
    pub events: Vec<IssueFrameEvent>,
    /// The status.
    pub status: IssueFrameStatus,
    /// The assignee.
    pub assignee: Option<IssueFrameActor>,
    /// The working.
    pub working: bool,
    /// The labels.
    pub labels: Vec<String>,
    /// The priority.
    pub priority: u8,
    /// The composer.
    pub composer: FrameComposer,
    /// The on comment.
    pub on_comment: Option<Callback<String>>,
    /// The placeholder.
    pub placeholder: String,
    /// The chrome.
    pub chrome: FrameChrome,
    /// The address.
    pub address: String,
    /// The clearing.
    pub clearing: bool,
    /// The frame.
    pub frame: FrameOptions,
}
impl Default for IssueThreadProps {
    fn default() -> Self {
        Self {
            issue: Default::default(),
            events: Default::default(),
            status: Default::default(),
            assignee: Default::default(),
            working: Default::default(),
            labels: Default::default(),
            priority: Default::default(),
            composer: Default::default(),
            on_comment: Default::default(),
            placeholder: "Leave a comment…".into(),
            chrome: Default::default(),
            address: Default::default(),
            clearing: Default::default(),
            frame: FrameOptions::desktop(1100.0, 760.0),
        }
    }
}
impl IssueThreadProps {
    setters!(issue: IssueFrameIssue, events: Vec<IssueFrameEvent>, status: IssueFrameStatus, assignee: Option<IssueFrameActor>, working: bool, labels: Vec<String>, priority: u8, composer: FrameComposer, on_comment: Option<Callback<String>>, placeholder: String, chrome: FrameChrome, address: String, clearing: bool, frame: FrameOptions);
}

fn event_text(kind: &IssueFrameEventKind) -> String {
    match kind {
        IssueFrameEventKind::Created => "created the issue".into(),
        IssueFrameEventKind::Assigned(name) => format!("assigned {name}"),
        IssueFrameEventKind::Status(status) => format!("changed status to {}", status.label()),
        IssueFrameEventKind::Label(label) => format!("added {label}"),
        IssueFrameEventKind::Comment { body, streaming } => format!("{body}{}", if *streaming { " ▏" } else { "" }),
        IssueFrameEventKind::PullRequest {
            number, title, branch, ..
        } => format!("#{number} {title} · {branch}"),
    }
}
/// Render issue facts and activity in a desktop or compact frame.
pub fn issue_thread<M>(props: impl IntoValue<IssueThreadProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let events = Computed::new(move || data.with(|p| p.events.clone()));
        let narrow = move || data.with(|p| p.frame.viewport.width < 760.0);
        let c = use_chatcn();
        frame_viewport(move || data.with(|p| p.frame),
            col(0.0).named("issue-thread").height(pct(100.0))
                .child(chrome(move || data.with(|p| p.chrome), move || data.with(|p| p.address.clone())))
                .child(col(12.0).padding(16.0).flex_grow(1.0).min_height(0.0)
                    .child(muted(move || data.with(|p| format!("{} › {}",p.issue.project,p.issue.key))))
                    .child(text_bound(move || data.with(|p| p.issue.title.clone())).text_size(24.0).font_weight(650))
                    .child(text_bound(move || data.with(|p| p.issue.description.clone())))
                    .child(row(14.0).flex_direction(move || if narrow() {FlexDirection::Column} else {FlexDirection::Row})
                        .align_items(Align::Stretch).min_height(0.0).flex_grow(1.0)
                        .child(panel(8.0).named("issue-thread-facts").width(move || if narrow() {Length::Fraction(1.0)} else {Length::Px(204.0)})
                            .child(text_bound(move || data.with(|p| p.status.label().to_owned())).font_weight(600))
                            .child(row(6.0).child(show(move || data.with(|p| p.working && p.assignee.as_ref().is_some_and(|a| a.agent)),
                                || shadcn::spinner().size(14.0)))
                                .child(muted(move || data.with(|p| p.assignee.as_ref().map_or_else(|| "Unassigned".into(), |a| a.name.clone())))))
                            .child(muted(move || data.with(|p| match p.priority {0=>"▁▁▁  No priority",1=>"▂▁▁  Low",2=>"▂▄▁  Medium",_=>"▂▄▆  High"}.into())))
                            .child(muted(move || data.with(|p| p.labels.join("  ·  ")))))
                        .child(col(6.0).flex_grow(1.0).min_height(0.0).min_width(0.0).role(Role::Log)
                            .aria_label("Issue activity").opacity(move || if data.with(|p| p.clearing) {0.0} else {1.0})
                            .child(windowed(ListState::new(55.0), events, |e| &e.id, move |e| {
                                let content = move || e.with(|e| match &e.kind {
                            IssueFrameEventKind::Comment { body, streaming } => (body.clone(), *streaming),
                            kind => (event_text(kind), false),
                        });
                        let visible = reveal_words(content, std::time::Duration::from_millis(40));
                        row(9.0).align_items(Align::Start).padding(6.0).border_left(1.0).border_color(move || c.get().border)
                                    .child(row(0.0).size(26.0).justify_content(Justify::Center)
                                        .radius(move || if e.with(|e| e.actor.agent) {6.0} else {13.0})
                                        .background(move || c.get().fill_active).child(muted(move || e.with(|e| e.actor.initials.clone()))))
                                    .child(col(3.0).flex_grow(1.0)
                                        .child(muted(move || e.with(|e| format!("{}{} · {}",e.actor.name,if e.actor.agent {" (agent)"} else {""},e.at))))
                                        .child(gui::text_spans(move || reveal_spans(&content().0,visible.get(),c.get().fg)))
                                        .child(show(move || e.with(|e| matches!(&e.kind,IssueFrameEventKind::PullRequest {..})), move || {
                                            col(3.0).role(Role::Status).child(muted(move || e.with(|e| {
                                                let IssueFrameEventKind::PullRequest {checks,..} = &e.kind else {return String::new();};
                                                let ok = checks.iter().filter(|check| check.passed == Some(true)).count();
                                                if ok == checks.len() && ok != 0 {format!("All {ok} checks passed")}
                                                else { checks.iter().map(|check| format!("{} {}",match check.passed {Some(true)=>"✓",Some(false)=>"×",None=>"○"},check.name)).collect::<Vec<_>>().join("  ·  ") }
                                            })))
                                        })))
                            }).min_height(0.0).flex_grow(1.0))
                            .child(composer("issue-thread-input", move || data.with(|p| p.composer), move || data.with(|p| p.placeholder.clone()),
                                move || latest.now(|p| p.on_comment.clone()), true))))))
    }).into_element()
}
