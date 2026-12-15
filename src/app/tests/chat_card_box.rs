//! What the chat screen does, done from a chat's card on the canvas (chat/node_ui.rs): Ditar writes into that card's
//! box, a picture opens big, what is attached stays in that box, and Esc, Mandar de novo and a file dropped reach it.

use super::*;
use crate::app::chat::direct::ChatRun;
use crate::transcript::{ChatItem, Transcript};
use crate::voice::VoiceEvent;

/// One frame of the canvas with its cards, as the app draws it: every shape painted.
fn canvas(app: &mut DrawingApp, ctx: &Context, raw: egui::RawInput) -> Vec<Shape> {
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))), ..raw };

    let mut output = ctx.run_ui(raw, |ui| {
        app.handle_shortcuts(ctx);
        app.dictation_tick(ctx);

        egui::CentralPanel::no_frame().show(ui, |ui| {
            let (response, _) = ui.allocate_painter(ui.available_size(), Sense::CLICK | Sense::DRAG);

            app.handle_canvas(&response, response.rect);
            app.canvas_wheel(ctx, &response, response.rect);
        });

        app.chat_zoom_ui(ctx);
        app.canvas_live_parts(ctx);
    });

    output.textures_delta.clear();
    let mut left: Vec<Shape> = output.shapes.into_iter().map(|clipped| clipped.shape).collect();
    let mut shapes = Vec::new();

    while let Some(shape) = left.pop() {
        match shape {
            Shape::Vec(inner) => left.extend(inner),
            shape => shapes.push(shape),
        }
    }

    shapes
}

fn quiet(app: &mut DrawingApp, ctx: &Context) -> Vec<Shape> {
    canvas(app, ctx, Default::default());
    canvas(app, ctx, Default::default())
}

fn send(app: &mut DrawingApp, ctx: &Context, events: Vec<egui::Event>) -> Vec<Shape> {
    canvas(app, ctx, egui::RawInput { events, ..Default::default() })
}

fn tap(app: &mut DrawingApp, ctx: &Context, at: Pos2) {
    send(app, ctx, vec![egui::Event::PointerMoved(at), button(at, true)]);
    send(app, ctx, vec![button(at, false)]);
}

fn texts(shapes: &[Shape]) -> Vec<String> {
    shapes.iter().filter_map(|shape| if let Shape::Text(text) = shape { Some(text.galley.text().to_string()) } else { None }).collect()
}

/// Two chats with their cards side by side, big enough to talk in.
fn two_cards() -> (DrawingApp, Context, [String; 2]) {
    let ctx = Context::default();
    let mut app = DrawingApp::default();
    let ids = [push_chat(&mut app, "Ana"), push_chat(&mut app, "Bia")];

    quiet(&mut app, &ctx);

    for (id, x) in ids.iter().zip([300.0, 800.0]) {
        let card = app.add_chat_node(id, Some(Pos2::new(x, 400.0))).unwrap();

        if let ElementKind::Rectangle { x: left, y: top, width, height } = &mut app.scene.elements[card].kind {
            (*left, *top, *width, *height) = (x - 200.0, 150.0, 400.0, 560.0);
        }
    }

    quiet(&mut app, &ctx);
    (app, ctx, ids)
}

/// The microphone of each card's box, left to right: 36 left of its send button.
fn mics(app: &mut DrawingApp, ctx: &Context) -> [Pos2; 2] {
    let shapes = quiet(app, ctx);

    let mut sends: Vec<Pos2> =
        shapes.iter().filter_map(|shape| if let Shape::Circle(circle) = shape { (circle.radius == 16.0).then_some(circle.center) } else { None }).collect();

    sends.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(sends.len(), 2, "a send button in each card: {sends:?}");
    [sends[0] - Vec2::new(36.0, 0.0), sends[1] - Vec2::new(36.0, 0.0)]
}

/// What is written in chat `id`'s box on its card.
fn words(ctx: &Context, id: &str) -> String {
    ctx.data(|d| d.get_temp::<String>(egui::Id::unique(("chat_card_draft", id)))).unwrap_or_default()
}

