//! The middle button's autoscroll over a conversation (chat/autoscroll.rs): a click turns it on, the conversation
//! follows the pointer's side of the mark, and a click, Esc or the wheel turn it off.

use super::*;
use crate::app::chat::autoscroll::{DEAD_ZONE, speed};
use crate::app::chat::direct::NewChat;
use crate::transcript::{ChatItem, Transcript};

const SIZE: Vec2 = Vec2::new(1000.0, 700.0);
/// A point over the messages of the chat screen.
const OVER: Pos2 = Pos2::new(600.0, 300.0);

/// A chat with a long conversation on `app`, open on the chat screen: its id.
fn long_chat_on(app: &mut DrawingApp) -> String {
    app.create_chat(&NewChat { agent: 0, cwd: "~/projeto".into(), mode: 0 }, &[Preset::new("Chefe", "claude")]);
    let id = app.chat_agent.clone().unwrap();
    let mut transcript = Transcript::new(PathBuf::new());

    transcript.items = (0..80).map(|number| ChatItem::User(format!("mensagem {number}"))).collect();
    app.transcripts.insert(id.clone(), transcript);
    app.chat_open = true;

    id
}

fn long_chat() -> (DrawingApp, String) {
    let mut app = DrawingApp::default();
    let id = long_chat_on(&mut app);

    (app, id)
}

/// The number and the height of every message painted right of `left`, the topmost first.
fn messages(shapes: Vec<egui::epaint::ClippedShape>, left: f32) -> Vec<(usize, f32)> {
    let mut shapes: Vec<egui::Shape> = shapes.into_iter().map(|clipped| clipped.shape).collect();
    let mut messages: Vec<(usize, f32)> = Vec::new();

    while let Some(shape) = shapes.pop() {
        match shape {
            egui::Shape::Vec(inner) => shapes.extend(inner),
            egui::Shape::Text(text) if text.pos.x > left => {
                if let Some(number) = text.galley.text().strip_prefix("mensagem ").and_then(|number| number.parse().ok()) {
                    messages.push((number, text.pos.y));
                }
            }
            _ => {}
        }
    }

    messages.sort_by(|a, b| a.1.total_cmp(&b.1));
    messages
}

/// One frame of the chat screen: the number and the height of every message painted, and whether another frame was
/// asked for at once.
fn screen(app: &mut DrawingApp, ctx: &Context, events: Vec<egui::Event>) -> (Vec<(usize, f32)>, bool) {
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), events, ..Default::default() };

    let mut output = ctx.run_ui(raw, |_| {
        app.screen_keys(ctx);
        app.chat_screen(ctx);
    });

    output.textures_delta.clear();
    let again = output.viewport_output.values().any(|viewport| viewport.repaint_delay.is_zero());

    // past the list of chats, which quotes the last message
    (messages(output.shapes, 340.0), again)
}

/// How far down the conversation is: higher is further down (the newest end).
fn place(app: &mut DrawingApp, ctx: &Context) -> f32 {
    let (messages, _) = screen(app, ctx, vec![]);
    let (number, y) = messages.iter().copied().find(|(_, y)| *y > 150.0).expect("a message on screen");

    // each message takes the same room
    number as f32 * 1000.0 - y
}

fn settle(app: &mut DrawingApp, ctx: &Context) {
    for _ in 0..40 {
        screen(app, ctx, vec![]);
    }
}

fn middle(at: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos: at, button: egui::PointerButton::Middle, pressed, modifiers: Modifiers::NONE }
}

/// The middle button clicked at `at`, as a hand does.
fn middle_click(app: &mut DrawingApp, ctx: &Context, at: Pos2) {
    screen(app, ctx, vec![egui::Event::PointerMoved(at), middle(at, true)]);
    screen(app, ctx, vec![middle(at, false)]);
    screen(app, ctx, vec![]);
}

/// The pointer at `at` for a while; how far the conversation moved meanwhile (negative: towards the older messages).
fn moved(app: &mut DrawingApp, ctx: &Context, at: Pos2) -> f32 {
    screen(app, ctx, vec![egui::Event::PointerMoved(at)]);
    let before = place(app, ctx);

    for _ in 0..10 {
        screen(app, ctx, vec![]);
    }

    place(app, ctx) - before
}

