//! The middle button's autoscroll over a conversation (the chat screen, the mini chat, a card on the canvas), as
//! browsers do it: a click leaves a mark and the conversation scrolls towards the pointer's side of it, faster the
//! further; any click, Esc or the wheel turn it off. Held and dragged, it lasts while held. `follow_scroll` (follow.rs)
//! drives it; the SwiftUI chat has its own (macos/MagoUI/Sources/MagoUI/Chat/Autoscroll.swift), with the same numbers.

use crate::prelude::*;

/// How far from the mark, up or down, nothing moves.
pub(crate) const DEAD_ZONE: f32 = 12.0;
const TOP_SPEED: f32 = 6000.0;

/// Points a second with the pointer `distance` points below the mark (above it, negative).
pub(crate) fn speed(distance: f32) -> f32 {
    let past = (distance.abs() - DEAD_ZONE).max(0.0);

    (past * (6.0 + past * 0.04)).min(TOP_SPEED).copysign(distance)
}

/// The one autoscroll on.
#[derive(Clone, Copy)]
struct Autoscroll {
    /// The scroll it moves.
    view: egui::Id,
    /// Where the click was, on the screen.
    origin: Pos2,
    /// The pointer left the dead zone with the button still down: letting go turns it off.
    dragged: bool,
    /// The window and its frame that last drew the view: a view gone from the screen takes it with it.
    viewport: egui::ViewportId,
    frame: u64,
}

fn key() -> egui::Id {
    egui::Id::unique("chat_autoscroll")
}

/// A click, Esc, the wheel or the window losing the keys turn it off, and that Esc goes no further. Called before a
/// frame's keys are read.
pub(crate) fn stop_autoscroll(ctx: &Context) {
    let Some(on) = ctx.data(|d| d.get_temp::<Autoscroll>(key())) else { return };
    let gone = ctx.cumulative_frame_nr_for(on.viewport) > on.frame + 1;
    let escape = !gone && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));

    let other = ctx.input(|input| {
        input
            .events
            .iter()
            .any(|event| matches!(event, egui::Event::PointerButton { pressed: true, .. } | egui::Event::MouseWheel { .. } | egui::Event::WindowFocused(false)))
    });

    if gone || escape || other {
        ctx.data_mut(|d| d.remove::<Autoscroll>(key()));
    }
}

/// While `view`'s autoscroll is on: its mark, and how far to scroll it this frame, in its own points.
pub(crate) fn autoscroll_step(ui: &egui::Ui, view: egui::Id) -> f32 {
    let ctx = ui.ctx();
    let Some(mut on) = ctx.data(|d| d.get_temp::<Autoscroll>(key())).filter(|on| on.view == view) else { return 0.0 };
    let (pointer, held, seconds) = ctx.input(|input| (input.pointer.latest_pos(), input.pointer.middle_down(), input.stable_dt.min(0.1)));
    let distance = pointer.map_or(0.0, |pointer| pointer.y - on.origin.y);

    on.dragged |= held && distance.abs() > DEAD_ZONE;

    if on.dragged && !held {
        ctx.data_mut(|d| d.remove::<Autoscroll>(key()));

        return 0.0;
    }

    on.frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(key(), on));
    mark(ctx, on.origin, distance, ui.visuals());

    // a card on the canvas is drawn at the canvas's zoom: the speed is the screen's
    let zoom = ctx.layer_transform_to_global(ui.layer_id()).map_or(1.0, |transform| transform.scaling);

    speed(distance) * seconds / zoom
}

/// A middle click over `view`'s conversation (`rect`) turns it on.
pub(crate) fn autoscroll_start(ui: &egui::Ui, view: egui::Id, rect: Rect) {
    let (pressed, at) = ui.input(|input| (input.pointer.button_pressed(egui::PointerButton::Middle), input.pointer.interact_pos()));
    let Some(origin) = at.filter(|_| pressed && ui.rect_contains_pointer(rect)) else { return };
    let ctx = ui.ctx();
    let on = Autoscroll { view, origin, dragged: false, viewport: ctx.viewport_id(), frame: ctx.cumulative_frame_nr() };

    ctx.data_mut(|d| d.insert_temp(key(), on));
    // the mark shows on the next frame
    ctx.request_repaint();
}

/// The mark where the click was, on a clear sheet over the window: the click that turns it off reaches nothing else.
fn mark(ctx: &Context, origin: Pos2, distance: f32, visuals: &egui::Visuals) {
    let screen = ctx.content_rect();

    egui::Area::new(egui::Id::unique("chat_autoscroll_sheet")).order(egui::Order::Tooltip).fixed_pos(screen.min).fade_in(false).show(ctx, |ui| {
        ui.allocate_rect(screen, Sense::click_and_drag());

        let painter = ui.painter();
        let ink = visuals.strong_text_color();

        painter.circle(origin, DEAD_ZONE + 2.0, visuals.window_fill(), Stroke::new(1.0, visuals.weak_text_color()));
        painter.circle_filled(origin, 2.0, ink);

        for way in [-1.0f32, 1.0] {
            let point = |x: f32, y: f32| origin + Vec2::new(x, y * way);

            painter.add(egui::Shape::convex_polygon(vec![point(0.0, 11.0), point(-4.0, 6.0), point(4.0, 6.0)], ink, Stroke::NONE));
        }
    });

    ctx.set_cursor_icon(match distance {
        up if up < -DEAD_ZONE => CursorIcon::ResizeNorth,
        down if down > DEAD_ZONE => CursorIcon::ResizeSouth,
        _ => CursorIcon::ResizeVertical,
    });
}
