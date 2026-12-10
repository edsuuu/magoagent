//! "Configurar um agente": what the app shows in place of "no agent installed". A row per agent with its official
//! install command in full and a button that opens a terminal on the canvas with that command typed, waiting for the
//! person's Enter: the app never runs an installer by itself. Installed, the row's button types the agent's login.

use super::settings::kit::{self, K};
use crate::prelude::*;

/// The agents the setup offers: (program, name, what the person should know about its installer).
pub(crate) const SETUP_AGENTS: [(&str, &str, &str); 2] =
    [("claude", "Claude Code", "Instalador oficial da Anthropic."), ("codex", "Codex", "Pacote oficial da OpenAI; precisa do Node.js (npm).")];

/// How long a setup that started an install goes on looking for the agent (seconds).
const WATCH: f64 = 900.0;
/// How often the agents are looked up while the setup is open or watching, instead of every 10 s.
pub(crate) const SETUP_LOOK: f64 = 2.0;

/// The setup's state: the dialog on screen, since when an install is awaited (an agent found then opens the chat),
/// and the commands still to be typed, (terminal id, command), once their shells are up.
#[derive(Default)]
pub(crate) struct Setup {
    pub(crate) open: bool,
    pub(crate) watch: Option<f64>,
    pub(crate) typing: Vec<(String, &'static str)>,
}

/// The official install command of `agent` (claude, codex) on `os` (`std::env::consts::OS`). A constant per agent and
/// system: nothing from outside the code ever becomes part of what is typed.
pub(crate) fn install_command(agent: &str, os: &str) -> Option<&'static str> {
    match (agent, os) {
        ("claude", "windows") => Some("irm https://claude.ai/install.ps1 | iex"),
        ("claude", "macos" | "linux") => Some("curl -fsSL https://claude.ai/install.sh | bash"),
        ("codex", "windows" | "macos" | "linux") => Some("npm install -g @openai/codex"),
        _ => None,
    }
}

/// What signs `agent` in, typed the same way once it is installed.
pub(crate) fn login_command(agent: &str) -> Option<&'static str> {
    match agent {
        "claude" => Some("claude"),
        "codex" => Some("codex login"),
        _ => None,
    }
}

/// A test instance (`MAGOAGENT_SCENE`) with `MAGOAGENT_NO_AGENTS` finds no agent, whatever the PATH has: `1` for the
/// whole run, or the path of a file, for as long as that file exists (removing it is "the agent got installed").
pub(crate) fn no_agents() -> bool {
    let asked = std::env::var_os("MAGOAGENT_SCENE").and_then(|_| std::env::var_os("MAGOAGENT_NO_AGENTS"));

    !cfg!(test) && asked.is_some_and(|value| value == "1" || std::path::Path::new(&value).exists())
}

impl DrawingApp {
    /// The one place every "no agent installed" leads to: the setup dialog, watching for an agent to show up.
    pub(crate) fn open_setup(&mut self) {
        self.setup.open = true;

        if self.installed_agents().is_empty() {
            self.setup.watch = Some(self.now);
        }
    }

    fn setup_installed(&mut self, agent: &str) -> bool {
        self.installed_agents().iter().any(|preset| preset.command.split_whitespace().next() == Some(agent))
    }

    /// agent_setup status: each agent, installed or not, and the command that installs it here.
    pub(crate) fn setup_status(&mut self) -> String {
        let lines: Vec<String> = SETUP_AGENTS
            .iter()
            .map(|(agent, name, _)| match (self.setup_installed(agent), install_command(agent, std::env::consts::OS)) {
                (true, _) => format!("{name} ({agent}): instalado."),
                (false, Some(command)) => format!("{name} ({agent}): não instalado. Instala com `{command}`."),
                (false, None) => format!("{name} ({agent}): não instalado."),
            })
            .collect();

        lines.join("\n")
    }

    /// A terminal on the canvas, shown, with `agent`'s install command typed and NOT run: the person reads it and
    /// presses Enter. The dialog closes so the terminal is seen; the setup goes on watching for the agent.
    pub(crate) fn setup_install(&mut self, agent: &str) -> Result<String, String> {
        let (_, name, _) = SETUP_AGENTS.iter().find(|(program, ..)| *program == agent).ok_or("agent: claude ou codex.")?;
        // a WSL shell takes the Linux command, not PowerShell's
        let os = if is_wsl_shell(self.prefs.terminal.resolve(&TermLook::default()).2) { "linux" } else { std::env::consts::OS };
        let command = install_command(agent, os).ok_or("Sem instalador conhecido para este sistema.")?;

        // with no agent at all, the one that shows up opens the chat (`setup_ui`)
        if self.installed_agents().is_empty() {
            self.setup.watch = Some(self.now);
        }

        self.setup_terminal(&format!("Instalar {name}"), command);
        Ok(format!("Terminal \"Instalar {name}\" aberto no canvas com `{command}` digitado. Nada rodou: a pessoa confere o comando e aperta Enter nele."))
    }

    /// The same for the login of an installed `agent`.
    pub(crate) fn setup_login(&mut self, agent: &str) -> Result<String, String> {
        let (_, name, _) = SETUP_AGENTS.iter().find(|(program, ..)| *program == agent).ok_or("agent: claude ou codex.")?;
        let command = login_command(agent).ok_or("agent: claude ou codex.")?;

        if !self.setup_installed(agent) {
            return Err(format!("{name} não está instalado: use install antes."));
        }

        self.setup_terminal(&format!("Entrar no {name}"), command);
        Ok(format!("Terminal \"Entrar no {name}\" aberto no canvas com `{command}` digitado: a pessoa aperta Enter nele e segue o login."))
    }

