//! Assistant view — drawing code split out of `src/app.rs`.

use super::super::*;

impl RivuletApp {
    /// Draws the Assistant view. The view is still a planned milestone, so it
    /// renders the shared "section planned" placeholder with its milestone.
    pub(crate) fn draw_assistant_view(&mut self, ui: &mut egui::Ui) {
        if let Some(milestone) = AppView::Assistant.planned_milestone() {
            ui.add_space(20.0);
            ui.label(self.tr_fmt("section_planned", &[milestone.to_string()]));
        }
    }
}
