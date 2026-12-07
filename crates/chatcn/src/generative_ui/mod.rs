//! Generative UI: the widgets a model draws into an answer (charts, stats, comparisons, forms, calculators, cards
//! for places, products, flights, events and people, confirmations and quick replies), and the renderer that turns
//! a model's spec into them. Callers write `chatcn::generative_ui::stat_card(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

pub(crate) mod glyphs;
pub(crate) mod parts;

mod calculator_widget;
mod card_carousel;
mod chart;
mod comparison_table;
mod confirmation_card;
mod contact_card;
mod event_card;
mod flight_card;
mod form_widget;
mod gen_ui;
mod gen_ui_spec;
mod map_placeholder;
mod mcp_app_frame;
mod order_summary;
mod pattern;
mod product_card;
mod quick_replies;
mod stat_card;
mod ticker_card;
mod timeline_widget;
mod weather_card;

pub use card_carousel::{CardCarouselProps, CarouselItem, CarouselRender, CarouselSlide, card_carousel};
pub use confirmation_card::{
    ConfirmationCardProps, ConfirmationDetail, ConfirmationLine, ConfirmationStatus, confirmation_card,
};
pub use contact_card::{
    ContactCardLabels, ContactCardProps, ContactHours, ContactKind, ContactLayout, ContactLink, OpenState, contact_card,
};
pub use event_card::{
    CalendarEvent, CalendarProvider, EventAttendee, EventCardLabels, EventCardProps, EventConflict, EventLayout,
    EventStatus, Rsvp, build_ics, event_card, google_calendar_url, outlook_calendar_url,
};
pub use flight_card::{
    FlightBaggage, FlightCardLabels, FlightCardProps, FlightLayout, FlightLeg, FlightPlace, FlightSegment, FlightStop,
    flight_card,
};
pub use gen_ui::{
    GEN_UI_TYPES, GenUi, GenUiAction, GenUiProps, gen_ui, gen_ui_from_call, gen_ui_from_part, gen_ui_renderers,
};
pub use map_placeholder::{MapDirections, MapPlaceholderProps, MapSlot, map_placeholder};
pub use mcp_app_frame::{McpAppDisplayMode, McpAppFrameLabels, McpAppFrameProps, McpAppView, mcp_app_frame};
pub use order_summary::{
    ConfirmMode, OrderDiscount, OrderItem, OrderLayout, OrderStatus, OrderSummaryLabels, OrderSummaryProps,
    PaymentMethod, ShippingAddress, order_summary,
};
pub use product_card::{
    CartState, ProductCardLabels, ProductCardProps, ProductLayout, ProductOption, ProductSelection, ProductStock,
    ProductVariant, product_card,
};
pub use quick_replies::{
    QuickRepliesLabels, QuickRepliesLayout, QuickRepliesMode, QuickRepliesProps, QuickReplyAnswer, QuickReplyOption,
    quick_replies,
};
pub use ticker_card::{
    MarketState, TickerCardLabels, TickerCardProps, TickerLayout, TickerMarket, TickerPoint, ticker_card,
};

pub use gen_ui_spec::{GenUiInput, GenUiNode, MAX_DEPTH, MAX_LEN, StackDirection, from_a2ui, resolve_gen_ui};
pub use timeline_widget::{TimelineItem, TimelineStatus, TimelineVariant, TimelineWidgetProps, timeline_widget};

pub use weather_card::{TempUnit, WeatherCardProps, WeatherCondition, WeatherDay, WeatherHour, weather_card};

pub use calculator_widget::{
    CalculatorCompute, CalculatorInput, CalculatorOutput, CalculatorWidget, CalculatorWidgetProps, calculator_widget,
    evaluate_formula,
};
pub use form_widget::{FieldOption, FieldType, FormField, FormStatus, FormValues, FormWidgetProps, form_widget};
pub use parts::ActionReply;

pub use comparison_table::{
    AttributeType, Better, ComparisonAttribute, ComparisonOption, ComparisonTableProps, ComparisonValue,
    comparison_table,
};

pub use chart::{
    Chart, ChartDatum, ChartHeadline, ChartLayout, ChartProps, ChartSeries, ChartType, ChartView, ProportionItem,
    ProportionProps, ProportionStyle, ValueLabels, chart, proportion_bar, proportion_donut,
};

pub use parts::{
    CardLayout, CardVariant, Curve, GoodDirection, NumberFormat, chart_color, format_compact, format_delta,
    format_money, format_money_exact, format_number,
};
pub use stat_card::{
    SparklineProps, StatCardProps, StatCardSize, StatDelta, StatTarget, StatValue, TrendStyle, spark_bars, sparkline,
    stat_card, stat_card_group,
};
