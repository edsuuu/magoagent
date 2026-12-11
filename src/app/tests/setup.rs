use super::*;
use crate::app::ui::setup::{SETUP_AGENTS, install_command, login_command, setup_shell};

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
    // on Windows neither command goes through a .ps1, which the PowerShell Windows ships refuses to run
    assert_eq!(install_command("codex", "windows"), Some("npm.cmd install -g @openai/codex"));
    assert_eq!(install_command("codex", "linux"), Some("npm install -g @openai/codex"));
    assert_eq!(login_command("codex", "windows"), Some("cmd /c codex login"));
    assert_eq!(login_command("codex", "macos"), Some("codex login"));
    assert_eq!(install_command("claude; rm -rf ~", "macos"), None);
    assert_eq!(install_command("claude", "freebsd"), None);

    for (agent, ..) in SETUP_AGENTS {
        let installs = SYSTEMS.iter().map(|os| install_command(agent, os).expect("a command on each system"));
        let typed = installs.chain(SYSTEMS.iter().map(|os| login_command(agent, os).expect("a login on each system")));

        for command in typed {
            assert!(!command.is_empty() && !command.chars().any(char::is_control), "{command:?} would run by itself");
        }
    }
}

/// On Windows the setup's terminal is a PowerShell whatever shell Ajustes presets (the commands are PowerShell's);
/// elsewhere, and with a PowerShell preset, the preset one.
#[test]
fn the_setups_terminal_is_a_powershell_on_windows() {
    for preferred in ["cmd.exe", "C:\\Program Files\\Git\\bin\\bash.exe", "wsl.exe", "nu"] {
        assert_eq!(setup_shell("windows", preferred), "powershell", "{preferred}");
    }

    for preferred in ["", "pwsh", "PowerShell.exe", "C:\\Program Files\\PowerShell\\7\\pwsh.exe"] {
        assert_eq!(setup_shell("windows", preferred), preferred);
    }

    assert_eq!((setup_shell("macos", "/bin/bash"), setup_shell("linux", "fish"), setup_shell("macos", "")), ("/bin/bash", "fish", ""));
}

/// With no agent, Nova conversa opens the setup instead of a warning; its button puts a terminal on the canvas with
/// the command waiting to be typed (not as the terminal's own command, which would run). The agent found with the
/// dialog closed is only told: the screen stays on the terminal the person may be typing in.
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
    // asked again, the same terminal is shown: no second one, nothing typed twice
    app.setup_install("claude").unwrap();
    assert_eq!((app.scene.elements.len(), app.setup.typing.len()), (1, 1));
    // the agent shows up
    app.chat_installed = Some((app.now, vec![Preset::new("Claude Code", "claude")]));
    setup_frame(&mut app, &ctx, vec![]);
    assert!(app.setup.watch.is_none() && !app.chat_open && app.chats.is_empty(), "told by a toast, the screen is not taken");
}

/// With the dialog still open, the agent found closes it and opens the chat; and the open dialog waits for as long as
/// it is there, while a closed one gives up after a quarter of an hour.
#[test]
fn the_open_dialog_waits_and_gives_way_to_the_chat() {
    let ctx = Context::default();
    let mut app = DrawingApp::default();

    app.chat_installed = Some((app.now, vec![]));
    app.open_setup();
    assert!(app.dialog_open(), "Esc is the dialog's, not the chat screen's");
    app.now = 5000.0;
    app.chat_installed = Some((app.now, vec![]));
    setup_frame(&mut app, &ctx, vec![]);
    assert!(app.setup.open && app.setup.watch.is_some(), "still waiting");
    app.chat_installed = Some((app.now, vec![Preset::new("Claude Code", "claude")]));
    setup_frame(&mut app, &ctx, vec![]);
    assert!(!app.setup.open && app.setup.watch.is_none() && app.chat_open);
    assert!(app.chats.iter().any(|chat| chat.draft && chat.agent == "claude"), "the chat is ready for the first message");
    // closed, the wait ends by itself
    app.setup.watch = Some(0.0);
    app.chat_installed = Some((app.now, vec![]));
    setup_frame(&mut app, &ctx, vec![]);
    assert!(app.setup.watch.is_none());
}

/// A row tells of the agent itself, not of Ajustes' quick starts: one on the computer with no quick start is said so,
/// and gets the login, not the installer.
#[test]
fn an_agent_with_no_quick_start_is_installed_all_the_same() {
    let mut app = DrawingApp::default();

    app.chat_installed = Some((app.now, vec![]));
    app.setup.found = vec!["codex"];
    let status = app.setup_status();

    assert!(status.contains("Codex (codex): instalado, mas sem início rápido") && status.contains("Claude Code (claude): não instalado"), "{status}");
    app.setup_login("codex").unwrap();
    assert_eq!(Some(app.setup.typing[0].1), login_command("codex", std::env::consts::OS));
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
