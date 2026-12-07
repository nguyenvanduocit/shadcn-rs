//! Knowledge notebooks, graphs and documents: study tools, notebook sources, knowledge graph, mind map, pdf
//! viewer, cited span pdf.

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use chatcn::knowledge::*;
use gui::Signal;

use super::support::*;

type Slot<T> = Rc<OnceCell<Signal<T>>>;

/// A signal made inside the mount closure, kept across the cold check's rebuilds.
fn keep<T: Clone + PartialEq + 'static>(slot: &Slot<T>, first: impl FnOnce() -> T) -> Signal<T> {
    *slot.get_or_init(|| Signal::new(first()))
}

/// The kept signal's value.
fn now<T: Clone + PartialEq + 'static>(s: &mut gui::Scenario, slot: &Slot<T>) -> Option<T> {
    s.read(|| slot.get().map(|v| v.get_untracked()))
}

/// Set the kept signal from outside the mount.
fn put<T: Clone + PartialEq + 'static>(s: &mut gui::Scenario, slot: &Slot<T>, value: T) {
    let signal = s.read(|| slot.get().copied());
    act(s, move || {
        if let Some(signal) = signal {
            signal.set(value);
        }
    });
}

/// The name of the focused node.
fn focused_label(s: &mut gui::Scenario) -> Option<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .find(|(id, _)| *id == tree.focus)
        .and_then(|(_, n)| n.label().map(str::to_owned))
}

/// Click the `n`th node named `name` (0-based, in tree order).
#[expect(clippy::panic, reason = "a missing node fails the test")]
fn click_nth(s: &mut gui::Scenario, name: &str, n: usize) {
    let b = s
        .last()
        .nodes
        .iter()
        .filter(|x| x.name == Some(name))
        .nth(n)
        .map(|x| x.bounds(gui::inspect::OUTSIDE))
        .unwrap_or_else(|| panic!("node {n} named {name}"));
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.settle().expect("settled");
}

// --- notebook sources --------------------------------------------------------------------------------------------

#[test]
fn notebook_sources_toggle_keeps_a_selected_source_that_is_still_processing() {
    let slot: Slot<Vec<String>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(640, 600, move || {
        let selected = keep(&kept, || vec!["a".to_owned(), "c".to_owned()]);
        notebook_sources(NotebookSourcesProps::default().sources(notebook())).selected(selected)
    });
    click_nth(&mut s, "notebook-sources-check", 1);
    assert_eq!(
        now(&mut s, &slot),
        Some(vec!["a".to_owned(), "c".to_owned(), "b".to_owned()]),
        "c is processing, still selected"
    );
    // Every ready source is on, so the box clears them, and only them.
    click(&mut s, "notebook-sources-all");
    assert_eq!(
        now(&mut s, &slot),
        Some(vec!["c".to_owned()]),
        "select all changes only ready sources"
    );
}

fn notebook() -> Vec<NotebookSource> {
    vec![
        NotebookSource::new("a", "Deck.pdf").meta(Some("24 pages".into())),
        NotebookSource::new("b", "Post").kind(NotebookSourceKind::Web),
        NotebookSource::new("c", "Recording")
            .kind(NotebookSourceKind::Video)
            .status(NotebookSourceStatus::Processing),
        NotebookSource::new("d", "Export.csv")
            .status(NotebookSourceStatus::Failed)
            .error(Some("Too large. Split it.".into())),
    ]
}

#[test]
fn notebook_sources_select_all_takes_only_ready_sources() {
    let slot: Slot<Vec<String>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(640, 600, move || {
        let selected = keep(&kept, Vec::new);
        notebook_sources(NotebookSourcesProps::default().sources(notebook())).selected(selected)
    });
    assert_eq!(text_in(&s, "notebook-sources-count").as_deref(), Some("0 of 4"));
    click(&mut s, "notebook-sources-all");
    assert_eq!(now(&mut s, &slot), Some(vec!["a".to_owned(), "b".to_owned()]));
    assert_eq!(text_in(&s, "notebook-sources-count").as_deref(), Some("2 of 4"));
    assert!(shows(&s, "Reading the source") && shows(&s, "Too large. Split it."));
    let disabled: Vec<_> = with_role(&mut s, "CheckBox")
        .into_iter()
        .filter(|h| h.disabled)
        .collect();
    assert_eq!(disabled.len(), 2, "processing and failed sources cannot be selected");
    click(&mut s, "notebook-sources-all");
    assert_eq!(now(&mut s, &slot), Some(Vec::new()));
}