    /// A plain shell named `name` in the middle of the view, selected, the canvas on it; `command` waits in
    /// `setup.typing` for its prompt.
    fn setup_terminal(&mut self, name: &str, command: &'static str) {
        let at = self.free_spot(Rect::from_center_size(self.to_world(self.canvas_rect.center()), self.new_terminal_size()));
        let mut terminal = self.new_element(ElementKind::Rectangle { x: at.min.x, y: at.min.y, width: at.width(), height: at.height() });

        terminal.style = node_style(terminal.style);
        terminal.terminal = Some(TerminalSpec { name: self.unique_terminal_name(name, None), maestro: false, ..Default::default() });
        let id = terminal.id.clone();

        self.snapshot();
        self.scene.elements.push(terminal);
        self.publish_nodes();
        self.selected = vec![self.scene.elements.len() - 1];
        self.setup.open = false;
        self.show_canvas();
        self.glide_to(at.center());
        self.setup.typing.push((id, command));
        self.toast("O comando está digitado no terminal: confira e aperte Enter para rodar.");
    }

    /// Types the waiting commands into their shells once the prompt is there (something printed, then quiet). Only
    /// the command's own characters are written: never an Enter.
    fn setup_type(&mut self, ctx: &Context) {
        if self.setup.typing.is_empty() {
            return;
        }

        let terminals = &self.terminals;
        let elements = &self.scene.elements;

        self.setup.typing.retain(|(id, command)| match terminals.get(id) {
            Some(Ok(session)) if !session.handle.busy() && !session.handle.screen_text().trim().is_empty() => {
                session.handle.write(command.as_bytes().to_vec());

                false
            }
            // its shell failed, or the terminal was removed before the prompt came
            Some(Err(_)) => false,
            _ => elements.iter().any(|element| &element.id == id),
        });

        ctx.request_repaint_after(std::time::Duration::from_millis(300));
    }

    /// The setup, every frame: the commands to type, the agent that showed up (the setup closes and the chat opens)
    /// and the dialog.
    pub(crate) fn setup_ui(&mut self, ctx: &Context) {
        self.setup_type(ctx);
        self.setup.watch = self.setup.watch.filter(|since| self.now - since < WATCH);

        if !self.setup.open && self.setup.watch.is_none() {
            return;
        }

        // looked up every `SETUP_LOOK` meanwhile (`installed_agents`)
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(SETUP_LOOK));

        if self.setup.watch.is_some() && !self.installed_agents().is_empty() {
            self.setup.open = false;
            self.setup.watch = None;
            self.toast("Agente instalado: o chat está pronto.");
            self.start_draft_chat(true);
            self.show_chat();

            return;
        }

        if !self.setup.open {
            return;
        }

        let c = self.colors();
        let k = K::new(self.dark());
        let rows: Vec<(&str, &str, &str, bool)> = SETUP_AGENTS.iter().map(|(agent, name, hint)| (*agent, *name, *hint, self.setup_installed(agent))).collect();
        let mut clicked = None;

        let (again, cancel) = dialog_ui(ctx, &c, "Configurar um agente", "Verificar", |ui| {
            for (agent, name, hint, installed) in &rows {
                let command = if *installed { login_command(agent) } else { install_command(agent, std::env::consts::OS) };

                if setup_row(ui, &k, name, hint, *installed, command) {
                    clicked = Some((*agent, *installed));
                }
            }

            dialog_note(ui, "O comando é digitado num terminal do canvas e só roda quando você apertar Enter. Depois de instalar, o chat abre sozinho.", &c);
        });

        if cancel {
            self.setup.open = false;
            self.setup.watch = None;
        }

        // looked up again right now
        if again {
            self.chat_installed = None;
        }

        if let Some((agent, installed)) = clicked {
            let done = if installed { self.setup_login(agent) } else { self.setup_install(agent) };

            if let Err(why) = done {
                self.toast(why);
            }
        }
    }
}

/// One agent of the setup: its name and whether it is installed, the button at the right, then the command in full
/// (wrapped, never cut) and the hint. True when the button was clicked.
fn setup_row(ui: &mut egui::Ui, k: &K, name: &str, hint: &str, installed: bool, command: Option<&str>) -> bool {
    let mut clicked = false;
    let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
    let title = ui.painter().layout_no_wrap(name.into(), kit::semibold(14.0), k.fg);
    let state = if installed { "Instalado" } else { "Não instalado" };

    ui.painter().text(Pos2::new(bar.left() + title.size().x + 8.0, bar.center().y), egui::Align2::LEFT_CENTER, state, FontId::proportional(12.5), k.muted_fg);
    ui.painter().galley(Pos2::new(bar.left(), bar.center().y - title.size().y / 2.0), title, k.fg);

    if command.is_some() {
        let label = if installed { "Entrar" } else { "Instalar no terminal" };

        ui.scope_builder(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
            clicked = kit::button(ui, k, label).clicked();
        });
    }

    ui.add_space(6.0);

    egui::Frame::new().fill(k.muted.gamma_multiply(if k.dark { 0.5 } else { 1.0 })).corner_radius(8).inner_margin(egui::Margin::symmetric(10, 8)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            let text = command.unwrap_or("Sem instalador conhecido para este sistema.");

            ui.add(egui::Label::new(egui::RichText::new(text).font(FontId::monospace(12.5)).color(k.fg)).wrap());
        },
    );

    ui.add_space(4.0);
    ui.add(egui::Label::new(egui::RichText::new(hint).size(12.0).color(k.muted_fg)).wrap());
    ui.add_space(14.0);
    clicked
}
