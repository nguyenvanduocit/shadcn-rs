//! Chunking config gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{
    ChunkTone, ChunkingConfigProps, ChunkingSample, ChunkingStrategy, ChunkingValue, chunking_config,
};

const TEXT: &str = "# Shipping to the islands\n\nOrders to island postcodes leave the mainland depot on Tuesdays and Fridays. A parcel booked after noon waits for the next sailing. Tracking shows the ferry leg as a single step.\n\nHeavy items over thirty kilograms go by freight instead. Freight adds two to four days and needs a phone number for the driver.\n\n## Delays\n\nStorms cancel sailings a few times each winter. When that happens the depot holds parcels and the tracking page says so. Customers are not charged again for the next sailing.\n\n## Returns from the islands\n\nIsland customers return items with a prepaid label. The label covers the ferry leg, so the refund is not reduced. Returns take a week longer to reach the warehouse.";

fn sample() -> ChunkingSample {
    ChunkingSample::new("island-shipping.md", TEXT)
}

/// Applied settings with a priced footer; then a model limit that warns; then read only.
pub fn render() -> Element {
    let value = Signal::new(ChunkingValue::new(ChunkingStrategy::Recursive, 128, 16));
    let applied = Signal::new(ChunkingValue::new(ChunkingStrategy::Recursive, 128, 16));
    page_frame(
        "Chunking config",
        "Choose how documents are cut, and see the chunks a sample becomes before the corpus is re-embedded.",
        [
            example(
                "Changes are priced before they are applied",
                chunking_config(move || {
                    ChunkingConfigProps::default()
                        .sample(sample())
                        .applied_value(Some(applied.get()))
                        .corpus_tokens(Some(48_000_000))
                        .cents_per_million_tokens(Some(2))
                        .height(320.0)
                        .on_apply(move |v| applied.set(v))
                })
                .value(value),
            ),
            example(
                "A small model input and a large overlap warn",
                chunking_config(
                    ChunkingConfigProps::default()
                        .sample(sample())
                        .token_limit(Some(96))
                        .tone(ChunkTone::Mono)
                        .height(240.0),
                )
                .default_value(ChunkingValue::new(ChunkingStrategy::Fixed, 160, 64)),
            ),
            example(
                "Read only",
                chunking_config(
                    ChunkingConfigProps::default()
                        .sample(sample())
                        .disabled(true)
                        .disabled_reason(Some("Only workspace owners change chunking.".into()))
                        .height(200.0),
                )
                .default_value(ChunkingValue::new(ChunkingStrategy::Heading, 512, 0)),
            ),
        ],
    )
    .into_element()
}

/// Pick a strategy and see the footer price the change.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "chunking-config-strategy")?;
    s.frame("strategy")?;
    Ok(())
}