#[test]
fn dictating_on_a_card_writes_into_that_cards_box_as_it_is_heard() {
    let (mut app, ctx, [ana, bia]) = two_cards();
    let [left, right] = mics(&mut app, &ctx);

    // an engine that needs no key; no microphone is opened in a test
    (app.prefs.voice_openai, app.prefs.voice_codex) = (false, false);
    tap(&mut app, &ctx, right);
    let say = app.dictation.as_mut().expect("the card's microphone turns Ditar on").fed();

    say.send(VoiceEvent::Ready).unwrap();
    let listening = texts(&quiet(&mut app, &ctx));

    assert_eq!(listening.iter().filter(|text| text.starts_with("Ouvindo")).count(), 1, "only the box that dictates says so: {listening:?}");
    say.send(VoiceEvent::Partial("abre o".into())).unwrap();
    let shown = texts(&quiet(&mut app, &ctx));

    assert_eq!((words(&ctx, &bia).as_str(), words(&ctx, &ana).as_str(), app.chat_draft.as_str()), ("abre o", "", ""));
    assert!(shown.iter().any(|text| text == "abre o"), "live in the box: {shown:?}");
    say.send(VoiceEvent::Heard("Abre o arquivo".into())).unwrap();
    quiet(&mut app, &ctx);
    assert_eq!(words(&ctx, &bia), "Abre o arquivo");
    // the other card's microphone takes the dictation over, the words already said staying where they are
    tap(&mut app, &ctx, left);
    let say = app.dictation.as_mut().expect("still dictating, in the other box").fed();

    say.send(VoiceEvent::Heard("roda os testes".into())).unwrap();
    quiet(&mut app, &ctx);
    assert_eq!((words(&ctx, &ana).as_str(), words(&ctx, &bia).as_str()), ("roda os testes", "Abre o arquivo"));
    tap(&mut app, &ctx, left);
    assert!(app.dictation.is_none(), "and its own microphone turns it off");
}

#[test]
fn a_cards_dictation_ends_when_the_card_leaves_the_screen() {
    let (mut app, ctx, [_, bia]) = two_cards();
    let [_, right] = mics(&mut app, &ctx);

    (app.prefs.voice_openai, app.prefs.voice_codex) = (false, false);
    tap(&mut app, &ctx, right);
    let say = app.dictation.as_mut().unwrap().fed();

    say.send(VoiceEvent::Heard("abre o arquivo".into())).unwrap();
    quiet(&mut app, &ctx);
    assert!(app.dictation.is_some(), "on while its box shows");
    // the canvas goes far from the cards
    app.pan.x += 5000.0;
    quiet(&mut app, &ctx);
    quiet(&mut app, &ctx);
    assert!(app.dictation.is_none(), "no microphone on with nothing on screen saying so");
    assert_eq!(words(&ctx, &bia), "abre o arquivo", "what was said stays in its box");
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut png = Vec::new();

    image::RgbaImage::new(width, height).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    png
}

/// Where the picture `texture` was painted.
fn painted_at(shapes: &[Shape], texture: egui::TextureId) -> Rect {
    shapes.iter().find(|shape| shape.texture_id() == texture).map(|shape| shape.visual_bounding_rect()).expect("the picture on screen")
}