#[test]
fn the_speed_grows_with_the_distance_past_a_dead_zone() {
    assert_eq!(speed(0.0), 0.0);
    assert_eq!(speed(DEAD_ZONE), 0.0);
    assert_eq!(speed(-DEAD_ZONE), 0.0);
    assert!(speed(DEAD_ZONE + 20.0) > 0.0);
    assert!(speed(DEAD_ZONE + 100.0) > speed(DEAD_ZONE + 20.0) * 4.0, "faster the further it is");
    assert_eq!(speed(-200.0), -speed(200.0), "above the mark it goes up");
    assert_eq!(speed(10_000.0), speed(20_000.0), "with a top speed");
}

#[test]
fn a_middle_click_scrolls_the_conversation_to_the_side_the_pointer_is_on() {
    let ctx = Context::default();
    let (mut app, _) = long_chat();

    settle(&mut app, &ctx);
    middle_click(&mut app, &ctx, OVER);
    assert_eq!(moved(&mut app, &ctx, OVER + Vec2::new(0.0, 5.0)), 0.0, "still in the dead zone");
    assert!(!screen(&mut app, &ctx, vec![]).1, "nothing moving, no frame asked for");

    let up = moved(&mut app, &ctx, OVER - Vec2::new(0.0, 150.0));

    assert!(up < 0.0, "towards the older messages: {up}");
    assert!(screen(&mut app, &ctx, vec![]).1, "frames keep coming while it scrolls");

    let down = moved(&mut app, &ctx, OVER + Vec2::new(0.0, 150.0));

    assert!(down > 0.0, "back towards the newest: {down}");
}

#[test]
fn a_click_esc_or_the_wheel_turn_it_off() {
    let escape = egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };

    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, 1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };

    for (name, events) in [
        ("a click", vec![button(OVER, true), button(OVER, false)]),
        ("a middle click", vec![middle(OVER, true), middle(OVER, false)]),
        ("Esc", vec![escape]),
        ("the wheel", vec![wheel]),
    ] {
        let ctx = Context::default();
        let (mut app, _) = long_chat();

        settle(&mut app, &ctx);
        middle_click(&mut app, &ctx, OVER);
        assert!(moved(&mut app, &ctx, OVER - Vec2::new(0.0, 150.0)) < 0.0, "{name}: on");
        screen(&mut app, &ctx, vec![egui::Event::PointerMoved(OVER)]);

        for event in events {
            screen(&mut app, &ctx, vec![event]);
        }

        settle(&mut app, &ctx);
        assert_eq!(moved(&mut app, &ctx, OVER - Vec2::new(0.0, 150.0)), 0.0, "{name}: off");
        assert!(app.chat_open, "{name}: the chat stays");
    }
}

#[test]
fn held_and_dragged_it_scrolls_only_while_held() {
    let ctx = Context::default();
    let (mut app, _) = long_chat();

    settle(&mut app, &ctx);
    screen(&mut app, &ctx, vec![egui::Event::PointerMoved(OVER), middle(OVER, true)]);
    let away = OVER - Vec2::new(0.0, 150.0);

    assert!(moved(&mut app, &ctx, away) < 0.0, "held: scrolls");
    screen(&mut app, &ctx, vec![middle(away, false)]);
    settle(&mut app, &ctx);
    assert_eq!(moved(&mut app, &ctx, away - Vec2::new(0.0, 20.0)), 0.0, "let go: stopped");
}