#[test]
fn notebook_sources_toggle_one_source_and_name_each_box() {
    let changes = Rc::new(Cell::new(0));
    let seen = changes.clone();
    let mut s = mount_sized(640, 600, move || {
        notebook_sources(NotebookSourcesProps::default().sources(notebook()))
            .on_selected_change(move |_| seen.set(seen.get() + 1))
    });
    let names: Vec<_> = with_role(&mut s, "CheckBox")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(names, ["Select all", "Deck.pdf", "Post", "Recording", "Export.csv"]);
    click(&mut s, "notebook-sources-check");
    assert_eq!(text_in(&s, "notebook-sources-count").as_deref(), Some("1 of 4"));
    assert_eq!(changes.get(), 1);
    assert!(!has(&s, "notebook-sources-add"), "no add button without a handler");
}

#[test]
fn notebook_sources_follow_sources_their_props_change_while_mounted() {
    let slot: Slot<Vec<NotebookSource>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(640, 600, move || {
        let sources = keep(&kept, Vec::new);
        notebook_sources(move || NotebookSourcesProps::default().sources(sources.get()))
            .default_selected(vec!["c".into()])
            .on_add(|| {})
    });
    assert!(has(&s, "notebook-sources-empty") && has(&s, "notebook-sources-add"));
    put(&mut s, &slot, notebook());
    assert!(!has(&s, "notebook-sources-empty"));
    assert_eq!(
        text_in(&s, "notebook-sources-count").as_deref(),
        Some("0 of 4"),
        "c is still processing"
    );
    let ready = notebook()
        .into_iter()
        .map(|x| x.status(NotebookSourceStatus::Ready))
        .collect();
    put(&mut s, &slot, ready);
    assert_eq!(
        text_in(&s, "notebook-sources-count").as_deref(),
        Some("1 of 4"),
        "c answers once it is ready"
    );
}

// --- study tools -------------------------------------------------------------------------------------------------

fn study() -> StudyToolsProps {
    StudyToolsProps::default()
        .sources(vec![StudySource::new("s1", "Survey"), StudySource::new("s2", "Counts")])
        .flashcards(vec![
            Flashcard::new("a", "Front A", "Back A"),
            Flashcard::new("b", "Front B", "Back B"),
        ])
        .quiz(vec![
            QuizQuestion::new("q1", "Pick one", vec!["Wrong".into(), "Right".into()], 1)
                .explanation("Because.".into())
                .source(Some("s2".into())),
            QuizQuestion::new("q2", "Second", vec!["Yes".into(), "No".into()], 0),
        ])
        .guide(vec![GuideSection::new(
            "g",
            "Section",
            vec![GuidePoint::new("A point", vec!["s2".into(), "s1".into()])],
        )])
}

fn card_label(s: &mut gui::Scenario) -> Option<String> {
    heard(s)
        .into_iter()
        .find(|h| h.role == "Button" && h.label.as_deref().is_some_and(|l| l.starts_with("Front")))
        .and_then(|h| h.label)
}

#[test]
fn study_tools_grades_only_after_the_flip_and_brings_again_cards_back() {
    let graded = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = graded.clone();
    let mut s = mount_sized(640, 600, move || {
        study_tools(study()).on_review(move |id, g| seen.borrow_mut().push((id, g)))
    });
    assert_eq!(text_in(&s, "study-tools-position").as_deref(), Some("1 of 2"));
    click(&mut s, "study-tools-again");
    assert!(graded.borrow().is_empty(), "no grade before the answer shows");
    click(&mut s, "study-tools-card");
    assert_eq!(card_label(&mut s).as_deref(), Some("Front A. Answer: Back A"));
    click(&mut s, "study-tools-again");
    click(&mut s, "study-tools-card");
    click(&mut s, "study-tools-good");
    assert_eq!(
        graded.borrow().as_slice(),
        [("a".to_owned(), StudyGrade::Again), ("b".to_owned(), StudyGrade::Good)]
    );
    assert_eq!(
        text_in(&s, "study-tools-position").as_deref(),
        Some("Again · 1 of 1"),
        "the Again card returns as its own deck"
    );
    assert!(shows(&s, "Front A"));
    click(&mut s, "study-tools-card");
    click(&mut s, "study-tools-good");
    assert!(has(&s, "study-tools-done"));
}

