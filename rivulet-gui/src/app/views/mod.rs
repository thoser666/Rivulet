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
