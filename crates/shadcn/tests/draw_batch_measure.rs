//! GPU draw calls, pipeline and bind group sets per frame on gallery pages,
//! and what reordering the canvas pass's draws that do not overlap could do
//! (`gui::gpu::batch`, D334 T4): `floor` (no legal order has fewer runs) and
//! `reached` (a legal order has this many). A measure: no draw is reordered.
//! The bound is gathered with `GUI_DRAW_BOUND=1` only (it is quadratic in a
//! part's draws); the GPU call counts always are.
//!
//! Every comparison is over one scope (failure class 45): the canvas pass's
//! own calls against the measure of the canvas pass's parts. The whole
//! frame's calls (tiles, layers, backdrops, icon masks) are reported, not
//! divided by a canvas count.
//!
//! The pages are the docs pages' compositions (the docs example's pages are
//! not reachable from a test), picked for the kinds a frame draws: fills,
//! icons, images, curve and atlas text, a data chunk, an opacity layer and a
//! backdrop, and the r1 reviewer's `apart` and `mixed`.

use gui::component::once;
use gui::list::ListState;
use gui::prelude::*;
use gui::{Icon, ImageSource, Scenario, ScenarioError, TextField, Track, column, div, row, text};
use shadcn::dropdown_menu::{
    MenuItem, dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_trigger,
};
use shadcn::{AlertVariant, BadgeVariant, ButtonSize, ButtonVariant, Orientation};
use shadcn::{ChartCrosshair, ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};
use shadcn::{avatar, button, input, label, table_body_virtual, table_cell, table_row};

fn table() -> gui::Element {
    let list = ListState::new(32.0);
    let body = once::component(move || {
        table_body_virtual(
            &list,
            || 200,
            |i| i,
            |row| {
                table_row(&[Track::Fr(1.0)], false)
                    .height(32.0)
                    .child(table_cell(format!("Row {}", row.key())))
            },
        )
    });
    div().width(480.0).height(400.0).child(body).into_element()
}

/// Base components side by side, text over fills over borders, six times.
fn base() -> gui::Element {
    once::component(|| {
        column(|lay| {
            for i in 0..6 {
                lay.hug(row(|r| {
                    r.hug(button(ButtonVariant::Default, ButtonSize::Default).child(format!("Save {i}")));
                    r.hug(button(ButtonVariant::Outline, ButtonSize::Default).child("Cancel"));
                    r.hug(shadcn::badge(BadgeVariant::Secondary).child("Draft"));
                    r.hug(shadcn::kbd().child("K"));
                    r.hug(shadcn::progress(40.0));
                }));
                lay.hug(shadcn::separator(Orientation::Horizontal));
            }
        })
    })
    .into_element()
}

fn chart() -> gui::Element {
    let rows = (0..12_u16)
        .map(|i| {
            ChartRow::new(
                f32::from(i),
                i.to_string(),
                format!("G{i}"),
                vec![f32::from(i % 5) + 1.0, 2.0],
            )
        })
        .collect();
    let series = vec![
        ChartSeries::new("A".into(), gui::Color::hex(0x2563eb)),
        ChartSeries::new("B".into(), gui::Color::hex(0xe11d48)),
    ];
    div()
        .child(
            div().width(480.0).child(chart_xy(
                ChartXy::new(
                    ChartMark::Bar {
                        group_padding: 0.1,
                        bar_padding: 0.1,
                        radius: gui::Corners::all(0.0),
                    },
                    series,
                    rows,
                )
                .crosshair(Some(ChartCrosshair::default())),
            )),
        )
        .into_element()
}

fn menu() -> gui::Element {
    dropdown_menu()
        .child(dropdown_menu_trigger(div().width(120.0).height(30.0).child("Open")))
        .child(dropdown_menu_content().children(
            (0..8).map(|i| dropdown_menu_item(&format!("Item {i}"), MenuItem::default()).child(format!("Item {i}"))),
        ))
        .into_element()
}