#[test]
fn a_picture_of_a_cards_conversation_opens_big_over_the_canvas() {
    let (mut app, ctx, [ana, bia]) = two_cards();
    let mut transcript = Transcript::new(PathBuf::new());

    transcript.items.push(ChatItem::Image { data: crate::render::base64(&png(64, 32)), media: "image/png".into(), user: false, at: 0 });
    app.transcripts.insert(ana.clone(), transcript);
    // the app's current chat is the other one: the picture is still Ana's
    app.chat_agent = Some(bia);

    for _ in 0..500 {
        quiet(&mut app, &ctx);

        if !app.chat_images.borrow().is_empty() && app.chat_images.borrow().values().all(|picture| picture.get().is_some()) {
            break;
        }

        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    let texture = app.chat_images.borrow().values().next().unwrap().get().unwrap().as_ref().unwrap().texture.id();
    let thumbnail = painted_at(&quiet(&mut app, &ctx), texture);

    tap(&mut app, &ctx, thumbnail.center());
    let shown = texts(&quiet(&mut app, &ctx));

    assert!(shown.iter().any(|text| text == "1 de 1"), "the viewer over the canvas: {shown:?}");
    // a pinch over it zooms the picture, not the canvas behind
    let zoom = app.zoom;

    send(&mut app, &ctx, vec![egui::Event::PointerMoved(Pos2::new(700.0, 450.0))]);
    send(&mut app, &ctx, vec![egui::Event::Zoom(2.0)]);
    assert!(app.chat_pics.borrow().viewer.as_ref().is_some_and(|viewer| viewer.zoom.is_some()));
    assert_eq!(app.zoom, zoom);
    send(&mut app, &ctx, vec![key_press(Key::Escape)]);
    assert!(app.chat_pics.borrow().viewer.is_none(), "Esc closes it");
}

/// A pasted picture, as Ctrl+V with no text on the clipboard sends it.
fn paste() -> egui::Event {
    egui::Event::PasteImage(std::sync::Arc::new(egui::ColorImage::new([3, 2], vec![Color32::RED; 6])))
}

#[test]
fn what_is_attached_on_a_card_stays_in_that_cards_box() {
    let (mut app, ctx, [ana, _]) = two_cards();

    ctx.memory_mut(|m| m.request_focus(crate::app::chat::node_ui::card_box_id(&ana)));
    quiet(&mut app, &ctx);
    send(&mut app, &ctx, vec![paste()]);
    let shown = texts(&quiet(&mut app, &ctx));

    assert_eq!(shown.iter().filter(|text| text.starts_with("1 imagem · ")).count(), 1, "in one box only: {shown:?}");
    assert!(!app.has_attached(), "not in the chat screen's box");
    // its thumbnail in the box opens it, and it stays open
    let texture = app.chat_pics.borrow().cards[&ana][0].pic.clone();

    for _ in 0..500 {
        if texture.get().is_some() {
            break;
        }

        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    let thumbnail = painted_at(&quiet(&mut app, &ctx), texture.get().unwrap().as_ref().unwrap().texture.id());

    tap(&mut app, &ctx, thumbnail.center());
    quiet(&mut app, &ctx);
    assert!(app.chat_pics.borrow().viewer.is_some(), "the box's picture, big");
}

#[test]
fn esc_in_a_working_cards_box_stops_the_answer() {
    let (mut app, ctx, [ana, bia]) = two_cards();

    app.chat_runs.insert(ana.clone(), ChatRun::held(app.now));
    app.chat_runs.insert(bia.clone(), ChatRun::held(app.now));
    quiet(&mut app, &ctx);
    ctx.memory_mut(|m| m.request_focus(crate::app::chat::node_ui::card_box_id(&ana)));
    quiet(&mut app, &ctx);
    send(&mut app, &ctx, vec![key_press(Key::Escape)]);
    assert!(!app.chat_runs.contains_key(&ana) && app.chat_runs.contains_key(&bia), "that card's answer only");
}

#[test]
fn mandar_de_novo_on_a_card_works_there() {
    let (mut app, ctx, [ana, _]) = two_cards();
    let mut transcript = Transcript::new(PathBuf::new());

    transcript.items.push(ChatItem::Error("Invalid API key · Please run /login".into()));
    app.transcripts.insert(ana.clone(), transcript);
    app.slash.retry.insert(ana.clone());
    quiet(&mut app, &ctx);
    let shapes = quiet(&mut app, &ctx);

    let button = shapes
        .iter()
        .find_map(|shape| match shape {
            Shape::Text(text) if text.galley.text() == "Mandar de novo" => Some(text.visual_bounding_rect()),
            _ => None,
        })
        .expect("the button under the error");

    tap(&mut app, &ctx, button.center());
    quiet(&mut app, &ctx);
    assert!(!app.slash.retry.contains(&ana), "the click was taken");
}

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Err("not read".into())
    }
}

