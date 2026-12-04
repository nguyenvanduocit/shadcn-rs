//! Request inspector: a draft invoice created through a billing API, with its waterfall and masked credentials;
//! the same call in flight, its phases landing and the wait growing until the response arrives; then the states: a
//! 422, a refused connection, a 204, a 503 with an HTML body and a long URL.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, icon, text};

use crate::code::{HttpRequest, HttpResponse, RequestInspectorProps, RequestStatus, RequestTiming, request_inspector};
use crate::gallery::{click_named, example, page_frame};

const INVOICE: &str = r#"{"id":"in_1Q8f2LrZx","status":"draft","customer":"cus_Q8f2Lr","currency":"eur","subtotal":111300,"tax":22260,"total":133560,"due_date":"2026-11-16","lines":{"data":[{"description":"Seats","quantity":12,"amount":96000},{"description":"Usage","quantity":1,"amount":15300}]}}"#;

fn h(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(n, v)| ((*n).to_owned(), (*v).to_owned())).collect()
}

fn invoice_request() -> HttpRequest {
    HttpRequest::new(
        "POST",
        "https://api.ledgerline.dev/v2/invoices?expand=lines&idempotent=true",
    )
    .headers(h(&[
        ("Authorization", "Bearer sk_live_51Hx9TQ2eZvKYlo2C"),
        ("Content-Type", "application/json"),
        ("Idempotency-Key", "a1f0c3e2-7b5d-4c9e-8f6a-2d4b1e3c5a7f"),
    ]))
    .body(Some(
        r#"{"customer":"cus_Q8f2Lr","currency":"eur","lines":[{"price":"pr_seat","quantity":12}]}"#.to_owned(),
    ))
}

fn invoice_response() -> HttpResponse {
    HttpResponse::new(201)
        .headers(h(&[
            ("Content-Type", "application/json; charset=utf-8"),
            ("Content-Length", "380"),
            ("Date", "Mon, 02 Nov 2026 14:31:07 GMT"),
            ("Location", "/v2/invoices/in_1Q8f2LrZx"),
            ("Request-Id", "req_7Hk2LmQp9"),
            ("Idempotent-Replayed", "false"),
            ("Set-Cookie", "__session=9b2f61c4e8; Path=/; HttpOnly; Secure"),
            ("Cache-Control", "no-store"),
            ("Server", "ledgerline"),
        ]))
        .body(Some(INVOICE.to_owned()))
        .size(Some(380))
}

