use super::*;
use crate::app::ui::setup::{SETUP_AGENTS, install_command, login_command};

const SYSTEMS: [&str; 3] = ["windows", "macos", "linux"];

/// One frame of the setup alone, on a 1200 x 800 window.
fn setup_frame(app: &mut DrawingApp, ctx: &Context, events: Vec<egui::Event>) {
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))), events, ..Default::default() };
    let mut output = ctx.run_ui(raw, |_| app.setup_ui(ctx));

    output.textures_delta.clear();
}

/// Every agent has its command on every system, a constant that is one plain line: typed into a shell it runs
/// nothing until the person's Enter.
#[test]
fn the_install_command_is_a_constant_line_per_agent_and_system() {
    assert_eq!(install_command("claude", "macos"), Some("curl -fsSL https://claude.ai/install.sh | bash"));
    assert_eq!(install_command("claude", "linux"), install_command("claude", "macos"));
    assert_eq!(install_command("claude", "windows"), Some("irm https://claude.ai/install.ps1 | iex"));
    assert_eq!(install_command("codex", "windows"), Some("npm install -g @openai/codex"));
    assert_eq!(install_command("claude; rm -rf ~", "macos"), None);
    assert_eq!(install_command("claude", "freebsd"), None);

    for (agent, ..) in SETUP_AGENTS {
        let typed = SYSTEMS.iter().map(|os| install_command(agent, os).expect("a command on each system")).chain(login_command(agent));

        for command in typed {
            assert!(!command.is_empty() && !command.chars().any(char::is_control), "{command:?} would run by itself");
        }
    }
}

/// With no agent, Nova conversa opens the setup instead of a warning; its button puts a terminal on the canvas with
/// the command waiting to be typed (not as the terminal's own command, which would run); the agent found, the setup
/// closes and the chat opens.
#[test]
fn no_agent_opens_the_setup_and_its_button_types_the_install_in_a_terminal() {
    let ctx = Context::default();
    let mut app = DrawingApp::default();

    app.chat_installed = Some((app.now, vec![]));
    assert!(!app.start_draft_chat(true), "quiet: nothing shows");
    assert!(!app.setup.open);
    assert!(!app.start_draft_chat(false));
    assert!(app.setup.open && app.setup.watch.is_some());
    setup_frame(&mut app, &ctx, vec![]);
    setup_frame(&mut app, &ctx, vec![]);
    let sheet = ctx.memory(|m| m.area_rect(egui::Id::unique(("dialog", "Configurar um agente")))).expect("the sheet is on screen");
    // "Instalar no terminal" of the first row (Claude Code): at the right of its 30 high bar, under the sheet's
    let at = Pos2::new(sheet.right() - 13.0 - 20.0, sheet.top() + 44.0 + 16.25 + 15.0);

    setup_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at), button(at, true)]);
    setup_frame(&mut app, &ctx, vec![button(at, false)]);
    let (id, spec) = app.scene.elements.last().and_then(|e| Some((e.id.clone(), e.terminal.clone()?))).expect("a terminal was created");
    let command = install_command("claude", std::env::consts::OS).unwrap();

    assert_eq!((spec.name.as_str(), spec.command.as_str()), ("Instalar Claude Code", ""), "a plain shell: nothing runs at its start");
    assert_eq!(app.setup.typing, [(id, command)]);
    assert!(!app.setup.open && app.setup.watch.is_some() && !app.chat_open, "the terminal is seen, the setup goes on watching");
    // the agent shows up
    app.chat_installed = Some((app.now, vec![Preset::new("Claude Code", "claude")]));
    setup_frame(&mut app, &ctx, vec![]);
    assert!(app.setup.watch.is_none() && app.chat_open);
    assert!(app.chats.iter().any(|chat| chat.draft && chat.agent == "claude"), "the chat is ready for the first message");
}

#[test]
fn cancelar_closes_the_setup_and_stops_watching() {
    let ctx = Context::default();
    let mut app = DrawingApp::default();

    app.chat_installed = Some((app.now, vec![]));
    app.open_setup();
    setup_frame(&mut app, &ctx, vec![]);
    setup_frame(&mut app, &ctx, vec![key_press(Key::Escape)]);
    assert!(!app.setup.open && app.setup.watch.is_none());
    assert!(app.scene.elements.is_empty());
}