fn three_cards() -> Vec<Flashcard> {
    vec![
        Flashcard::new("a", "Front A", "Back A"),
        Flashcard::new("b", "Front B", "Back B"),
        Flashcard::new("c", "Front C", "Back C"),
    ]
}

#[test]
fn study_tools_deck_keeps_its_card_by_id_when_the_data_changes() {
    let slot: Slot<Vec<Flashcard>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(640, 600, move || {
        let cards = keep(&kept, three_cards);
        study_tools(move || study().flashcards(cards.get()))
    });
    click(&mut s, "study-tools-card");
    click(&mut s, "study-tools-good");
    assert_eq!(card_label(&mut s).as_deref(), Some("Front B"));
    // a, already graded, leaves the data: b stays in front.
    put(&mut s, &slot, three_cards().into_iter().skip(1).collect());
    assert_eq!(card_label(&mut s).as_deref(), Some("Front B"), "the deck stays on b");
    assert_eq!(text_in(&s, "study-tools-position").as_deref(), Some("1 of 2"));
    // The card in front leaves while flipped: the next card shows its front.
    click(&mut s, "study-tools-card");
    assert_eq!(card_label(&mut s).as_deref(), Some("Front B. Answer: Back B"));
    put(&mut s, &slot, three_cards().into_iter().skip(2).collect());
    assert_eq!(
        card_label(&mut s).as_deref(),
        Some("Front C"),
        "a new card is not flipped"
    );
    assert!(has(&s, "study-tools-front"));
}

#[test]
fn study_tools_again_deck_whose_cards_leave_says_the_deck_is_done() {
    let slot: Slot<Vec<Flashcard>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(640, 600, move || {
        let cards = keep(&kept, three_cards);
        study_tools(move || study().flashcards(cards.get()))
    });
    for _ in 0..3 {
        click(&mut s, "study-tools-card");
        click(&mut s, "study-tools-again");
    }
    assert_eq!(text_in(&s, "study-tools-position").as_deref(), Some("Again · 1 of 3"));
    put(&mut s, &slot, vec![Flashcard::new("z", "Front Z", "Back Z")]);
    assert!(has(&s, "study-tools-done"), "not a blank panel");
}

#[test]
fn study_tools_quiz_pick_never_carries_to_another_question() {
    let slot: Slot<Vec<QuizQuestion>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(640, 700, move || {
        let quiz = keep(&kept, || {
            vec![
                QuizQuestion::new("q1", "Pick one", vec!["Wrong".into(), "Right".into()], 1),
                QuizQuestion::new("q2", "Second", vec!["Yes".into(), "No".into()], 0),
            ]
        });
        study_tools(move || study().quiz(quiz.get())).default_tab(StudyTab::Quiz)
    });
    click(&mut s, "study-tools-option");
    put(
        &mut s,
        &slot,
        vec![QuizQuestion::new("q2", "Second", vec!["Yes".into(), "No".into()], 0)],
    );
    let group = with_role(&mut s, "RadioGroup");
    assert_eq!(group.first().and_then(|h| h.label.clone()).as_deref(), Some("Second"));
    click(&mut s, "study-tools-check");
    assert!(
        !has(&s, "study-tools-right") && !has(&s, "study-tools-wrong"),
        "nothing locked on q2"
    );
}

#[test]
fn study_tools_flips_and_grades_by_key() {
    let mut s = mount_sized(640, 600, || study_tools(study()));
    press(&mut s, gui::NamedKey::Tab); // the selected tab
    press(&mut s, gui::NamedKey::Tab); // the card
    assert_eq!(card_label(&mut s).as_deref(), Some("Front A"));
    press(&mut s, gui::NamedKey::Space);
    assert!(has(&s, "study-tools-back"), "space flips the focused card");
    type_text(&mut s, "2");
    assert_eq!(text_in(&s, "study-tools-position").as_deref(), Some("2 of 2"));
    assert!(has(&s, "study-tools-front"), "the next card shows its front");
}

#[test]
fn study_tools_tabs_move_by_arrow_keys() {
    let slot: Slot<StudyTab> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(640, 600, move || {
        let tab = keep(&kept, StudyTab::default);
        study_tools(study()).tab(tab)
    });
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::ArrowRight);
    assert_eq!(now(&mut s, &slot), Some(StudyTab::Quiz));
    assert!(has(&s, "study-tools-quiz"));
    press(&mut s, gui::NamedKey::ArrowLeft);
    press(&mut s, gui::NamedKey::ArrowLeft);
    assert_eq!(now(&mut s, &slot), Some(StudyTab::Guide));
    assert!(has(&s, "study-tools-guide"));
}

