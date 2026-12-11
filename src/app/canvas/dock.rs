//! The enlarged window held at a side of the screen: its title dragged to the left or right edge
//! docks it as a full-height column that stays put while the canvas pans and zooms under it.
//! Values from the reference app: the width per kind, the zone it docks in, the snap to that width.

use crate::prelude::*;

/// How far in from the edge a drag docks a panel already docked there.
const DOCKED_ZONE: f32 = 110.0;
/// Around the docked column, and how close a resized width falls back to the default one.
pub(crate) const DOCK_MARGIN: f32 = 8.0;
const DOCK_SNAP: f32 = 28.0;
const DOCK_MIN: f32 = 240.0;

impl DrawingApp {
    /// The column's width for a kind: terminal and portal 520, note 400.
    pub(crate) fn dock_width(&self, element: &Element) -> f32 {
        if element.created.is_some() { 400.0 } else { 520.0 }
    }

    /// The docked column: under the top row, the height of the window, at the side (`right`).
    pub(crate) fn dock_rect(&self, right: bool, width: f32) -> Rect {
        let canvas = self.canvas_rect;
        let top = TITLE_BAR.max(TOOLBAR_BOTTOM) + DOCK_MARGIN;
        let width = width.min(canvas.width() - 2.0 * DOCK_MARGIN).max(1.0);
        let left = if right { canvas.right() - DOCK_MARGIN - width } else { canvas.left() + DOCK_MARGIN };

        Rect::from_min_max(Pos2::new(left, top), Pos2::new(left + width, canvas.bottom() - DOCK_MARGIN))
    }

    /// How far the corner buttons step in, (left, right): past a docked column on that side.
    pub(crate) fn corner_inset(&self) -> (f32, f32) {
        // the panel on the right (panes/) takes its width from the canvas's corner
        let pane = self.pane_width();

        match self.dock.filter(|_| self.terminal_elevated.is_some()) {
            Some((right, _)) => {
                let width = self.elevated_rect().width() + DOCK_MARGIN;

                if right { (0.0, width + pane) } else { (width, pane) }
            }
            None => (0.0, pane),
        }
    }

    /// Where a title let go at `x` puts the panel: docked at a side (keeping its width if it stays
    /// there), or back in the middle. The zone is as wide as the column would be, 110 to a third
    /// of the screen; 110 for the side it is already on.
    pub(crate) fn dock_side(&self, x: f32, element: &Element) -> Option<(bool, f32)> {
        let canvas = self.canvas_rect;
        let width = self.dock_width(element);

        let zone = |right: bool| match self.dock {
            Some((side, _)) if side == right => DOCKED_ZONE,
            _ => (width + 12.0).max(DOCKED_ZONE).min(canvas.width() / 3.0),
        };

        let right = if x < canvas.left() + zone(false) {
            false
        } else if x > canvas.right() - zone(true) {
            true
        } else {
            return None;
        };

        let kept = self.dock.filter(|(side, _)| *side == right).map(|(_, kept_width)| kept_width);

        Some((right, kept.unwrap_or(width)))
    }

    /// The sides of the note in focus (`frame`, under its header `head` tall): dragged, the width the person wants, kept
    /// in Prefs for the next note lifted. It used to stay 720 wide in the middle of a wide screen.
    fn note_lift_sides(&mut self, ctx: &Context, frame: Rect, head: f32, at: Option<Pos2>) {
        let room = self.note_lift_room();
        let height = (frame.height() - head).max(1.0);

        for (side, edge) in [("left", frame.left()), ("right", frame.right())] {
            let handle = Rect::from_min_size(Pos2::new(edge - 4.0, frame.top() + head), Vec2::new(8.0, height));

            let response = egui::Area::new(egui::Id::unique(("note_lift_side", side)))
                .order(egui::Order::Foreground)
                .fixed_pos(handle.min)
                .show(ctx, |ui| ui.allocate_exact_size(handle.size(), Sense::drag()).1)
                .inner
                .on_hover_cursor(CursorIcon::ResizeHorizontal);

            if let (true, Some(pointer)) = (response.dragged(), at) {
                let wanted = 2.0 * (pointer.x - room.center().x).abs();

                self.prefs.note_lift_width = Some(crate::app::terminal::note_lift_width(wanted, room.width()));
                ctx.request_repaint();
            }
        }
    }

