//! App builder: the elements of chatcn's App builder category, laid out as [`crate::composer`] is: the tools around a
//! generated app's live preview (picking, styling, notes, pending edits, layers, versions, theme tokens, the schema
//! and device sizes). Callers write `chatcn::app_builder::element_picker(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

// The four setters of a value an element keeps or its caller keeps (`gui::Bind`), on an element builder whose
// field `$field` holds the `Bind`. The same shape as the other categories' (filed to be lifted into one home).
macro_rules! bind_setters {
    ($field:ident: $ty:ty, $model:ident, $value:ident, $default:ident, $change:ident) => {
        #[doc = concat!("The ", stringify!($field), " is the caller's, both ways.")]
        pub fn $model(mut self, model: impl Into<gui::Model<$ty>>) -> Self {
            self.$field = self.$field.with_model(model);
            self
        }

        #[doc = concat!("The ", stringify!($field), " is the caller's, shown as given; a change is only told.")]
        pub fn $value<M>(mut self, value: impl gui::value::IntoValue<$ty, M>) -> Self {
            self.$field = self.$field.with_value(value);
            self
        }

        #[doc = concat!("The ", stringify!($field), " starts at `value`, kept by the element.")]
        pub fn $default(mut self, value: $ty) -> Self {
            self.$field = self.$field.with_default(value);
            self
        }

        #[doc = concat!("Hears every change of the ", stringify!($field), ".")]
        pub fn $change(mut self, f: impl Fn($ty) + 'static) -> Self {
            self.$field = self.$field.on_change(gui::Callback::new(f));
            self
        }
    };
}

mod glyphs;
mod parts;
pub use parts::{Rect, color_value, format_number};

mod visual_style_panel;
pub use visual_style_panel::{
    FontChoice, PaletteColor, StyleKey, StyleTarget, StyleValue, VisualStyle, VisualStylePanel, VisualStylePanelProps,
    changed_keys, visual_style_panel, visual_style_to_css,
};

mod annotation_pins;
pub use annotation_pins::{
    AnnotationPin, AnnotationPins, AnnotationPinsProps, TargetAt, annotation_pins, format_annotation_message,
};

mod pending_edits;
pub use pending_edits::{
    EditKind, EditMarker, PendingEdit, PendingEditMarkersProps, PendingEdits, PendingEditsProps, SaveStatus,
    pending_edit_markers, pending_edits,
};

mod layers_panel;
pub use layers_panel::{
    LayerChange, LayerKind, LayerNode, LayersPanel, LayersPanelProps, find_layer, layers_panel, move_layer,
    update_layer,
};

mod version_timeline;
pub use version_timeline::{
    AppVersion, VersionChanges, VersionStatus, VersionTimeline, VersionTimelineProps, time_ago, version_timeline,
};

mod theme_token_editor;
pub use theme_token_editor::{
    ContrastPair, ThemePreset, ThemeTokenDef, ThemeTokenEditor, ThemeTokenEditorProps, ThemeValues, TokenKind,
    contrast_ratio, format_oklch, theme_token_editor, theme_tokens_to_css, wcag_level,
};

mod db_schema_diagram;
pub use db_schema_diagram::{
    DbColumn, DbSchemaDiagram, DbSchemaDiagramProps, DbTable, Relation, SchemaStatus, db_schema_diagram, layout_tables,
    relations, table_height,
};

mod device_switcher;
pub use device_switcher::{
    Breakpoint, DeviceKind, DevicePreset, DeviceSize, DeviceSwitcher, DeviceSwitcherProps, active_breakpoint,
    device_switcher, fit_scale, matching_preset,
};

mod element_picker;
pub use element_picker::{
    ElementPicker, ElementPickerProps, PickNode, PickedElement, element_picker, parse_path, path_text, pick_at, picked,
};