/// The r1 reviewer's page: two boxes 150 px apart, each a fill under a
/// 140 px glyph (curve text). Drawn fill, glyph, fill, glyph: 4 runs, and
/// the two boxes do not overlap, so 2 batches are legal.
fn apart() -> gui::Element {
    let boxed = |c: &str| {
        div()
            .width(120.0)
            .height(170.0)
            .background(gui::Color::hex(0xe2e8f0))
            .child(text(c).text_size(140.0).line_height(170.0))
    };
    row(|r| {
        r.hug(boxed("A"));
        r.hug(boxed("B"));
    })
    .gap(150.0)
    .into_element()
}

/// The r1 reviewer's page: curve text (above the atlas's 128 ppem), atlas
/// text and an icon, side by side three times.
fn mixed() -> gui::Element {
    column(|lay| {
        for i in 0..3 {
            lay.hug(row(|r| {
                r.hug(text(format!("H{i}")).text_size(140.0).line_height(150.0));
                r.hug(gui::icon(Icon::Check));
                r.hug(text("Body copy in the atlas").text_size(14.0).line_height(20.0));
            }));
        }
    })
    .into_element()
}

/// The docs card page's login card: atlas text, fills, borders, inputs.
fn card() -> gui::Element {
    let email = TextField::new("");
    let password = TextField::new("");
    shadcn::card(|card| {
        card.width(384.0)
            .header(|header| {
                header
                    .title("Login to your account")
                    .description("Enter your email below to login to your account")
                    .action(|action| action.child(button(ButtonVariant::Link, ButtonSize::Default).child("Sign Up")))
            })
            .content(|content| {
                content.child(
                    column(|lay| {
                        lay.hug(label("Email"));
                        lay.hug(input().field(email).placeholder("m@example.com"));
                        lay.hug(label("Password"));
                        lay.hug(input().field(password));
                        lay.hug(button(ButtonVariant::Default, ButtonSize::Default).child("Login"));
                        lay.hug(button(ButtonVariant::Outline, ButtonSize::Default).child("Login with Google"));
                    })
                    .gap(8.0),
                )
            })
    })
    .into_element()
}

/// The docs alert page: alerts with icons, titles and descriptions.
fn alert() -> gui::Element {
    div()
        .width(448.0)
        .child(shadcn::alert(AlertVariant::Default, Some(Icon::CircleCheck), |alert| {
            alert.title("Payment successful").description(|description| {
                description
                    .child("Your payment of $29.99 has been processed. A receipt has been sent to your email address.")
            })
        }))
        .child(shadcn::alert(AlertVariant::Default, Some(Icon::Info), |alert| {
            alert.title("New feature available").description(|description| {
                description.child("We've added dark mode support. You can enable it in your account settings.")
            })
        }))
        .child(shadcn::alert(
            AlertVariant::Destructive,
            Some(Icon::CircleAlert),
            |alert| {
                alert.title("Payment failed").description(|description| {
                    description
                        .child("Your payment could not be processed. Please check your payment method and try again.")
                })
            },
        ))
        .into_element()
}

/// A 32 x 32 picture, its pattern by `seed`.
fn photo(seed: u8) -> Option<ImageSource> {
    let pixels: Vec<u8> = (0..32_u8)
        .flat_map(|y| (0..32_u8).flat_map(move |x| [x.wrapping_mul(8), y.wrapping_mul(8), seed, 255]))
        .collect();
    ImageSource::from_rgba(32, 32, &pixels)
}

/// The docs avatar page: pictures (images) and fallbacks (text) side by
/// side, and a group of three over each other.
fn avatars() -> gui::Element {
    let pics = [photo(40), photo(120), photo(200)];
    let person = |image: Option<&ImageSource>, initials: &str| {
        avatar(|a| {
            a.image(image);
            a.fallback(initials);
        })
    };
    column(|lay| {
        lay.hug(row(|r| {
            for (p, name) in pics.iter().zip(["CN", "LR", "ER"]) {
                r.hug(person(p.as_ref(), name));
            }
            r.hug(person(None, "NA"));
        }));
        lay.hug(shadcn::avatar_group(|group| {
            for (p, name) in pics.iter().zip(["CN", "LR", "ER"]) {
                group.avatar(person(p.as_ref(), name));
            }
            group.count("+3");
        }));
    })
    .gap(16.0)
    .into_element()
}

