//! Per-view drawing code, split out of `src/app.rs`.
//!
//! Each module owns the widgets of exactly one sidebar view and is entered
//! through its `draw_<view>_view` method. The move was mechanical: method
//! bodies are unchanged, all state still lives on [`crate::app::RivuletApp`],
//! and helpers shared by more than one view stay in `app.rs`.

mod assistant;
mod help;
mod live;
mod mixer;
mod record;
mod scenes;
mod settings;
mod stream;
mod workspace;

/// A finite width for a widget that should fill the space it is given.
///
/// `Ui::available_width` is infinite inside a horizontal scroll area, and an
/// infinite desired width turns the widget's layout rect into NaN - the
/// headless page test caught exactly that on Linux for the master VU bar - so
/// the fallback is used whenever the available width is not usable.
pub(crate) fn fill_width(ui: &eframe::egui::Ui, fallback: f32) -> f32 {
    let width = ui.available_width();
    if width.is_finite() && width > 0.0 {
        width
    } else {
        fallback
    }
}
