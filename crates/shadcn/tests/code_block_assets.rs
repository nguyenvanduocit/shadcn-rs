use std::fmt::Write;

use gui::app::Scenario;

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

fn display(source: &str, language: &'static str) -> Result<(), gui::ScenarioError> {
    let source = source.to_owned();
    let mut scenario = Scenario::measuring(
        move || shadcn::code_block(Default::default(), Default::default(), source.clone()).language(language),
        320,
        160,
        1.0,
    )?;
    scenario.frame("display heredocs")?;
    Ok(())
}

fn heredocs(batch: usize) -> Result<String, std::fmt::Error> {
    let mut source = String::new();
    for i in batch..batch.saturating_add(256) {
        writeln!(source, "cat <<DOC_{i:06}\nexample\nDOC_{i:06}")?;
    }
    Ok(source)
}

#[test]
#[ignore = "issue 780: irosashi's shared store retains document-derived regexes"]
fn document_patterns_are_released_with_the_code_block() -> Result<(), Box<dyn std::error::Error>> {
    let live = || gui::heap::now().expect("counting allocator is installed").live;
    display(&heredocs(0)?, "bash")?;
    let mut samples = Vec::new();
    for batch in [256, 512, 768] {
        let source = heredocs(batch)?;
        display(&source, "plain")?;
        let before = i128::from(live());
        display(&source, "bash")?;
        let first = i128::from(live());
        display(&source, "bash")?;
        let repeat = i128::from(live());
        samples.push((first.saturating_sub(before), repeat.saturating_sub(first)));
    }
    assert!(
        samples
            .iter()
            .all(|(first, repeat)| first.saturating_sub(*repeat) < 65_536),
        "a dropped CodeBlock must release its document patterns: {samples:?}"
    );
    Ok(())
}