#[test]
fn on_a_chats_card_the_middle_button_scrolls_it_instead_of_panning_the_canvas() {
    let ctx = Context::default();
    let mut app = DrawingApp::default();

    frame(&mut app, &ctx, vec![]);
    let id = long_chat_on(&mut app);

    app.chat_open = false;
    let card = app.chat_node(&id).unwrap();

    // big enough to show its conversation, not the picture
    if let ElementKind::Rectangle { width, height, .. } = &mut app.scene.elements[card].kind {
        (*width, *height) = (400.0, 500.0);
    }

    let middle_of_view = app.to_world(app.canvas_rect.center());
    let from = app.scene.elements[card].center();

    app.scene.elements[card].move_by(middle_of_view - from);

    // the canvas and the card over it, as `ui` stacks them
    let draw = |app: &mut DrawingApp, events: Vec<egui::Event>| {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))), events, ..Default::default() };

        let mut output = ctx.run_ui(raw, |ui| {
            app.screen_keys(&ctx);

            egui::CentralPanel::no_frame().show(ui, |ui| {
                let (response, _) = ui.allocate_painter(ui.available_size(), Sense::CLICK | Sense::DRAG);

                app.handle_canvas(&response, response.rect);
            });

            app.chat_node_overlay(&ctx);
        });

        output.textures_delta.clear();
        messages(output.shapes, 0.0)
    };

    for _ in 0..40 {
        draw(&mut app, vec![]);
    }

    let (frame_rect, zoom) = app.terminal_frame(&app.scene.elements[app.chat_node(&id).unwrap()]);
    // a little under the header: in the conversation
    let over = Pos2::new(frame_rect.center().x, frame_rect.top() + 100.0 * zoom);
    let pan = app.pan;

    let newest = draw(&mut app, vec![]).last().expect("messages on the card").0;

    draw(&mut app, vec![egui::Event::PointerMoved(over), middle(over, true)]);
    let away = over - Vec2::new(0.0, 80.0);

    draw(&mut app, vec![egui::Event::PointerMoved(away)]);

    for _ in 0..30 {
        draw(&mut app, vec![]);
    }

    assert!(draw(&mut app, vec![]).last().expect("messages on the card").0 < newest, "the card's conversation went up");
    draw(&mut app, vec![middle(away, false)]);
    assert_eq!(app.pan, pan, "the canvas stayed");

    // off the card, the middle button is still the canvas's
    let bare = Pos2::new(20.0, 500.0);

    draw(&mut app, vec![egui::Event::PointerMoved(bare)]);
    draw(&mut app, vec![middle(bare, true)]);
    draw(&mut app, vec![egui::Event::PointerMoved(bare + Vec2::new(30.0, 0.0))]);
    draw(&mut app, vec![middle(bare + Vec2::new(30.0, 0.0), false)]);
    assert_ne!(app.pan, pan, "the canvas panned");
}

#[test]
fn the_mini_chat_scrolls_too_and_the_esc_that_stops_it_keeps_the_panel() {
    let ctx = Context::default();
    let (mut app, _) = long_chat();

    // the island off: the conversation left stays in the mini chat
    app.prefs.island = false;
    app.canvas_rect = Rect::from_min_size(Pos2::ZERO, SIZE);
    app.chat_open = false;
    (app.mini.on, app.mini.open) = (true, true);

    let draw = |app: &mut DrawingApp, events: Vec<egui::Event>| {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), events, ..Default::default() };

        let mut output = ctx.run_ui(raw, |_| {
            app.screen_keys(&ctx);
            app.mini_chat_ui(&ctx);
        });

        output.textures_delta.clear();
        messages(output.shapes, 0.0)
    };

    for _ in 0..40 {
        draw(&mut app, vec![]);
    }

    let over = app.mini.rect.expect("the panel").center();
    let newest = draw(&mut app, vec![]).last().expect("messages in the panel").0;

    draw(&mut app, vec![egui::Event::PointerMoved(over), middle(over, true)]);
    draw(&mut app, vec![middle(over, false)]);
    draw(&mut app, vec![egui::Event::PointerMoved(over - Vec2::new(0.0, 100.0))]);

    for _ in 0..30 {
        draw(&mut app, vec![]);
    }

    assert!(draw(&mut app, vec![]).last().expect("messages in the panel").0 < newest, "it went up");
    draw(&mut app, vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    draw(&mut app, vec![]);
    assert!(app.mini.open, "the panel stays");
}

#[test]
fn with_nothing_to_scroll_a_middle_click_does_nothing() {
    let ctx = Context::default();
    let (mut app, id) = long_chat();

    app.transcripts.get_mut(&id).unwrap().items.truncate(2);
    settle(&mut app, &ctx);
    middle_click(&mut app, &ctx, OVER);
    assert!(ctx.layer_id_at(OVER).is_some_and(|layer| layer.order != egui::Order::Tooltip), "no sheet over the window");
}