/// Claude r1 I2's page: a group at half opacity (a layer) holding two
/// overlapping boxes and a line of text, beside one drawn straight.
fn layered() -> gui::Element {
    let boxes = || {
        div()
            .size(120.0)
            .position(gui::Position::Relative)
            .child(div().size(80.0).background(gui::Color::hex(0x2563eb)))
            .child(
                div()
                    .size(80.0)
                    .position(gui::Position::Absolute)
                    .left(40.0)
                    .top(40.0)
                    .background(gui::Color::hex(0xe11d48)),
            )
    };
    row(|r| {
        r.hug(div().opacity(0.5).child(boxes()).child(text("Half")));
        r.hug(div().child(boxes()).child(text("Whole")));
    })
    .gap(24.0)
    .into_element()
}

/// A sheet over stripes and text, blurring what lies below it (a backdrop).
fn backdrop() -> gui::Element {
    let stripes = (0..20).fold(div().size(200.0).display(Display::Flex), |row, i| {
        row.child(div().width(5.0).height(200.0).background(gui::Color::BLACK))
            .child(div().width(5.0).height(200.0).child(text(format!("{i}"))))
    });
    let sheet = div()
        .position(gui::Position::Absolute)
        .left(40.0)
        .top(40.0)
        .size(120.0)
        .backdrop(Some(gui::Backdrop::new(8.0)))
        .child(text("Over a blur"));
    div()
        .size(200.0)
        .position(gui::Position::Relative)
        .child(stripes)
        .child(sheet)
        .into_element()
}

/// A frame's counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Counts {
    chunks: usize,
    /// The whole frame.
    draws: usize,
    pipelines: usize,
    binds: usize,
    /// The canvas pass alone, from the encoder.
    canvas_ops: usize,
    canvas_draws: usize,
    canvas_pipelines: usize,
    canvas_binds: usize,
    layers: usize,
    /// The canvas pass's parts, from the batching measure.
    measured: usize,
    runs: usize,
    floor: usize,
    reached: usize,
}

/// One frame's counts. The first frame draws the whole page; with `open`,
/// the frame that shows what the click opened (its damage) is the one
/// measured.
fn frame(make: fn() -> gui::Element, open: Option<&str>) -> Result<Counts, ScenarioError> {
    let mut s = Scenario::measuring(make, 640, 480, 1.0)?;
    if let Some(text) = open {
        s.settle()?;
        s.click_text(text)?;
    }
    let d = s.frame("measured")?.drawn;
    Ok(Counts {
        chunks: d.encoded,
        draws: d.draws,
        pipelines: d.pipeline_sets,
        binds: d.bind_sets,
        canvas_ops: d.canvas_ops,
        canvas_draws: d.canvas_draws,
        canvas_pipelines: d.canvas_pipeline_sets,
        canvas_binds: d.canvas_bind_sets,
        layers: d.layers,
        measured: d.batch_draws,
        runs: d.batch_runs,
        floor: d.batch_floor,
        reached: d.batch_reached,
    })
}

/// A demo's name, page, and the text to click before the measured frame.
type Demo = (&'static str, fn() -> gui::Element, Option<&'static str>);

/// `a` per `b`, times 100 (0 when `b` is 0).
fn ratio(a: usize, b: usize) -> usize {
    a.saturating_mul(100).checked_div(b).unwrap_or(0)
}

fn bound_on() -> bool {
    std::env::var_os("GUI_DRAW_BOUND").is_some_and(|v| v == "1")
}