    /// A docked width dragged to `width`: on the canvas grid, back to the kind's own within 28.
    pub(crate) fn dock_resized(&self, width: f32, element: &Element) -> f32 {
        let default = self.dock_width(element);
        let width = if (width - default).abs() < DOCK_SNAP { default } else { (width / GRID).round() * GRID };

        width.clamp(DOCK_MIN, (self.canvas_rect.width() * 0.7).max(DOCK_MIN))
    }

    /// The enlarged window's title as a handle (short of its buttons): dragged, the panel follows
    /// and docks where it is let go; a double-click puts it back. Docked, its inner edge resizes it.
    pub(crate) fn dock_grip(&mut self, ctx: &Context) {
        let Some(index) = self.elevated_index() else {
            self.dock = None;
            self.dock_drag = None;

            return;
        };

        if self.elevate_animating() {
            return;
        }

        let element = self.scene.elements[index].clone();
        let (frame, zoom) = self.terminal_frame(&element);

        // (height, left, right) of the strip
        let (head, left, right) = if let Some(portal) = &element.portal {
            (if portal.chrome_hidden { 0.0 } else { PORTAL_HEADER * zoom }, 0.0, 48.0)
        } else if element.created.is_some() {
            (NOTE_HEADER * zoom, 0.0, 0.0)
        } else {
            (TERMINAL_HEADER * zoom, 0.0, 48.0)
        };

        let grip = match self.tree_grip(ctx, &element, frame, zoom) {
            // a tree's header has its own buttons: only the bare stretch drags it
            Some(grip) => grip,
            None => Rect::from_min_max(frame.min + Vec2::new(left, 0.0), Pos2::new(frame.right() - right, frame.top() + head)),
        };

        let at = ctx.input(|input| input.pointer.interact_pos());

        if grip.is_positive() {
            let response = egui::Area::new(egui::Id::unique("dock_grip"))
                .order(egui::Order::Foreground)
                .fixed_pos(grip.min)
                .show(ctx, |ui| ui.allocate_exact_size(grip.size(), Sense::click_and_drag()).1)
                .inner;

            let response = response.on_hover_cursor(if self.dock_drag.is_some() { CursorIcon::Grabbing } else { CursorIcon::Grab });

            if response.double_clicked() {
                self.set_elevated(None);

                return;
            }

            if let (true, Some(pointer)) = (response.drag_started(), at) {
                self.dock_drag = Some((pointer - frame.min, pointer));
            } else if let (Some((grab, _)), Some(pointer)) = (self.dock_drag, at.filter(|_| response.dragged())) {
                self.dock_drag = Some((grab, pointer));
            }

            if response.drag_stopped()
                && let Some((_, pointer)) = self.dock_drag.take()
            {
                self.dock = self.dock_side(pointer.x, &element);
            }
        }

        // where it would dock, while it is dragged
        if let Some((_, pointer)) = self.dock_drag {
            if let Some((side, width)) = self.dock_side(pointer.x, &element) {
                let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("dock_zone")));

                painter.rect(self.dock_rect(side, width), 12, PRIMARY.gamma_multiply(0.12), Stroke::new(1.5, PRIMARY), egui::StrokeKind::Inside);
            }

            ctx.request_repaint();
        }

        // a note in focus in the middle: its two sides pull it wider or narrower together, and it stays in the middle
        if element.created.is_some() && self.dock.is_none() && self.dock_drag.is_none() {
            self.note_lift_sides(ctx, frame, head, at);

            return;
        }

        // docked: the inner edge sets the width
        let Some((side, _)) = self.dock.filter(|_| self.dock_drag.is_none()) else { return };
        let edge = if side { frame.left() } else { frame.right() };
        let handle = Rect::from_center_size(Pos2::new(edge, frame.center().y), Vec2::new(8.0, frame.height()));

        let response = egui::Area::new(egui::Id::unique("dock_edge"))
            .order(egui::Order::Foreground)
            .fixed_pos(handle.min)
            .show(ctx, |ui| ui.allocate_exact_size(handle.size(), Sense::drag()).1)
            .inner
            .on_hover_cursor(CursorIcon::ResizeHorizontal);

        if let (true, Some(pointer)) = (response.dragged(), at) {
            let canvas = self.canvas_rect;
            let width = if side { canvas.right() - DOCK_MARGIN - pointer.x } else { pointer.x - canvas.left() - DOCK_MARGIN };

            self.dock = Some((side, self.dock_resized(width, &element)));
        }
    }
}
