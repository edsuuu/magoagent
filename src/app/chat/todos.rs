//! The agent's plan over the work band: "Etapas 2/5" and a row for each step, a check on the ones done, Claude Code's
//! spinner on the one it is at, three dots on one it left in the middle (the agent stopped), a ring on the ones to come.
//! Short of room it shows fewer steps, then only the one it is at beside the count, then nothing: what is pinned under
//! it (the work band, the box) stays whole.

use crate::app::chat::list::{CHECK, GREEN, Look, bold, clipped, glyph};
use crate::app::chat::thinking::spinner;
use crate::prelude::*;
use crate::transcript::todos::{Todo, TodoStatus};

/// How many steps show at once, with all the room: a longer plan shows the ones around where the agent is.
const ROWS: usize = 6;
/// A row's height, and the band's around its rows (its margins and stroke).
const ROW: f32 = 20.0;
const AROUND: f32 = 16.0;
/// What the conversation keeps above the band.
const TALK: f32 = 48.0;
/// And above the title's line alone, the least the band is.
const TIGHT: f32 = 34.0;

/// How a step is marked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mark {
    Check,
    Spinner,
    /// Left in the middle: the agent stopped before it was done.
    Dots,
    Ring,
}

pub(crate) fn mark(status: TodoStatus, working: bool) -> Mark {
    match status {
        TodoStatus::Completed => Mark::Check,
        TodoStatus::InProgress if working => Mark::Spinner,
        TodoStatus::InProgress => Mark::Dots,
        TodoStatus::Pending => Mark::Ring,
    }
}

/// How many steps fit under the title in `room`, the height the band shares with the conversation (the caller's own,
/// less what else it pins): Some(0), only the title's line with the step the agent is at; None, no band at all.
// ponytail: the callers take what else they pin (the work band, the box) by its usual height, not measured: a box grown
// by many lines typed can still push past a small card; measure the box first (a frame late) if that shows.
pub(crate) fn todo_rows(room: f32) -> Option<usize> {
    let rows = ((room - TALK - AROUND - ROW) / ROW).floor().max(0.0);

    (room >= TIGHT + AROUND + ROW).then_some((rows as usize).min(ROWS))
}

/// Which of `todos` show: `rows` of them, from the one before the first not done.
pub(crate) fn shown(todos: &[Todo], rows: usize) -> std::ops::Range<usize> {
    let current = todos.iter().position(|todo| todo.status != TodoStatus::Completed).unwrap_or(todos.len());
    let start = current.saturating_sub(1).min(todos.len().saturating_sub(rows));

    start..todos.len().min(start + rows)
}

/// A step's mark at `at` and the color of its words.
fn paint_mark(p: &Painter, at: Pos2, mark: Mark, look: &Look, t: f64) -> Color32 {
    match mark {
        Mark::Check => {
            glyph(p, at, 13.0, 2.6, GREEN, CHECK);
            look.muted
        }
        Mark::Spinner => {
            spinner(p, at, 12.0, look.text, t);
            look.text
        }
        Mark::Dots => {
            for dot in [-4.0, 0.0, 4.0] {
                p.circle_filled(at + Vec2::new(dot, 0.0), 1.3, look.soft);
            }

            look.soft
        }
        Mark::Ring => {
            p.circle_stroke(at, 4.0, Stroke::new(1.2, look.muted));
            look.soft
        }
    }
}

/// The plan's band, `rows` steps of it (`todo_rows`); nothing with no plan, with no room, or once it is all done and
/// the agent stopped. True when it drew.
pub(crate) fn todo_band(ui: &mut egui::Ui, todos: &[Todo], working: bool, rows: Option<usize>, look: &Look, t: f64) -> bool {
    let done = todos.iter().filter(|todo| todo.status == TodoStatus::Completed).count();
    let Some(rows) = rows.filter(|_| !todos.is_empty() && (done < todos.len() || working)) else { return false };
    let frame = egui::Frame::new().fill(look.band).stroke(Stroke::new(1.0, look.line)).corner_radius(12).inner_margin(egui::Margin::symmetric(12, 7));

    frame.show(ui, |ui| {
        let range = shown(todos, rows);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW * (range.len() + 1) as f32), Sense::hover());
        let p = ui.painter();
        let title = bold(p, Pos2::new(rect.left(), rect.top() + 2.0), "Etapas", 13.0, look.text);

        let count = p.text(
            Pos2::new(title.right() + 8.0, title.center().y),
            egui::Align2::LEFT_CENTER,
            format!("{done}/{}", todos.len()),
            FontId::monospace(11.5),
            look.muted,
        );

        let step = |todo: &Todo, left: f32, cy: f32| {
            let color = paint_mark(p, Pos2::new(left + 7.0, cy), mark(todo.status, working), look, t);
            let words = clipped(p, todo.text.clone(), FontId::proportional(13.0), color, (rect.right() - left - 22.0).max(0.0));

            p.galley(Pos2::new(left + 22.0, cy - words.size().y / 2.0), words, color);
        };

        // no room for rows: the step the agent is at, on the title's line
        if rows == 0
            && let Some(todo) = todos.iter().find(|todo| todo.status != TodoStatus::Completed).or(todos.last())
        {
            step(todo, count.right() + 10.0, title.center().y);
        }

        for (row, todo) in todos[range].iter().enumerate() {
            step(todo, rect.left(), rect.top() + ROW * (row + 1) as f32 + ROW / 2.0);
        }
    });

    true
}