/// Claude r1 I1 / Codex r1 C1 (class 45): a chart's data chunk sets its
/// pipelines and bind groups inside its replay. They are counted where
/// they are issued, so a one-series chart reports them, not 0.
#[test]
fn a_chart_counts_the_calls_its_replay_issues() -> Result<(), ScenarioError> {
    let one = || {
        div()
            .width(480.0)
            .child(chart_xy(ChartXy::new(
                ChartMark::Bar {
                    group_padding: 0.1,
                    bar_padding: 0.1,
                    radius: gui::Corners::all(0.0),
                },
                vec![ChartSeries::new("A".into(), gui::Color::hex(0x2563eb))],
                vec![ChartRow::new(0.0, "0".into(), "G0".into(), vec![2.0])],
            )))
            .into_element()
    };
    let c = frame(one, None)?;
    assert!(
        c.pipelines > 0 && c.binds > 0 && c.canvas_pipelines > 0 && c.canvas_binds > 0,
        "the replay's calls are counted: {c:?}"
    );
    // A replay sets the frame's bind group, then each command its pipeline
    // before it draws: never more draws than pipeline sets in the pass.
    assert!(c.canvas_draws <= c.canvas_pipelines, "{c:?}");
    Ok(())
}

/// Claude r1 I2 (class 45): a page with an opacity layer draws the layer's
/// boxes in their own pass. The canvas pass's own calls leave them out; the
/// whole frame's count holds them; and, with the measure on, the encoder's
/// canvas ops equal the measure's draws, one scope against one scope.
#[test]
fn a_layered_page_compares_counts_over_one_scope() -> Result<(), ScenarioError> {
    let c = frame(layered, None)?;
    assert!(c.layers > 0, "the group is a layer: {c:?}");
    assert!(
        c.draws > c.canvas_draws,
        "the layer's draws are in the frame, not the canvas pass: {c:?}"
    );
    if bound_on() {
        assert_eq!(c.canvas_ops, c.measured, "one scope: {c:?}");
    } else {
        assert_eq!(
            (c.measured, c.runs, c.floor, c.reached),
            (0, 0, 0, 0),
            "off is off: {c:?}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "score.py --measure"]
#[expect(clippy::print_stdout, reason = "score.py reads deterministic counts")]
fn draw_batch() -> Result<(), ScenarioError> {
    assert!(bound_on(), "run with GUI_DRAW_BOUND=1");
    let demos: [Demo; 11] = [
        ("base", base, None),
        ("table", table, None),
        ("chart", chart, None),
        ("menu", menu, Some("Open")),
        ("apart", apart, None),
        ("mixed", mixed, None),
        ("card", card, None),
        ("alert", alert, None),
        ("avatar", avatars, None),
        ("layered", layered, None),
        ("backdrop", backdrop, None),
    ];
    let mut most = (0_usize, "");
    for (name, make, open) in demos {
        let c = frame(make, open)?;
        assert_eq!(c, frame(make, open)?, "{name}: counts are the same run to run");
        assert!(c.draws > 0 && c.chunks > 0, "{name}: the frame drew the page: {c:?}");
        // One scope against one scope: the measure's draws are the canvas
        // pass's ops as the encoder issued them.
        assert_eq!(
            c.canvas_ops, c.measured,
            "{name}: measure and encoder, canvas pass: {c:?}"
        );
        assert!(
            c.canvas_draws <= c.draws,
            "{name}: the canvas pass is in the frame: {c:?}"
        );
        assert!(
            0 < c.floor && c.floor <= c.reached && c.reached <= c.runs && c.runs <= c.measured,
            "{name}: floor <= reached <= runs <= draws: {c:?}"
        );
        let gain = ratio(c.runs, c.floor);
        if gain > most.0 {
            most = (gain, name);
        }
        println!(
            "\nDRAW-BATCH-MEASURE {name}: chunks {} draws {} pipelines {} binds {} canvas_ops {} canvas_draws {} \
             canvas_pipelines {} canvas_binds {} runs {} floor {} reached {} runs_per_floor_x100 {} runs_per_reached_x100 {}",
            c.chunks,
            c.draws,
            c.pipelines,
            c.binds,
            c.canvas_ops,
            c.canvas_draws,
            c.canvas_pipelines,
            c.canvas_binds,
            c.runs,
            c.floor,
            c.reached,
            gain,
            ratio(c.runs, c.reached)
        );
    }
    // The most reordering could gain on these pages (decision input).
    println!("\nDRAW-BATCH-MEASURE most: runs_per_floor_x100 {}", most.0);
    println!("the most is on {}", most.1);
    Ok(())
}