#[test]
fn study_tools_quiz_locks_the_pick_and_marks_right_and_wrong() {
    let cited = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = cited.clone();
    let mut s = mount_sized(640, 700, move || {
        study_tools(study())
            .default_tab(StudyTab::Quiz)
            .on_cite(move |id| seen.borrow_mut().push(id))
    });
    let group = with_role(&mut s, "RadioGroup");
    assert_eq!(group.first().and_then(|h| h.label.clone()).as_deref(), Some("Pick one"));
    click(&mut s, "study-tools-option");
    click(&mut s, "study-tools-check");
    assert!(has(&s, "study-tools-wrong") && has(&s, "study-tools-right"));
    assert_eq!(
        text_in(&s, "study-tools-explanation").as_deref(),
        Some("Not quite. Because.")
    );
    click(&mut s, "study-tools-option");
    assert!(has(&s, "study-tools-wrong"), "the pick is locked");
    let cite = with_role(&mut s, "Button");
    assert!(cite.iter().any(|h| h.label.as_deref() == Some("Source 2: Counts")));
    click(&mut s, "study-tools-cite");
    assert_eq!(cited.borrow().as_slice(), ["s2"]);
    click(&mut s, "study-tools-next");
    assert_eq!(
        text_in(&s, "study-tools-question-of").as_deref(),
        Some("Question 2 of 2")
    );
    press(&mut s, gui::NamedKey::Tab); // the Quiz tab
    press(&mut s, gui::NamedKey::Tab); // the first option, the group's one stop
    assert_eq!(focused_label(&mut s).as_deref(), Some("Yes"));
    press(&mut s, gui::NamedKey::ArrowDown);
    assert_eq!(
        focused_label(&mut s).as_deref(),
        Some("No"),
        "an arrow moves on from the tab stop"
    );
    press(&mut s, gui::NamedKey::ArrowUp); // arrows pick, back to the first
    press(&mut s, gui::NamedKey::Space);
    click(&mut s, "study-tools-check");
    click(&mut s, "study-tools-next");
    assert!(has(&s, "study-tools-score") && shows(&s, "You answered 1 of 2 right."));
}

#[test]
fn study_tools_guide_numbers_citations_by_the_source_list() {
    let mut s = mount_sized(640, 600, || study_tools(study()).default_tab(StudyTab::Guide));
    assert_eq!(count(&s, "study-tools-cite"), 2);
    let names: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(names.contains(&"Source 2: Counts".to_owned()) && names.contains(&"Source 1: Survey".to_owned()));
    assert!(shows(&s, "Survey") && shows(&s, "Counts"));
}

#[test]
fn study_tools_follow_status_and_cards_their_props_change_while_mounted() {
    let slot: Slot<StudyStatus> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(640, 600, move || {
        let status = keep(&kept, || StudyStatus::Generating);
        study_tools(move || study().status(status.get()))
    });
    assert!(has(&s, "study-tools-generating"));
    put(&mut s, &slot, StudyStatus::Ready);
    assert!(has(&s, "study-tools-card"), "the deck arrives after mount");
    put(&mut s, &slot, StudyStatus::Error);
    assert!(has(&s, "study-tools-error"));
    assert!(!has(&s, "study-tools-retry"), "no retry without a handler");
    let mut s = mount_sized(640, 600, || study_tools(StudyToolsProps::default()));
    assert!(has(&s, "study-tools-empty"));
    assert!(!has(&s, "study-tools-card"));
    let _ = &mut s;
}

// --- knowledge graph ---------------------------------------------------------------------------------------------

fn graph() -> KnowledgeGraphProps {
    KnowledgeGraphProps::default()
        .entities(vec![
            GraphEntity::new("a", "Acme", "Company"),
            GraphEntity::new("b", "Bea", "Person"),
            GraphEntity::new("c", "Cart", "Product"),
            GraphEntity::new("d", "Dana", "Person"),
        ])
        .relations(vec![
            GraphRelation::new("b", "a", "leads"),
            GraphRelation::new("a", "c", "builds"),
            GraphRelation::new("d", "x", "ghost"),
        ])
        .height(300.0)
}

