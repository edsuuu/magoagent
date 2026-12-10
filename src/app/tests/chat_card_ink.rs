//! What a chat's card shows of its conversation (chat/node_ui.rs, chat/recruit_card.rs) reads on the card's own ground,
//! the terminals' theme, whatever the app's; and the / menu of its box stays on the canvas.

use super::*;
use crate::app::chat::direct::NewChat;
use crate::app::chat::node_ui::slash_menu_spot;
use crate::transcript::{ChatItem, Step, Transcript};

/// A chat with a conversation, its card `size` in the middle of the view: its id.
fn talked(app: &mut DrawingApp, size: Vec2) -> String {
    app.create_chat(&NewChat { agent: 0, cwd: "~/projeto".into(), mode: 0 }, &[Preset::new("Codex", "codex")]);
    let id = app.chat_agent.clone().unwrap();
    let mut transcript = Transcript::new(PathBuf::new());

    transcript.items = vec![
        ChatItem::User("Revise o login.".into()),
        ChatItem::Tool(Step { id: "s1".into(), name: "Read".into(), what: "src/login.rs".into(), ended: Some(1.0), ..Default::default() }),
        ChatItem::Agent("Achei o erro.\n\n- **Causa:** a senha com acento.\n\n| Saída | Custo |\n| --- | --- |\n| Migrar | baixo |".into()),
    ];

    app.transcripts.insert(id.clone(), transcript);
    let card = app.chat_node(&id).unwrap();

    if let ElementKind::Rectangle { width, height, .. } = &mut app.scene.elements[card].kind {
        (*width, *height) = (size.x, size.y);
    }

    let (middle, from) = (app.to_world(app.canvas_rect.center()), app.scene.elements[card].center());

    app.scene.elements[card].move_by(middle - from);
    id
}

/// A few frames of the cards: every text painted in the last, with how bright its ink is (0 black, 1 white).
fn inks(app: &mut DrawingApp, ctx: &Context) -> Vec<(String, f32)> {
    let mut texts = Vec::new();

    for _ in 0..4 {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))), ..Default::default() };
        let output = ctx.run_ui(raw, |_| app.chat_node_overlay(ctx));

        texts.clear();
        let mut shapes: Vec<egui::Shape> = output.shapes.into_iter().map(|clipped| clipped.shape).collect();

        while let Some(shape) = shapes.pop() {
            match shape {
                egui::Shape::Vec(inner) => shapes.extend(inner),
                egui::Shape::Text(text) => {
                    for section in &text.galley.job.sections {
                        let color = if section.format.color == Color32::PLACEHOLDER { text.fallback_color } else { section.format.color };
                        let words = text.galley.text()[section.byte_range.start.0..section.byte_range.end.0].trim().to_string();

                        if !words.is_empty() && color.a() > 0 {
                            texts.push((words, egui::Rgba::from(color).intensity()));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    texts
}

#[test]
fn a_cards_conversation_is_drawn_in_the_ink_of_the_cards_ground_not_of_the_apps_theme() {
    let ctx = Context::default();
    let mut app = DrawingApp::default();

    frame(&mut app, &ctx, vec![]);
    // the app in the light theme, the terminals' theme the default one (dark): a dark card on a light canvas
    app.prefs.theme = Theme::Light;
    assert!(!app.dark() && app.chat_card_dark());
    let chat = talked(&mut app, Vec2::new(430.0, 580.0));
    let texts = inks(&mut app, &ctx);

    for word in ["Read", "Achei o erro.", "Migrar", "Revise o login."] {
        assert!(texts.iter().any(|(text, _)| text.contains(word)), "{word}: {texts:?}");
    }

    assert!(texts.iter().all(|(_, bright)| *bright > 0.15), "no dark ink on the dark card: {texts:?}");
    // a recruit's card too: its task and its answer are written straight on the card
    let index = app.chats.iter().position(|c| c.id == chat).unwrap();

    app.chats[index].recruit = true;
    let texts = inks(&mut app, &ctx);

    assert!(texts.iter().any(|(text, _)| text.contains("Revise o login.")) && texts.iter().any(|(text, _)| text.contains("Achei o erro.")), "{texts:?}");
    assert!(texts.iter().all(|(_, bright)| *bright > 0.15), "no dark ink on the dark card: {texts:?}");
    // the terminals in the system's theme: the card is light in the light app, and so is what it shows
    app.prefs.terminal.theme = "system".into();
    assert!(!app.chat_card_dark());
    let texts = inks(&mut app, &ctx);

    assert!(texts.iter().any(|(text, bright)| text.contains("Achei o erro.") && *bright < 0.15), "dark ink on the light card: {texts:?}");
    app.prefs.theme = Theme::Dark;
    assert!(app.chat_card_dark());
}

#[test]
fn the_slash_menu_of_a_cards_box_stays_on_the_canvas() {
    let canvas = Rect::from_min_max(Pos2::new(260.0, 0.0), Pos2::new(1440.0, 900.0));
    // the box whole on the canvas: over it, as wide as it
    let shown = Rect::from_min_size(Pos2::new(310.0, 530.0), Vec2::new(396.0, 90.0));

    assert_eq!(slash_menu_spot(shown, canvas), (Pos2::new(310.0, 524.0), 396.0));
    // zoomed out: never narrower than its rows read at
    assert_eq!(slash_menu_spot(Rect::from_min_size(Pos2::new(310.0, 380.0), Vec2::new(238.0, 54.0)), canvas).1, 260.0);
    // zoomed in, the box's left under the sidebar: the menu starts at the canvas's edge
    let (at, width) = slash_menu_spot(Rect::from_min_size(Pos2::new(222.0, 505.0), Vec2::new(594.0, 135.0)), canvas);

    assert_eq!((at.x, width), (260.0, 594.0));
    // its right past the canvas's: pulled back in
    let (at, width) = slash_menu_spot(Rect::from_min_size(Pos2::new(1300.0, 505.0), Vec2::new(400.0, 90.0)), canvas);

    assert_eq!((at.x + width, width), (1440.0, 400.0));
    // wider than the canvas: the canvas's width
    assert_eq!(slash_menu_spot(Rect::from_min_size(Pos2::new(100.0, 505.0), Vec2::new(2000.0, 90.0)), canvas), (Pos2::new(260.0, 499.0), 1180.0));
}
