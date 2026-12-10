//! Comandos in SwiftUI (app/panes/commands.rs): each terminal kept off the canvas as a row, and what its buttons do
//! (`ui.panes.command`). An open row shows the terminal's own SwiftUI view (`MagoViews.terminal`).

use crate::app::panes::commands::CommandState;
use crate::prelude::*;

#[derive(Serialize)]
pub(crate) struct CommandRow {
    id: String,
    name: String,
    /// "(só o shell)" when it runs none.
    command: String,
    folder: String,
    /// "Rodando", "Terminou"... and its dot's color.
    state: &'static str,
    color: [u8; 4],
    /// Parar sends Ctrl+C only while something runs.
    running: bool,
    open: bool,
}

impl DrawingApp {
    pub(super) fn commands_model(&self) -> Vec<CommandRow> {
        self.docked_ids()
            .into_iter()
            .filter_map(|id| {
                let spec = self.scene.elements.iter().find(|element| element.id == id)?.terminal.clone()?;
                let state = self.command_state(&id);
                let command = if spec.command.trim().is_empty() { "(só o shell)" } else { spec.command.trim() };

                Some(CommandRow {
                    name: spec.label().to_string(),
                    command: command.to_string(),
                    folder: display_folder(&spec.cwd),
                    state: state.label(),
                    color: state.color().to_srgba_unmultiplied(),
                    running: state == CommandState::Running,
                    open: self.panes.commands.open.contains(&id),
                    id,
                })
            })
            .collect()
    }

    /// A row's header (`toggle`) and its buttons (`stop`, `restart`, `canvas`), as egui's `commands_pane` does them.
    pub(super) fn native_command_act(&mut self, id: &str, action: &str) -> Result<(), String> {
        if !self.docked_ids().iter().any(|docked| docked == id) {
            return Err("Esse terminal não está mais em Comandos.".into());
        }

        match action {
            "toggle" => {
                if !self.panes.commands.open.remove(id) {
                    self.panes.commands.open.insert(id.to_string());
                }
            }
            "stop" => {
                if let Some(Ok(session)) = self.terminals.get(id) {
                    session.handle.write(vec![0x03]);
                }
            }
            "restart" => {
                self.restart_node(id.to_string());
                self.terminal_focus = None;
            }
            "canvas" => {
                self.set_docked(id, false)?;
            }
            other => return Err(format!("ação de Comandos desconhecida: {other}")),
        }

        Ok(())
    }
}