#[test]
fn knowledge_graph_layout_is_the_same_for_the_same_seed() {
    let p = graph();
    let first = knowledge_graph_layout(&p.entities, &p.relations, 7);
    assert_eq!(first, knowledge_graph_layout(&p.entities, &p.relations, 7));
    assert_ne!(first, knowledge_graph_layout(&p.entities, &p.relations, 8));
    assert!(
        first
            .iter()
            .all(|pt| (0.0..=1.0).contains(&pt.x) && (0.0..=1.0).contains(&pt.y))
    );
}

#[test]
fn knowledge_graph_search_lights_matches_and_their_neighbours() {
    let p = graph();
    let lit = knowledge_graph_lit(&p.entities, &p.relations, None, "acm");
    let mut lit: Vec<_> = lit.unwrap_or_default().into_iter().collect();
    lit.sort();
    assert_eq!(lit, ["a", "b", "c"]);
    assert_eq!(knowledge_graph_lit(&p.entities, &p.relations, None, " "), None);
}

#[test]
fn knowledge_graph_focus_lists_relations_as_links_to_focus_next() {
    let slot: Slot<Option<String>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 600, move || {
        let focus = keep(&kept, || None);
        knowledge_graph(graph()).focus(focus)
    });
    assert_eq!(
        text_in(&s, "knowledge-graph-summary").as_deref(),
        Some("4 entities, 2 relations")
    );
    assert!(has(&s, "knowledge-graph-hint"));
    let names: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(names.contains(&"Acme, Company".to_owned()));
    click(&mut s, "knowledge-graph-entity");
    assert_eq!(now(&mut s, &slot), Some(Some("a".to_owned())));
    assert_eq!(text_in(&s, "knowledge-graph-focused").as_deref(), Some("Acme"));
    assert!(shows(&s, "leads by") && shows(&s, "builds") && shows(&s, "Company, 2 relations"));
    click(&mut s, "knowledge-graph-link");
    assert_eq!(
        now(&mut s, &slot),
        Some(Some("b".to_owned())),
        "a related entity focuses next"
    );
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(now(&mut s, &slot), Some(None));
}

#[test]
fn knowledge_graph_drops_a_focus_whose_entity_leaves_the_data_while_mounted() {
    let slot: Slot<Vec<GraphEntity>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 600, move || {
        let entities = keep(&kept, || graph().entities);
        knowledge_graph(move || graph().entities(entities.get())).default_focus(Some("a".into()))
    });
    assert!(has(&s, "knowledge-graph-focused"));
    put(&mut s, &slot, vec![GraphEntity::new("b", "Bea", "Person")]);
    assert!(has(&s, "knowledge-graph-hint"), "the focus goes with its entity");
    assert_eq!(count(&s, "knowledge-graph-entity"), 1);
    assert_eq!(
        text_in(&s, "knowledge-graph-summary").as_deref(),
        Some("1 entity, 0 relations")
    );
}

// --- mind map ----------------------------------------------------------------------------------------------------

fn tree() -> MindMapNode {
    MindMapNode::new("r", "Root").children(vec![
        MindMapNode::new("a", "Alpha").children(vec![
            MindMapNode::new("a1", "One"),
            MindMapNode::new("a2", "Two").children(vec![MindMapNode::new("a2x", "Deep")]),
        ]),
        MindMapNode::new("b", "Beta"),
    ])
}

#[test]
fn mind_map_centres_each_parent_on_its_children() {
    let open = ["r", "a", "a2"].map(String::from).into_iter().collect();
    let placed = mind_map_layout(&tree(), &open);
    let row = |id: &str| placed.iter().find(|p| p.id == id).map(|p| p.row);
    assert_eq!(
        placed.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["r", "a", "a1", "a2", "a2x", "b"]
    );
    assert_eq!((row("a1"), row("a2x"), row("b")), (Some(0.0), Some(1.0), Some(2.0)));
    assert_eq!(row("a"), Some(0.5));
    assert_eq!(row("r"), Some(1.25));
}

