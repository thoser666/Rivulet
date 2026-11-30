//! Help view — drawing code split out of `src/app.rs`.
//!
//! Pure move: every method body is unchanged, the state still lives on
//! `RivuletApp` and the view is entered through `draw_help_view`.

use super::super::*;

impl RivuletApp {
    pub(crate) fn draw_help_view(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(self.tr("nav_help")).strong());
        ui.separator();
        ui.label(self.tr("help_intro"));
        for (label, path) in help_documents() {
            ui.horizontal(|ui| {
                let link = egui::RichText::new(label).underline();
                if ui.link(link).clicked() {
                    open_help_document(path);
                }
                ui.hyperlink_to(path, help_document_url(path));
            });
        }
        ui.small(self.tr("help_open_from_repository"));
    }
}
