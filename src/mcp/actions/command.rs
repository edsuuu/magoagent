//! The MCP's `command`: a line of the command palette (app/ui/palette.rs), by its id.

use crate::app::ui::palette::Command;
use crate::prelude::*;

impl Command {
    /// The command's name for the MCP's `command` (mcp/app_tools.rs), each its own.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Command::DarkMode => "dark_mode",
            Command::Export => "export",
            Command::Save => "save",
            Command::SaveAs => "save_as",
            Command::Open => "open",
            Command::Undo => "undo",
            Command::Redo => "redo",
            Command::ZoomIn => "zoom_in",
            Command::ZoomOut => "zoom_out",
            Command::ZoomReset => "zoom_reset",
            Command::ZoomFit => "zoom_fit",
            Command::ZoomSelection => "zoom_selection",
            Command::SelectAll => "select_all",
            Command::Clear => "clear",
            Command::Tool(Tool::Hand) => "tool_hand",
            Command::Tool(Tool::Select) => "tool_select",
            Command::Tool(Tool::Rectangle) => "tool_rectangle",
            Command::Tool(Tool::Diamond) => "tool_diamond",
            Command::Tool(Tool::Ellipse) => "tool_ellipse",
            Command::Tool(Tool::Arrow) => "tool_arrow",
            Command::Tool(Tool::Line) => "tool_line",
            Command::Tool(Tool::Draw) => "tool_draw",
            Command::Tool(Tool::Text) => "tool_text",
            Command::Tool(Tool::Eraser) => "tool_eraser",
            // not lines of the palette: one that enters `Command::ALL` takes its own name here
            Command::Tool(
                Tool::Frame
                | Tool::Sticky
                | Tool::AutoShape
                | Tool::Laser
                | Tool::Fill
                | Tool::Lasso
                | Tool::Terminal
                | Tool::Portal
                | Tool::FileTree
                | Tool::Chat,
            ) => "tool",
            Command::Duplicate => "duplicate",
            Command::Delete => "delete",
            Command::Group => "group",
            Command::Ungroup => "ungroup",
            Command::Layer(Layer::Front) => "layer_front",
            Command::Layer(Layer::Forward) => "layer_forward",
            Command::Layer(Layer::Backward) => "layer_backward",
            Command::Layer(Layer::Back) => "layer_back",
            Command::Grid => "grid",
            Command::LockSelection => "lock_selection",
            Command::LockAll => "lock_all",
            Command::UnlockAll => "unlock_all",
            Command::ShowHints => "show_hints",
            Command::Connect => "connect",
            Command::Disconnect => "disconnect",
            Command::RemoveConnections => "remove_connections",
            Command::NewChat => "new_chat",
        }
    }

    /// It waits for the person: the system's file dialog, the palette's own search of nodes, or the field that names
    /// the new group. Asked by an agent it would hold the app, so the MCP's `command` leaves these to the tools that
    /// take the answer as an argument (save_file, open_file, connect, disconnect, canvas_group).
    pub(crate) fn asks(self) -> bool {
        matches!(self, Command::Save | Command::SaveAs | Command::Open | Command::Connect | Command::Disconnect | Command::Group)
    }
}

impl DrawingApp {
    /// The MCP's `command`: a line of the palette by its id. The ones of the selection run on `elements` (ids or names
    /// of nodes) when given, which become the selection, else on what is selected.
    pub(crate) fn act_command(&mut self, args: &Value) -> Result<String, String> {
        // a rotation or a resize keeps what it started from by the selection's order, and a line drawn point by point or
        // a text being typed goes by its place in the drawing: changing the drawing would write over another element
        if self.in_gesture() || self.multi.is_some() || self.editing.is_some() {
            return Err("A pessoa está no meio de um gesto no canvas; tente de novo.".into());
        }

        let id = args["action"].as_str().unwrap_or_default().trim();
        let cmd = Command::ALL.into_iter().find(|cmd| !cmd.asks() && cmd.id() == id).ok_or_else(|| format!("comando desconhecido: {id}"))?;

        // as the palette, which lists these only with something selected
        if cmd.group() == "Elementos" {
            let names = args["elements"].as_array().into_iter().flatten().filter_map(Value::as_str);

            let mut picked: Vec<usize> = names
                .map(|name| self.scene.elements.iter().position(|element| element.id == name.trim()).map_or_else(|| self.node_named(name), Ok))
                .collect::<Result<_, _>>()?;

            picked.sort_unstable();
            picked.dedup();

            if !picked.is_empty() {
                self.selected = picked;
            }

            if self.selected.is_empty() {
                return Err(format!("{}: nada selecionado; diga `elements` (ids ou nomes de nós).", cmd.label()));
            }
        }

        if cmd == Command::NewChat {
            return match self.start_chat(true) {
                true => Ok("Chat novo aberto, com o cartão no canvas.".into()),
                false => Err("Nenhum agente instalado: instale o claude ou o codex.".into()),
            };
        }

        self.run_command(cmd);
        Ok(format!("{}: comando enviado.", cmd.label()))
    }
}
