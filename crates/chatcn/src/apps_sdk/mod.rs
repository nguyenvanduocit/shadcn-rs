//! Apps SDK: the elements of chatcn's Apps SDK category, laid out as [`crate::composer`] is.

// B30.
mod availability_picker;
mod business_profile;
mod checklist_widget;
mod currency_widget;
mod definition_card;
mod doc_card;
mod file_picker_widget;
mod location_picker;
mod media_widget;
mod message_draft;
mod news_stack;
mod poll_widget;
mod rating_widget;
mod rsvp_card;
mod sheet_widget;
mod slides_widget;
mod translation_card;
mod widget_skeletons;

pub use availability_picker::{
    AvailabilityPickerBooking, AvailabilityPickerProps, AvailabilityPickerStatus, availability_picker,
};
pub use business_profile::{
    BusinessProfileAction, BusinessProfileDetail, BusinessProfileHours, BusinessProfileKind, BusinessProfileLocalTime,
    BusinessProfileProps, business_profile,
};
pub use checklist_widget::{ChecklistWidgetItem, ChecklistWidgetProps, checklist_widget};
pub use currency_widget::{CurrencyWidgetProps, currency_widget};
pub use definition_card::{
    DefinitionCardEntry, DefinitionCardProps, DefinitionCardSense, DefinitionCardUsage, definition_card,
};
pub use doc_card::{DocCardAccess, DocCardKind, DocCardProps, DocCardQuote, DocCardSection, DocCardStatus, doc_card};
pub use file_picker_widget::{FilePickerWidgetEntry, FilePickerWidgetKind, FilePickerWidgetProps, file_picker_widget};
pub use location_picker::{
    LocationPickerBase, LocationPickerDescription, LocationPickerFeature, LocationPickerFeatureKind,
    LocationPickerPoint, LocationPickerPosition, LocationPickerProps, LocationPickerSpot, location_picker,
};
pub use media_widget::{MediaWidgetChapter, MediaWidgetKind, MediaWidgetProps, MediaWidgetTransport, media_widget};
pub use message_draft::{
    MessageDraftChannel, MessageDraftProps, MessageDraftRecipient, MessageDraftStatus, message_draft,
};
pub use news_stack::{NewsStackItem, NewsStackProps, NewsStackStatus, news_stack};
pub use poll_widget::{PollWidgetOption, PollWidgetProps, PollWidgetStatus, poll_widget};
pub use rating_widget::{RatingWidgetAnswer, RatingWidgetKind, RatingWidgetProps, rating_widget};
pub use rsvp_card::{
    RsvpCardEvent, RsvpCardGuests, RsvpCardProps, RsvpCardReply, RsvpCardSlot, RsvpCardStatus, rsvp_card,
};
pub use sheet_widget::{
    SheetWidgetCellKind, SheetWidgetChange, SheetWidgetColumn, SheetWidgetCompute, SheetWidgetProps, SheetWidgetRow,
    sheet_widget,
};
pub use slides_widget::{SlidesWidgetBar, SlidesWidgetProps, SlidesWidgetSlide, SlidesWidgetTheme, slides_widget};
pub use translation_card::{TranslationCardPair, TranslationCardProps, TranslationCardSide, translation_card};
pub use widget_skeletons::{
    WidgetLoadingPhase, WidgetLoadingProps, WidgetSkeletonKind, WidgetSkeletonsProps, widget_loading, widget_skeletons,
};

// B31.
mod b31_parts;
mod chess_board;
mod chess_board_rules;
mod countdown_widget;
mod delegated_payment;
mod email_draft;
mod explorable_lesson;
mod fullscreen_widget;
mod instant_checkout;
mod kanban_widget;
mod list_map_widget;
mod oauth_connect;
mod pip_widget;
mod recipe_card;
mod score_card;
mod seat_map;
mod simulation_widget;
mod stock_quote;
mod widget_display_modes;
mod widget_host_simulator;

pub use b31_parts::{AppTimerStatus, AppWidgetSlot, AppWidgetStatus};
pub use chess_board::{CHESS_START_FEN, ChessBoardProps, ChessMove, ChessOrientation, ChessPlayer, chess_board};
pub use countdown_widget::{CountdownMode, CountdownWidgetProps, countdown_widget};
pub use delegated_payment::{
    DelegatedCharge, DelegatedExpiry, DelegatedGrant, DelegatedMerchant, DelegatedPaymentProps, DelegatedStatus,
    delegated_payment,
};
pub use email_draft::{EmailDraftProps, EmailDraftStatus, EmailDraftValue, EmailRecipient, email_draft};
pub use explorable_lesson::{
    ExplorableLessonProps, LessonDrawing, LessonFrame, LessonParam, LessonStep, LessonValues, explorable_lesson,
};
pub use fullscreen_widget::{FullscreenWidgetProps, fullscreen_widget};
pub use instant_checkout::{
    CheckoutAddress, CheckoutLine, CheckoutOrder, CheckoutPayment, CheckoutShipping, CheckoutStatus,
    InstantCheckoutProps, instant_checkout, quote_checkout,
};
pub use kanban_widget::{KanbanColumn, KanbanMove, KanbanTask, KanbanWidgetProps, kanban_widget};
pub use list_map_widget::{ListMapWidgetProps, MapPlace, list_map_widget};
pub use oauth_connect::{OAuthConnectProps, OAuthConnectStatus, OAuthScope, OAuthService, oauth_connect};
pub use pip_widget::{PipWidgetProps, pip_widget};
pub use recipe_card::{RecipeCardProps, RecipeImage, RecipeIngredient, RecipeStep, recipe_card};
pub use score_card::{ScoreCardProps, ScoreEvent, ScoreEventKind, ScorePhase, ScoreTeam, score_card};
pub use seat_map::{SeatMapLayout, SeatMapProps, SeatMapRow, SeatMapSeat, SeatMapStatus, SeatMapTier, seat_map};
pub use simulation_widget::{
    SimulationModel, SimulationParam, SimulationRun, SimulationValues, SimulationWidgetProps, compound, projectile,
    simulation_widget,
};
pub use stock_quote::{StockMarket, StockPoint, StockQuoteProps, StockStat, stock_quote};
pub use widget_display_modes::{
    PipCorner, WidgetDisplayMode, WidgetDisplayModesProps, WidgetModeContext, WidgetSafeArea, WidgetStrategy,
    use_widget_display_mode, widget_display_modes,
};
pub use widget_host_simulator::{
    WidgetDevice, WidgetHostContext, WidgetHostEvent, WidgetHostSimulatorProps, WidgetHostTool, use_widget_host,
    widget_host_simulator,
};
