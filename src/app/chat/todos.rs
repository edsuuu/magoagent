//! The agent's plan over the work band: "Etapas 2/5" and a row for each step, a check on the ones done, Claude Code's
//! spinner on the one it is at, three dots on one it left in the middle (the agent stopped), a ring on the ones to come.

use crate::app::chat::list::{CHECK, GREEN, Look, bold, clipped, glyph};
use crate::app::chat::thinking::spinner;
use crate::prelude::*;
use crate::transcript::todos::{Todo, TodoStatus};

/// How many steps show at once: a longer plan shows the ones around where the agent is.
const ROWS: usize = 6;

/// Which of `todos` show: `ROWS` of them, from the one before the first not done.
pub(crate) fn shown(todos: &[Todo]) -> std::ops::Range<usize> {
    let current = todos.iter().position(|todo| todo.status != TodoStatus::Completed).unwrap_or(todos.len());
    let start = current.saturating_sub(1).min(todos.len().saturating_sub(ROWS));

    start..todos.len().min(start + ROWS)
}

/// The plan's band; nothing with no plan, or once it is all done and the agent stopped. True when it drew.
pub(crate) fn todo_band(ui: &mut egui::Ui, todos: &[Todo], working: bool, look: &Look, t: f64) -> bool {
    let done = todos.iter().filter(|todo| todo.status == TodoStatus::Completed).count();

    if todos.is_empty() || (done == todos.len() && !working) {
        return false;
    }

    let frame = egui::Frame::new().fill(look.band).stroke(Stroke::new(1.0, look.line)).corner_radius(12).inner_margin(egui::Margin::symmetric(12, 7));

    frame.show(ui, |ui| {
        let range = shown(todos);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0 * (range.len() + 1) as f32), Sense::hover());
        let p = ui.painter();
        let title = bold(p, Pos2::new(rect.left(), rect.top() + 2.0), "Etapas", 13.0, look.text);

        p.text(
            Pos2::new(title.right() + 8.0, title.center().y),
            egui::Align2::LEFT_CENTER,
            format!("{done}/{}", todos.len()),
            FontId::monospace(11.5),
            look.muted,
        );

        for (row, todo) in todos[range].iter().enumerate() {
            let cy = rect.top() + 20.0 * (row + 1) as f32 + 10.0;
            let mark = Pos2::new(rect.left() + 7.0, cy);

            let color = match todo.status {
                TodoStatus::Completed => {
                    glyph(p, mark, 13.0, 2.6, GREEN, CHECK);
                    look.muted
                }
                TodoStatus::InProgress if working => {
                    spinner(p, mark, 12.0, look.text, t);
                    look.text
                }
                // left in the middle: the agent stopped before it was done
                TodoStatus::InProgress => {
                    for dot in [-4.0, 0.0, 4.0] {
                        p.circle_filled(mark + Vec2::new(dot, 0.0), 1.3, look.soft);
                    }

                    look.soft
                }
                TodoStatus::Pending => {
                    p.circle_stroke(mark, 4.0, Stroke::new(1.2, look.muted));
                    look.soft
                }
            };

            let words = clipped(p, todo.text.clone(), FontId::proportional(13.0), color, rect.width() - 22.0);

            p.galley(Pos2::new(rect.left() + 22.0, cy - words.size().y / 2.0), words, color);
        }
    });

    true
}