fn full_timing() -> RequestTiming {
    RequestTiming::default()
        .dns(Some(18))
        .connect(Some(31))
        .tls(Some(46))
        .wait(Some(212))
        .download(Some(9))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let demo = request_inspector(
            RequestInspectorProps::new(invoice_request())
                .response(Some(invoice_response()))
                .timing(full_timing())
                .label(Some("create_invoice, step 4".to_owned())),
        );
        // In flight: phases land on the clock, the wait grows, then the response.
        let stage = Signal::new(0_u8);
        let started = Signal::new(gui::clock::current_time());
        let play = move || {
            stage.set(0);
            started.set(gui::clock::current_time());
            for (at, s) in [(120_u64, 1_u8), (240, 2), (380, 3), (1_900, 4)] {
                let _ = gui::clock::after(Duration::from_millis(at), move || stage.set(s));
            }
        };
        play();
        let live = request_inspector(move || {
            let s = stage.get();
            let timing = RequestTiming::default()
                .dns((s >= 1).then_some(22))
                .connect((s >= 2).then_some(38))
                .tls((s >= 3).then_some(54))
                .wait((s >= 4).then_some(1_490))
                .download((s >= 4).then_some(12));
            RequestInspectorProps::new(invoice_request())
                .response((s >= 4).then(invoice_response))
                .timing(timing)
                .started_at(Some(started.get()))
                .label(Some("create_invoice, retry 1".to_owned()))
        });
        let wait_only = |w: u64, d: u64| RequestTiming::default().wait(Some(w)).download(Some(d));
        let client_error = request_inspector(
            RequestInspectorProps::new(HttpRequest::new("POST", "https://api.ledgerline.dev/v2/invoices"))
                .response(Some(
                    HttpResponse::new(422)
                        .headers(h(&[("Content-Type", "application/problem+json")]))
                        .body(Some(r#"{"type":"https://api.ledgerline.dev/errors/validation","title":"Invalid line item","detail":"lines[1].unit_amount must be a positive integer in cents.","errors":[{"path":"lines[1].unit_amount","message":"Expected integer, received 38.5"}]}"#.to_owned()))
                        .size(Some(239)),
                ))
                .timing(wait_only(64, 2)),
        );
        let refused = request_inspector(
            RequestInspectorProps::new(HttpRequest::new("GET", "http://localhost:8787/api/health"))
                .status(Some(RequestStatus::Error))
                .error(Some(
                    "Nothing is listening on localhost:8787. Start the dev server with pnpm dev, then retry.".to_owned(),
                ))
                .error_code(Some("ECONNREFUSED".to_owned()))
                .timing(RequestTiming::default().dns(Some(1)).connect(Some(3))),
        )
        .on_retry(|| {});
        let no_content = request_inspector(
            RequestInspectorProps::new(HttpRequest::new(
                "DELETE",
                "https://api.ledgerline.dev/v2/webhooks/wh_31kP",
            ))
            .response(Some(HttpResponse::new(204)))
            .timing(wait_only(88, 0)),
        );
        let html = request_inspector(
            RequestInspectorProps::new(HttpRequest::new("GET", "https://status.northbank.coffee/api/orders/today"))
                .response(Some(
                    HttpResponse::new(503)
                        .headers(h(&[("Content-Type", "text/html"), ("Retry-After", "120")]))
                        .body(Some(
                            "<html>\n  <body>\n    <h1>Down for maintenance</h1>\n    <p>Back by 06:30 UTC.</p>\n  </body>\n</html>"
                                .to_owned(),
                        ))
                        .size(Some(97)),
                ))
                .timing(full_timing().wait(Some(30_400)).download(Some(4))),
        );
        let long = request_inspector(
            RequestInspectorProps::new(HttpRequest::new(
                "GET",
                "https://maps.tiles.example-geo.net/v4/styles/outdoor-2026-q4/tiles/14/8185/5448.vector.pbf?access_token=pk.eyJ1Ijoibm9ydGhiYW5rIiwiYSI6ImNsdzNxIn0&language=en&worldview=GB&fresh=true",
            ))
            .response(Some(
                HttpResponse::new(200)
                    .headers(h(&[("Content-Type", "application/x-protobuf")]))
                    .size(Some(48_000)),
            ))
            .timing(wait_only(41, 63)),
        );
        let pair = |a: Element, b: Element| {
            div()
                .display(Display::Flex)
                .gap(16.0)
                .align_items(Align::Start)
                .child(div().flex_basis(0.0).flex_grow(1.0).min_width(0.0).child(a))
                .child(div().flex_basis(0.0).flex_grow(1.0).min_width(0.0).child(b))
        };
        page_frame(
            "Request inspector",
            "An HTTP request and response with headers, bodies, a timing waterfall and copy as cURL.",
            [
                example("Request inspector", div().width(672.0).child(demo)),
                example(
                    "In flight",
                    div()
                        .width(672.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .child(live)
                        .child(
                            shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
                                .named("request-inspector-send-again")
                                .into_div()
                                .align_self(Align::Start)
                                .child(icon(gui::Icon::RotateCcw).size(12.0))
                                .child(text("Send again"))
                                .on_click(move |_| play()),
                        ),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .child(pair(client_error.into_element(), refused.into_element()))
                        .child(pair(no_content.into_element(), html.into_element()))
                        .child(long),
                ),
            ],
        )
    })
    .into_element()
}

/// Reveal the credentials, open the headers, then let the call in flight land.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "request-inspector-reveal")?;
    click_named(s, "request-inspector-tab-headers")?;
    s.frame("headers")?;
    s.wait(Duration::from_secs(2));
    s.settle()?;
    s.frame("landed")?;
    Ok(())
}
