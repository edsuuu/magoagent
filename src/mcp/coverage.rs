//! Every action of the interface that is a variant of an enum, and the MCP tool that does the same. Each `match` here
//! has no `_`: a new variant does not compile until it says which tool covers it, or why none does.

use super::*;
use crate::app::hotkeys::local::{APP, AppAction};
use crate::app::hotkeys::{ACTIONS, Act, GlobalAction};
use crate::app::panes::{PANES, Pane};
use crate::app::ui::palette::Command;

/// What covers an action.
enum Cover {
    /// The tool, with the argument `key` set to `value`: one of the values the tool's schema lists.
    Value(&'static str, &'static str, &'static str),
    /// The tool as it is: what it takes is free (a path, a name).
    Tool(&'static str),
    /// No tool, on purpose: why, in a sentence.
    None(&'static str),
}

use Cover::{None as Uncovered, Tool, Value as Valued};

fn app_action(action: AppAction) -> Cover {
    match action {
        AppAction::Settings => Valued("show_screen", "screen", "settings"),
        AppAction::Palette => Valued("show_screen", "screen", "palette"),
        AppAction::ShowChat => Valued("show_screen", "screen", "chat"),
        AppAction::ShowCanvas => Valued("show_screen", "screen", "canvas"),
        AppAction::OpenTree => Valued("show_screen", "screen", "tree"),
        AppAction::NextNeedingYou => Valued("sidebar", "action", "next"),
        AppAction::Floors => Valued("show_screen", "screen", "floors"),
        AppAction::Grid => Valued("command", "action", "grid"),
        AppAction::Theme => Valued("set_setting", "name", "theme"),
        // the tools take the path the dialog would ask the person for
        AppAction::Save | AppAction::SaveAs => Tool("save_file"),
        AppAction::Open => Tool("open_file"),
        AppAction::Export => Valued("command", "action", "export"),
        AppAction::Undo => Valued("history", "action", "undo"),
        AppAction::Redo => Valued("history", "action", "redo"),
        AppAction::SelectAll => Valued("command", "action", "select_all"),
        AppAction::Duplicate => Valued("command", "action", "duplicate"),
        AppAction::ClearCanvas => Valued("command", "action", "clear"),
        AppAction::Group => Valued("canvas_group", "action", "create"),
        AppAction::Ungroup => Valued("canvas_group", "action", "ungroup"),
        AppAction::Lock => Valued("command", "action", "lock_selection"),
        AppAction::Tidy => Valued("canvas_group", "action", "tidy"),
        AppAction::EditPoints => Uncovered("It only starts a gesture of the mouse on a line's points; an agent sets `points` with update_elements."),
        AppAction::LayerForward => Valued("command", "action", "layer_forward"),
        AppAction::LayerBackward => Valued("command", "action", "layer_backward"),
        AppAction::LayerFront => Valued("command", "action", "layer_front"),
        AppAction::LayerBack => Valued("command", "action", "layer_back"),
        AppAction::ZoomIn => Valued("command", "action", "zoom_in"),
        AppAction::ZoomOut => Valued("command", "action", "zoom_out"),
        AppAction::ZoomReset => Valued("command", "action", "zoom_reset"),
        AppAction::FitAll => Valued("command", "action", "zoom_fit"),
        AppAction::FitSelection => Valued("command", "action", "zoom_selection"),
        AppAction::SendNow => Valued("chat_queue", "action", "send_now"),
    }
}

fn global_action(action: GlobalAction) -> Cover {
    match action {
        // set_setting island_page chat
        GlobalAction::OpenChat => Valued("set_setting", "name", "island_page"),
        // the agent that waits for the person, shown on the canvas instead of on the island
        GlobalAction::GoToAlert => Valued("sidebar", "action", "next"),
        // near it, not the same: the canvas centered on the terminal the agent names, where the keys take the island's
        GlobalAction::JumpToTerminal => Tool("focus_canvas"),
        GlobalAction::NextPill | GlobalAction::PreviousPill => {
            Uncovered("It moves the keyboard's mark along the island's pills; an agent names the one it wants (chat_open, focus_canvas).")
        }
        GlobalAction::MuteToggle => Valued("set_setting", "name", "island_sound"),
    }
}

fn command(command: Command) -> Cover {
    match command {
        // `Command::asks`: the ones that wait for the person have the tool that takes the answer
        Command::Save | Command::SaveAs => Tool("save_file"),
        Command::Open => Tool("open_file"),
        Command::Connect => Tool("connect"),
        Command::Disconnect => Tool("disconnect"),
        Command::Group => Valued("canvas_group", "action", "create"),
        Command::DarkMode
        | Command::Export
        | Command::Undo
        | Command::Redo
        | Command::ZoomIn
        | Command::ZoomOut
        | Command::ZoomReset
        | Command::ZoomFit
        | Command::ZoomSelection
        | Command::SelectAll
        | Command::Clear
        | Command::Tool(_)
        | Command::Duplicate
        | Command::Delete
        | Command::Ungroup
        | Command::Layer(_)
        | Command::Grid
        | Command::LockSelection
        | Command::LockAll
        | Command::UnlockAll
        | Command::ShowHints
        | Command::RemoveConnections
        | Command::NewChat => Valued("command", "action", command.id()),
    }
}

fn pane(pane: Pane) -> Cover {
    match pane {
        Pane::Changes => Valued("panel", "name", "changes"),
        Pane::QuickNote => Valued("panel", "name", "note"),
        Pane::Doubts => Valued("panel", "name", "doubts"),
        Pane::Commands => Valued("panel", "name", "commands"),
        Pane::Performance => Valued("panel", "name", "performance"),
    }
}

/// What is wrong with `cover` against the tools the server lists, if anything.
fn fault(cover: &Cover, tools: &Value) -> Option<String> {
    let find = |name: &str| tools.as_array().into_iter().flatten().find(|tool| tool["name"] == name);

    match cover {
        Cover::None(why) => why.trim().is_empty().then(|| "sem ferramenta e sem o motivo".to_string()),
        Cover::Tool(name) => find(name).is_none().then(|| format!("a ferramenta {name} não existe")),
        Cover::Value(name, key, value) => {
            let Some(tool) = find(name) else { return Some(format!("a ferramenta {name} não existe")) };
            let listed = tool["inputSchema"]["properties"][key]["enum"].as_array().is_some_and(|values| values.iter().any(|listed| listed == value));

            (!listed).then(|| format!("{name} não tem `{value}` no enum de `{key}`"))
        }
    }
}

#[test]
fn every_action_of_the_interface_has_its_tool() {
    let tools = tools();

    let apps = APP.iter().chain(ACTIONS.iter()).map(|def| match def.act {
        Act::App(action) => (format!("{action:?}"), app_action(action)),
        Act::Global(action) => (format!("{action:?}"), global_action(action)),
    });

    let commands = Command::ALL.into_iter().map(|each| (format!("{each:?}"), command(each)));
    let panes = PANES.iter().map(|(each, ..)| (format!("{each:?}"), pane(*each)));

    let faults: Vec<String> =
        apps.chain(commands).chain(panes).filter_map(|(action, cover)| fault(&cover, &tools).map(|what| format!("{action}: {what}"))).collect();

    assert!(faults.is_empty(), "ações da interface sem ferramenta MCP:\n{}", faults.join("\n"));
}

#[test]
fn a_cover_that_names_what_the_server_does_not_list_is_a_fault() {
    let tools = tools();

    assert!(fault(&Tool("nope"), &tools).is_some());
    assert!(fault(&Valued("history", "action", "nope"), &tools).is_some());
    assert!(fault(&Valued("history", "nope", "undo"), &tools).is_some());
    assert!(fault(&Uncovered(" "), &tools).is_some());
    assert!(fault(&Valued("history", "action", "undo"), &tools).is_none());
}

#[test]
fn each_panel_is_covered_by_its_own_id_and_each_command_has_its_own() {
    for (each, id, ..) in PANES {
        assert!(matches!(pane(each), Cover::Value("panel", "name", value) if value == id), "{each:?}");
    }

    let ids: std::collections::HashSet<&str> = Command::ALL.into_iter().map(Command::id).collect();

    assert_eq!(ids.len(), Command::ALL.len(), "two palette commands with the same id");
}

#[test]
fn the_command_tool_runs_a_palette_line_on_the_elements_it_names() {
    let mut app = DrawingApp::default();
    let mut scene = Scene::default();

    add_elements(&mut scene, &[json!({ "type": "rectangle", "id": "a", "x": 0, "y": 0, "width": 50, "height": 30 })]).unwrap();
    app.scene = scene;
    let grid = app.prefs.grid;

    app.act("command", &json!({ "action": "grid" })).unwrap();
    assert_eq!(app.prefs.grid, !grid);
    assert!(app.act("command", &json!({ "action": "duplicate" })).is_err(), "nothing selected");
    app.act("command", &json!({ "action": "duplicate", "elements": ["a"] })).unwrap();
    assert_eq!(app.scene.elements.len(), 2);
    app.act("command", &json!({ "action": "lock_all" })).unwrap();
    assert!(app.scene.elements.iter().all(|element| element.locked));
    // elements named twice are one; a command that is not of the selection leaves it alone
    app.act("command", &json!({ "action": "lock_selection", "elements": ["a", "a"] })).unwrap();
    app.act("command", &json!({ "action": "unlock_all" })).unwrap();
    app.selected = vec![1];
    app.act("command", &json!({ "action": "show_hints", "elements": ["a"] })).unwrap();
    assert_eq!(app.selected, [1]);
    // the ones that wait for the person (a dialog, the new group's name) are not this tool's
    assert!(app.act("command", &json!({ "action": "save_as" })).is_err());
    assert!(app.act("command", &json!({ "action": "group", "elements": ["a"] })).is_err());
    // no agent installed: no chat, and it says so
    app.chat_installed = Some((app.now, Vec::new()));
    assert!(app.act("command", &json!({ "action": "new_chat" })).is_err());
    // mid-gesture the selection is the gesture's
    app.moving = true;

    assert_eq!(
        app.act("command", &json!({ "action": "delete", "elements": ["a"] })).unwrap_err(),
        "A pessoa está no meio de um gesto no canvas; tente de novo."
    );

    assert_eq!(app.scene.elements.len(), 2);
    app.moving = false;

    // nor with a line half drawn or a text being typed, which go by their place in the drawing
    for (line, text) in [(Some(1), None), (None, Some(1))] {
        (app.multi, app.editing) = (line, text);
        assert!(app.act("command", &json!({ "action": "clear" })).is_err());
        assert_eq!(app.scene.elements.len(), 2);
    }

    (app.multi, app.editing) = (None, None);
    assert!(app.act("command", &json!({ "action": "nope" })).is_err());
    app.maestro_show("settings");
    app.maestro_show("palette");
    app.maestro_show("floors");
    assert!(app.settings_open && app.palette_open && app.floors_ui.overview);
}
