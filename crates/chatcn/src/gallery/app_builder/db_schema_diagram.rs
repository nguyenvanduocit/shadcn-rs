//! The schema behind the booking page, the waitlist just added, and the diagram's states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal, div};

use super::labelled;
use crate::app_builder::{DbColumn, DbSchemaDiagramProps, DbTable, SchemaStatus, db_schema_diagram};
use crate::gallery::{click_named, example, page_frame};

fn col(name: &str, ty: &str) -> DbColumn {
    DbColumn::new(name, ty)
}

fn id() -> DbColumn {
    col("id", "uuid").pk()
}

fn fk(name: &str, table: &str) -> DbColumn {
    col(name, "uuid").references(table, "id")
}

/// Eight tables behind the booking page; the waitlist is new.
pub(crate) fn tables() -> Vec<DbTable> {
    let row = |cells: &[&str]| cells.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
    vec![
        DbTable::new(
            "instructors",
            vec![
                id(),
                col("name", "text"),
                col("bio", "text").nullable(),
                col("created_at", "timestamptz"),
            ],
        )
        .row_count(4),
        DbTable::new(
            "classes",
            vec![
                id(),
                col("title", "text"),
                col("kind", "text"),
                fk("instructor_id", "instructors"),
                col("price_cents", "int4"),
                col("capacity", "int2"),
            ],
        )
        .row_count(9),
        DbTable::new(
            "sessions",
            vec![
                id(),
                fk("class_id", "classes"),
                col("starts_at", "timestamptz"),
                col("ends_at", "timestamptz"),
                col("room", "text"),
            ],
        )
        .row_count(63)
        .rows(vec![
            row(&["7c1e…", "wheel-101", "2026-11-04 18:30", "2026-11-04 20:30", "Front"]),
            row(&["9a02…", "tiles", "2026-11-08 10:00", "2026-11-08 13:00", "Back"]),
            row(&[
                "b44f…",
                "glaze-lab",
                "2026-11-06 19:00",
                "2026-11-06 21:00",
                "Kiln room",
            ]),
        ]),
        DbTable::new(
            "bookings",
            vec![
                id(),
                fk("session_id", "sessions"),
                fk("member_id", "members"),
                col("status", "text"),
                col("paid_cents", "int4"),
                col("created_at", "timestamptz"),
            ],
        )
        .row_count(3417),
        DbTable::new(
            "payments",
            vec![
                id(),
                fk("booking_id", "bookings"),
                col("provider_ref", "text"),
                col("amount_cents", "int4"),
                col("status", "text"),
            ],
        )
        .row_count(3302),
        DbTable::new(
            "gift_cards",
            vec![
                id(),
                col("code", "text"),
                col("amount_cents", "int4"),
                fk("purchaser_id", "members"),
                fk("redeemed_by", "members").nullable(),
                col("message", "text").nullable().status(SchemaStatus::Changed),
                col("expires_at", "date"),
                col("created_at", "timestamptz"),
                col("updated_at", "timestamptz"),
                col("note", "text").nullable(),
            ],
        )
        .row_count(57),
        DbTable::new(
            "members",
            vec![
                id(),
                col("email", "text"),
                col("name", "text"),
                col("phone", "text").nullable(),
                col("membership", "text").nullable(),
                col("joined_at", "timestamptz"),
            ],
        )
        .row_count(1284),
        DbTable::new(
            "waitlist_entries",
            vec![
                id(),
                fk("session_id", "sessions"),
                fk("member_id", "members"),
                col("position", "int2").status(SchemaStatus::New),
                col("notified_at", "timestamptz").nullable().status(SchemaStatus::New),
            ],
        )
        .row_count(0)
        .status(SchemaStatus::New),
    ]
}

/// The demo, then the states.
pub fn render() -> Element {
    component(|| {
        let open: Signal<Option<String>> = Signal::new(None);
        page_frame(
            "Database schema diagram",
            "Tables and relations from the generated schema with crow's foot ends. Hover a table to trace its \
             relations, open one for sample rows, and see what the last prompt added.",
            [
                example(
                    "Generated schema",
                    div().width(1040.0).child(
                        db_schema_diagram(DbSchemaDiagramProps::default().tables(tables())).selected_model(open),
                    ),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .width(1040.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(16.0)
                                .child(labelled(
                                    "New table, rows loading",
                                    div().width(512.0).child(
                                        db_schema_diagram(
                                            DbSchemaDiagramProps::default()
                                                .tables(tables())
                                                .rows_loading(true)
                                                .height(400.0),
                                        )
                                        .default_selected(Some("sessions".to_owned())),
                                    ),
                                ))
                                .child(labelled(
                                    "New table, no rows yet",
                                    div().width(512.0).child(
                                        db_schema_diagram(
                                            DbSchemaDiagramProps::default().tables(tables()).height(400.0),
                                        )
                                        .default_selected(Some("waitlist_entries".to_owned())),
                                    ),
                                )),
                        )
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(16.0)
                                .child(labelled(
                                    "Reading schema",
                                    div().width(512.0).child(db_schema_diagram(
                                        DbSchemaDiagramProps::default().loading(true).height(220.0),
                                    )),
                                ))
                                .child(labelled(
                                    "No database yet",
                                    div()
                                        .width(512.0)
                                        .child(db_schema_diagram(DbSchemaDiagramProps::default().height(220.0))),
                                )),
                        )
                        .child(labelled(
                            "Migration failed",
                            db_schema_diagram(
                                DbSchemaDiagramProps::default()
                                    .error(Some(
                                        "Migration 0007_waitlist failed: relation sessions is locked by a running \
                                         backup. Wait for the backup to finish, then retry."
                                            .to_owned(),
                                    ))
                                    .height(220.0),
                            ),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Open a table's rows, zoom in, then close the rows.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "db-schema-diagram-table")?;
    s.frame("rows open")?;
    click_named(s, "db-schema-diagram-zoom-in")?;
    s.frame("zoomed")?;
    click_named(s, "db-schema-diagram-close")?;
    s.frame("closed")?;
    Ok(())
}