#[test]
fn mind_map_asks_with_the_full_path_and_toggles_say_what_they_hold() {
    let asked = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = asked.clone();
    let mut s = mount_sized(900, 400, move || {
        mind_map(MindMapProps::default().root(tree())).on_ask(move |path| seen.borrow_mut().push(path))
    });
    assert!(
        shows(&s, "One") && !shows(&s, "Deep"),
        "the root and its children open by default"
    );
    let names: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(
        names,
        [
            "Root",
            "Alpha",
            "Collapse Alpha, 3 topics",
            "One",
            "Two",
            "Expand Two, 1 topic",
            "Beta"
        ]
    );
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(asked.borrow().as_slice(), [vec!["Root".to_owned(), "Alpha".to_owned()]]);
    click(&mut s, "mind-map-toggle");
    assert!(!shows(&s, "One"), "Alpha collapses");
    assert_eq!(count(&s, "mind-map-node"), 3);
}

#[test]
fn mind_map_follows_a_root_its_props_change_while_mounted() {
    let slot: Slot<MindMapNode> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(900, 400, move || {
        let root = keep(&kept, || MindMapNode::new("r", "Root"));
        mind_map(move || MindMapProps::default().root(root.get()))
    });
    assert_eq!(count(&s, "mind-map-node"), 1);
    put(&mut s, &slot, tree());
    assert_eq!(
        count(&s, "mind-map-node"),
        5,
        "children that arrive after mount open by default"
    );
}

// --- pdf viewer --------------------------------------------------------------------------------------------------

fn doc() -> PdfDocument {
    PdfDocument::new(
        "Policy",
        vec![
            PdfPage::new(
                1,
                vec![
                    PdfBlock::heading("Scope"),
                    PdfBlock::new("The refund window opens at capture."),
                ],
            ),
            PdfPage::new(
                2,
                vec![PdfBlock::new("A refund window of 30 days. Refund Window rules.")],
            ),
            PdfPage::new(3, vec![PdfBlock::new("Disputes go to the bank.")]),
        ],
    )
    .filename(Some("policy.pdf".into()))
}

#[test]
fn pdf_viewer_find_matches_every_case_and_never_overlaps() {
    assert_eq!(pdf_find_all("Aaa aA", "aa"), [(0, 2), (4, 6)]);
    assert_eq!(pdf_find_all("Straße", "STRASSE"), Vec::<(usize, usize)>::new());
    assert_eq!(pdf_find(&doc(), "refund window").len(), 3);
}

#[test]
fn pdf_viewer_find_counts_results_and_steps_with_enter() {
    let slot: Slot<u32> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(960, 600, move || {
        let page = keep(&kept, || 1);
        pdf_viewer(PdfViewerProps::new(doc())).page(page)
    });
    assert_eq!(count(&s, "pdf-viewer-sheet"), 3);
    let thumbs: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l.starts_with("Page "))
        .collect();
    assert_eq!(thumbs, ["Page 1", "Page 2", "Page 3"]);
    click(&mut s, "pdf-viewer-find");
    type_text(&mut s, "refund window");
    assert_eq!(text_in(&s, "pdf-viewer-results").as_deref(), Some("1 of 3"));
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(text_in(&s, "pdf-viewer-results").as_deref(), Some("2 of 3"));
    assert_eq!(
        now(&mut s, &slot),
        Some(2),
        "the result's page becomes the current page"
    );
    s.press(gui::NamedKey::Enter, gui::Modifiers::default().shift(true));
    ok(s.settle());
    assert_eq!(text_in(&s, "pdf-viewer-results").as_deref(), Some("1 of 3"));
    press(&mut s, gui::NamedKey::Escape);
    assert_eq!(text_in(&s, "pdf-viewer-results").as_deref(), Some(""));
    click(&mut s, "pdf-viewer-find");
    type_text(&mut s, "zebra");
    assert_eq!(
        text_in(&s, "pdf-viewer-results").as_deref(),
        Some("No results"),
        "said in words"
    );
}

#[test]
fn pdf_viewer_find_starts_a_new_query_at_its_first_result() {
    let mut s = mount_sized(960, 600, || pdf_viewer(PdfViewerProps::new(doc())));
    click(&mut s, "pdf-viewer-find");
    type_text(&mut s, "refund");
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(text_in(&s, "pdf-viewer-results").as_deref(), Some("2 of 3"));
    type_text(&mut s, " w");
    assert_eq!(text_in(&s, "pdf-viewer-results").as_deref(), Some("1 of 3"));
}