#[test]
fn a_picture_dropped_on_a_cards_chat_goes_into_its_box() {
    let (mut app, ctx, [ana, _]) = two_cards();
    let file = std::env::temp_dir().join(format!("mago-card-drop-{}.png", std::process::id()));

    fs::write(&file, png(8, 8)).unwrap();
    let elements = app.scene.elements.len();

    send(&mut app, &ctx, vec![egui::Event::PointerMoved(Pos2::new(300.0, 350.0))]);
    canvas(&mut app, &ctx, egui::RawInput { dropped_files: vec![std::sync::Arc::new(Dropped(file.clone()))], ..Default::default() });
    quiet(&mut app, &ctx);
    assert_eq!(app.chat_pics.borrow().cards.get(&ana).map(Vec::len), Some(1));
    assert_eq!(app.scene.elements.len(), elements, "not on the canvas");
    let _ = fs::remove_file(file);
}

thread_local! {
    /// The mini chat's own window in a test: the events it gets next, and what it painted last.
    static CHILD: std::cell::RefCell<(Vec<egui::Event>, Vec<Shape>)> = Default::default();
}

/// One frame of the app with the mini chat in a window of its own (as on Windows); `events` go to that window.
fn mini_window(app: &mut DrawingApp, ctx: &Context, events: Vec<egui::Event>) -> Vec<Shape> {
    CHILD.with_borrow_mut(|child| child.0 = events);
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))), ..Default::default() };

    ctx.run_ui(raw, |_| app.mini_chat_ui(ctx)).textures_delta.clear();
    CHILD.with_borrow(|child| child.1.clone())
}

#[test]
fn a_picture_clicked_in_the_mini_chats_window_opens_in_that_window() {
    Context::set_immediate_viewport_renderer(|ctx, mut window| {
        let id = window.ids.this;
        let events = CHILD.with_borrow_mut(|child| std::mem::take(&mut child.0));
        let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(340.0, 600.0)));
        let mut raw = egui::RawInput { viewport_id: id, screen_rect, events, ..Default::default() };

        raw.viewports.insert(id, egui::ViewportInfo { parent: Some(window.ids.parent), ..Default::default() });
        let mut output = ctx.run_ui(raw, |ui| (window.viewport_ui_cb)(ui));

        output.textures_delta.clear();
        CHILD.with_borrow_mut(|child| child.1 = output.shapes.into_iter().map(|clipped| clipped.shape).collect());
    });

    let ctx = Context::default();

    ctx.set_embed_viewports(false);
    let mut app = DrawingApp::default();
    let ana = push_chat(&mut app, "Ana");
    let mut transcript = Transcript::new(PathBuf::new());

    transcript.items.push(ChatItem::Image { data: crate::render::base64(&png(64, 32)), media: "image/png".into(), user: false, at: 0 });
    app.transcripts.insert(ana.clone(), transcript);
    app.chat_agent = Some(ana);
    app.mini_set(true);

    for _ in 0..500 {
        mini_window(&mut app, &ctx, vec![]);

        if !app.chat_images.borrow().is_empty() && app.chat_images.borrow().values().all(|picture| picture.get().is_some()) {
            break;
        }

        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    let texture = app.chat_images.borrow().values().next().unwrap().get().unwrap().as_ref().unwrap().texture.id();

    mini_window(&mut app, &ctx, vec![]);
    let at = painted_at(&mini_window(&mut app, &ctx, vec![]), texture).center();

    mini_window(&mut app, &ctx, vec![egui::Event::PointerMoved(at), button(at, true)]);
    mini_window(&mut app, &ctx, vec![button(at, false)]);
    mini_window(&mut app, &ctx, vec![]);
    let shown = texts(&mini_window(&mut app, &ctx, vec![]));

    assert!(shown.iter().any(|text| text == "1 de 1"), "the viewer, in the mini chat's window: {shown:?}");
    assert!(!app.picture_over_window(), "the canvas keeps its keys");
    mini_window(&mut app, &ctx, vec![key_press(Key::Escape)]);
    assert!(app.chat_pics.borrow().viewer.is_none() && app.mini.open, "Esc closes the picture, not the mini chat");
}
