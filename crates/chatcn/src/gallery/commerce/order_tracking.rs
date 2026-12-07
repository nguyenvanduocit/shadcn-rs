//! Order tracking: a parcel between depots, and the states.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{OrderTrackingProps, TrackingEvent, TrackingItem, TrackingStatus, order_tracking};
use crate::gallery::content::picture;
use crate::gallery::{click_named, example, page_frame};

/// A parcel in transit.
#[must_use]
pub fn parcel() -> OrderTrackingProps {
    OrderTrackingProps::new(TrackingStatus::InTransit)
        .progress(0.6)
        .eta_day(Some("Thursday".to_owned()))
        .eta_detail(Some("6 Nov, 10:00 to 14:00".to_owned()))
        .carrier(Some("Parcelway Ground".to_owned()))
        .tracking_number(Some("PW 4471 0932 8810".to_owned()))
        .carrier_href(Some("https://parcelway.example/track".to_owned()))
        .map_href(Some("https://maps.example".to_owned()))
        .item(Some(TrackingItem::new("Tarn 22 L daypack").image(picture(
            48,
            48,
            [200, 210, 220],
            [30, 36, 52],
        ))))
        .events(vec![
            TrackingEvent::new("e1", "Sun 2 Nov, 18:40", "Label created"),
            TrackingEvent::new("e2", "Mon 3 Nov, 09:12", "Picked up").place(Some("Portland, OR".to_owned())),
            TrackingEvent::new("e3", "Mon 3 Nov, 22:05", "Departed facility").place(Some("Portland, OR".to_owned())),
            TrackingEvent::new("e4", "Tue 4 Nov, 06:12", "Arrived at hub").place(Some("Sacramento, CA".to_owned())),
            TrackingEvent::new("e5", "Tue 4 Nov, 08:30", "Departed hub").place(Some("Sacramento, CA".to_owned())),
        ])
        .on_open_url(|_| {})
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Order tracking",
        "Where a parcel is: the answer first, a rail of four stops, the carrier row and the scan history.",
        [
            example("Order tracking", order_tracking(parcel())),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(order_tracking(parcel().status(TrackingStatus::OutForDelivery)))
                    .child(order_tracking(
                        parcel()
                            .status(TrackingStatus::Exception)
                            .exception_step(2)
                            .exception(Some("Delivery attempted, nobody home. Next try tomorrow.".to_owned())),
                    ))
                    .child(order_tracking(
                        parcel()
                            .status(TrackingStatus::Delivered)
                            .delivered_at(Some("today at 11:08".to_owned())),
                    ))
                    .child(order_tracking(parcel().status(TrackingStatus::Ordered)))
                    .child(order_tracking(OrderTrackingProps::default().loading(true)))
                    .child(order_tracking(
                        OrderTrackingProps::default()
                            .error(Some("The carrier did not answer.".to_owned()))
                            .on_retry(|| {}),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Opens the scan history.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "order-tracking-history-toggle")?;
    s.frame("history")?;
    Ok(())
}