#[test]
fn pdf_viewer_marks_spans_and_highlights_and_counts_them_on_thumbnails() {
    let slot: Slot<Vec<PdfHighlight>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(960, 600, move || {
        let marks = keep(&kept, || vec![PdfHighlight::new("h", 2, "30 days")]);
        pdf_viewer(PdfViewerProps::new(doc()).spans(vec![PdfSpan::quote("s", 2, "refund window")])).highlights(marks)
    });
    let labels: Vec<_> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert!(labels.contains(&"Page 2, 2 marks".to_owned()));
    click(&mut s, "pdf-viewer-tab-highlights");
    assert_eq!(count(&s, "pdf-viewer-highlight"), 1);
    click(&mut s, "pdf-viewer-unhighlight");
    assert_eq!(now(&mut s, &slot), Some(Vec::new()));
}

#[test]
fn pdf_viewer_zoom_names_the_zoom_and_follows_props_while_mounted() {
    let slot: Slot<bool> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(960, 600, move || {
        let failed = keep(&kept, || false);
        pdf_viewer(move || PdfViewerProps::new(doc()).error(failed.get().then(|| "Needs a password.".to_owned())))
    });
    let zoom = |s: &mut gui::Scenario| {
        with_role(s, "Button")
            .into_iter()
            .filter_map(|h| h.label)
            .find(|l| l.starts_with("Zoom:"))
    };
    assert_eq!(zoom(&mut s).as_deref(), Some("Zoom: Fit"));
    click(&mut s, "pdf-viewer-zoom-in");
    assert_eq!(zoom(&mut s).as_deref(), Some("Zoom: 125%"));
    put(&mut s, &slot, true);
    assert!(has(&s, "pdf-viewer-error") && shows(&s, "Needs a password."));
    assert!(!has(&s, "pdf-viewer-sheet"));
    put(&mut s, &slot, false);
    assert_eq!(count(&s, "pdf-viewer-sheet"), 3);
}

fn long_doc(n: u32) -> PdfDocument {
    PdfDocument::new(
        "Long",
        (1..=n)
            .map(|i| {
                PdfPage::new(
                    i,
                    vec![PdfBlock::new(format!("Page {i} says the refund window is open."))],
                )
            })
            .collect(),
    )
}

#[test]
fn pdf_viewer_windows_sheets_and_thumbnails_of_a_long_document() {
    let slot: Slot<u32> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(960, 600, move || {
        let page = keep(&kept, || 1);
        pdf_viewer(PdfViewerProps::new(long_doc(300))).page(page)
    });
    assert!(
        count(&s, "pdf-viewer-sheet") < 20,
        "sheets in view only: {}",
        count(&s, "pdf-viewer-sheet")
    );
    assert!(
        count(&s, "pdf-viewer-thumb") < 40,
        "thumbnails in view only: {}",
        count(&s, "pdf-viewer-thumb")
    );
    assert_eq!(text_in(&s, "pdf-viewer-page").as_deref(), Some("Page 1 of 300"));
    // Going to a far page still lands on it.
    put(&mut s, &slot, 250);
    assert_eq!(text_in(&s, "pdf-viewer-page").as_deref(), Some("Page 250 of 300"));
    assert!(
        shows(&s, "Page 250 says the refund window is open."),
        "the far sheet is built"
    );
    click(&mut s, "pdf-viewer-find");
    type_text(&mut s, "Page 120 says");
    assert_eq!(text_in(&s, "pdf-viewer-results").as_deref(), Some("1 of 1"));
    assert_eq!(
        now(&mut s, &slot),
        Some(120),
        "a result on a sheet not built yet still turns the page"
    );
}

// --- cited span pdf ----------------------------------------------------------------------------------------------

fn cited_answer() -> Vec<Vec<CitedSentence>> {
    vec![
        vec![
            CitedSentence::new("Not by card."),
            CitedSentence::new("The window is 30 days.").cite(vec!["window".into()]),
        ],
        vec![
            CitedSentence::new("Disputes go to the bank.").cite(vec!["bank".into(), "window".into()]),
            CitedSentence::new("Nothing else applies.").cite(vec!["ghost".into()]),
        ],
    ]
}

fn cited() -> CitedSpanPdfProps {
    CitedSpanPdfProps::new(doc())
        .question("Can the merchant refund it?".into())
        .answer(cited_answer())
        .spans(vec![
            PdfSpan::quote("window", 2, "A refund window of 30 days"),
            PdfSpan::quote("bank", 3, "Disputes go to the bank."),
        ])
}

