//! Alterações over the whole canvas, as an IDE's review of changes: on the left, a column with the project's and the
//! branch's pickers, the changed files (all of them, the column scrolls) and the review; on the right, the picked
//! file's diff in all the room left. The same parts as the panel's (mod.rs), side by side.

use super::ChangeGroup;
use crate::app::chat::code_comment::relative;
use crate::prelude::*;

/// The files' column, and the room between it and the diff.
pub(crate) const FILES_WIDTH: f32 = 320.0;
pub(crate) const FILES_GAP: f32 = 12.0;

impl DrawingApp {
    /// In `body`, which ends `bar` over the panel's bottom (the comment's bar, under the diff alone).
    pub(crate) fn changes_full(&mut self, ui: &mut egui::Ui, body: Rect, bar: f32) {
        let colors = self.colors();
        let groups = self.shown_groups();
        let files = body.with_max_x(body.left() + FILES_WIDTH).with_max_y(body.bottom() + bar);
        // a window too narrow leaves the diff no room, not a room inside out
        let diff = body.with_min_x((files.right() + FILES_GAP * 2.0).min(body.right()));

        self.recount_changes(ui.input(|i| i.time), &groups);

        ui.painter().vline(
            files.right() + FILES_GAP,
            body.top() - FILES_GAP..=ui.max_rect().bottom(),
            Stroke::new(1.0, glass_ink(self.dark()).gamma_multiply(0.12)),
        );

        ui.scope_builder(egui::UiBuilder::new().max_rect(files), |ui| {
            egui::ScrollArea::vertical().id_salt("changes_full_files").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                self.changes_files(ui, &groups);
                self.review_section(ui, &groups);
                ui.add_space(12.0);
            });
        });

        ui.scope_builder(egui::UiBuilder::new().max_rect(diff), |ui| {
            egui::ScrollArea::vertical().id_salt("changes_full_diff").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;

                let Some((_, path)) = self.panes.changes.selected.clone() else {
                    ui.label(egui::RichText::new("Escolha um arquivo à esquerda para ver o diff.").color(colors.muted));

                    return;
                };

                ui.label(egui::RichText::new(self.change_title(&groups, &path)).monospace().size(13.0));
                self.changes_diff(ui, &groups);
                ui.add_space(12.0);
            });
        });
    }

    /// The diff's title: the file from its folder, and what it is compared with.
    fn change_title(&self, groups: &[ChangeGroup], path: &std::path::Path) -> String {
        let file = groups.iter().find(|g| path.starts_with(&g.root)).map_or_else(|| path.display().to_string(), |g| relative(&g.root, path));

        match &self.panes.changes.base {
            Some(base) => format!("{file} · contra {base}"),
            None => file,
        }
    }
}