fn cite_names(s: &mut gui::Scenario) -> Vec<String> {
    with_role(s, "Button")
        .into_iter()
        .filter_map(|h| h.label)
        .filter(|l| l.ends_with("show in the document"))
        .collect()
}

#[test]
fn cited_span_pdf_numbers_citations_by_first_appearance_and_names_them() {
    let mut s = mount_sized(960, 600, || cited_span_pdf(cited()));
    assert_eq!(
        cite_names(&mut s),
        [
            "1 p. 2, show in the document",
            "2 p. 3, show in the document",
            "1 p. 2, show in the document",
            "3, show in the document",
        ],
        "a span cited again keeps its number; an unknown span keeps its citation, with no page"
    );
    assert_eq!(
        text_in(&s, "cited-span-pdf-question").as_deref(),
        Some("Can the merchant refund it?")
    );
    assert!(!has(&s, "cited-span-pdf-waiting"));
}

#[test]
fn cited_span_pdf_pressing_a_citation_marks_its_passage_and_turns_the_page() {
    let slot: Slot<Option<String>> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(960, 600, move || {
        let active = keep(&kept, || None);
        cited_span_pdf(cited()).active_span(active)
    });
    assert_eq!(text_in(&s, "pdf-viewer-page").as_deref(), Some("Page 1 of 3"));
    click(&mut s, "cited-span-pdf-cite");
    assert_eq!(now(&mut s, &slot), Some(Some("window".to_owned())));
    assert_eq!(text_in(&s, "pdf-viewer-page").as_deref(), Some("Page 2 of 3"));
    // The owner moves the mark: the document follows.
    put(&mut s, &slot, Some("bank".to_owned()));
    assert_eq!(text_in(&s, "pdf-viewer-page").as_deref(), Some("Page 3 of 3"));
}

#[test]
fn cited_span_pdf_opens_the_page_of_a_span_marked_at_mount() {
    let s = mount_sized(960, 600, || {
        cited_span_pdf(cited()).default_active_span(Some("bank".into()))
    });
    assert_eq!(text_in(&s, "pdf-viewer-page").as_deref(), Some("Page 3 of 3"));
    let s = mount_sized(960, 600, || {
        pdf_viewer(
            PdfViewerProps::new(doc())
                .spans(vec![PdfSpan::quote("bank", 3, "Disputes go to the bank.")])
                .active_span(Some("bank".into())),
        )
    });
    assert_eq!(text_in(&s, "pdf-viewer-page").as_deref(), Some("Page 3 of 3"));
}

#[test]
fn cited_span_pdf_tabs_through_citations_in_reading_order_and_jumps_by_enter() {
    let changes = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = changes.clone();
    let mut s = mount_sized(960, 600, move || {
        cited_span_pdf(cited()).on_active_span_change(move |id| seen.borrow_mut().push(id))
    });
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(focused_label(&mut s).as_deref(), Some("1 p. 2, show in the document"));
    press(&mut s, gui::NamedKey::Tab);
    assert_eq!(focused_label(&mut s).as_deref(), Some("2 p. 3, show in the document"));
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(changes.borrow().as_slice(), [Some("bank".to_owned())]);
    assert_eq!(text_in(&s, "pdf-viewer-page").as_deref(), Some("Page 3 of 3"));
}

#[test]
fn cited_span_pdf_follows_an_answer_its_props_stream_while_mounted() {
    let slot: Slot<usize> = Rc::new(OnceCell::new());
    let kept = slot.clone();
    let mut s = mount_sized(960, 600, move || {
        let arrived = keep(&kept, || 0);
        cited_span_pdf(move || {
            let n = arrived.get();
            cited()
                .answer(cited_answer().into_iter().take(n).collect())
                .streaming(n < 2)
                .labels(CitedSpanPdfLabels::default().waiting("Reading the policy".into()))
        })
    });
    assert!(has(&s, "cited-span-pdf-waiting") && shows(&s, "Reading the policy"));
    assert_eq!(count(&s, "cited-span-pdf-cite"), 0);
    put(&mut s, &slot, 1);
    assert!(!has(&s, "cited-span-pdf-waiting"));
    assert_eq!(cite_names(&mut s), ["1 p. 2, show in the document"]);
    put(&mut s, &slot, 2);
    assert_eq!(count(&s, "cited-span-pdf-paragraph"), 2);
    assert_eq!(count(&s, "cited-span-pdf-cite"), 4);
}
