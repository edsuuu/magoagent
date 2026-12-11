//! "Configurar um agente": what the app shows in place of "no agent installed". A row per agent with its official
//! install command in full and a button that opens a terminal on the canvas with that command typed, waiting for the
//! person's Enter: the app never runs an installer by itself. Installed, the row's button types the agent's login.

use crate::prelude::*;

use super::settings::kit::{self, K};

/// The agents the setup offers: (program, name, what the person should know about its installer).
pub(crate) const SETUP_AGENTS: [(&str, &str, &str); 2] =
    [("claude", "Claude Code", "Instalador oficial da Anthropic."), ("codex", "Codex", "Pacote oficial da OpenAI; precisa do Node.js (npm).")];

/// How long a setup that started an install goes on looking for the agent with its dialog closed (seconds).
const WATCH: f64 = 900.0;
/// How often the agents are looked up while the setup is open or watching, instead of every 10 s.
pub(crate) const SETUP_LOOK: f64 = 2.0;

/// The setup's state.
#[derive(Default)]
pub(crate) struct Setup {
    pub(crate) open: bool,
    /// Since when an agent is awaited: found, the open dialog gives way to the chat; closed, a toast says so.
    pub(crate) watch: Option<f64>,
    /// The agents found on this computer at the last look (`installed_agents`), with a quick start or not.
    pub(crate) found: Vec<&'static str>,
    /// The commands still to be typed, (terminal id, command), once their shells are up.
    pub(crate) typing: Vec<(String, &'static str)>,
    /// The terminals the setup made, (terminal id, command): asked again, the same one is shown.
    pub(crate) made: Vec<(String, &'static str)>,
    /// A terminal being brought whole into view, and since when (`setup_frame`).
    pub(crate) frame: Option<(String, f64)>,
}

/// The official install command of `agent` (claude, codex) on `os` (`std::env::consts::OS`): what the dialog shows,
/// what agent_setup tells and what is typed. A constant per agent and system: nothing from outside the code ever
/// becomes part of what is typed.
pub(crate) fn install_command(agent: &str, os: &str) -> Option<&'static str> {
    match (agent, os) {
        ("claude", "windows") => Some("irm https://claude.ai/install.ps1 | iex"),
        ("claude", "macos" | "linux") => Some("curl -fsSL https://claude.ai/install.sh | bash"),
        // `npm` alone is npm.ps1 in a PowerShell, which Windows PowerShell refuses to run out of the box
        ("codex", "windows") => Some("npm.cmd install -g @openai/codex"),
        ("codex", "macos" | "linux") => Some("npm install -g @openai/codex"),
        _ => None,
    }
}

/// What signs `agent` in on `os`, typed the same way once it is installed.
pub(crate) fn login_command(agent: &str, os: &str) -> Option<&'static str> {
    match (agent, os) {
        ("claude", _) => Some("claude"),
        // through cmd: npm's codex.ps1 is refused as npm.ps1 is, and cmd finds a codex.cmd or a codex.exe alike
        ("codex", "windows") => Some("cmd /c codex login"),
        ("codex", _) => Some("codex login"),
        _ => None,
    }
}

/// The shell of the setup's terminal where `preferred` is the one Ajustes presets (empty: the system's): on Windows
/// always a PowerShell, the only shell its commands are written for (cmd, Git Bash and WSL have no `irm | iex`).
pub(crate) fn setup_shell<'a>(os: &str, preferred: &'a str) -> &'a str {
    let program = preferred.trim().rsplit(['/', '\\']).next().unwrap_or_default().to_lowercase();
    let powershell = matches!(program.trim_end_matches(".exe"), "" | "pwsh" | "powershell");

    if os == "windows" && !powershell { "powershell" } else { preferred }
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

    /// Whether `agent` is on this computer (the last look's word), and whether a quick start of Ajustes runs it.
    fn setup_found(&mut self, agent: &'static str) -> (bool, bool) {
        let preset = self.installed_agents().iter().any(|preset| preset.command.split_whitespace().next() == Some(agent));

        (self.setup.found.contains(&agent), preset)
    }

    /// agent_setup status: each agent, installed or not, and the command that installs it here.
    pub(crate) fn setup_status(&mut self) -> String {
        let lines: Vec<String> = SETUP_AGENTS
            .iter()
            .map(|(agent, name, _)| match (self.setup_found(agent), install_command(agent, std::env::consts::OS)) {
                ((true, true), _) => format!("{name} ({agent}): instalado."),
                ((true, false), _) => format!("{name} ({agent}): instalado, mas sem início rápido em Ajustes › Agentes (os chats não o oferecem)."),
                (_, Some(command)) => format!("{name} ({agent}): não instalado. Instala com `{command}`."),
                (_, None) => format!("{name} ({agent}): não instalado."),
            })
            .collect();

        lines.join("\n")
    }

    /// A terminal on the canvas, shown, with `agent`'s install command typed and NOT run: the person reads it and
    /// presses Enter. The dialog closes so the terminal is seen; the setup goes on watching for the agent.
    pub(crate) fn setup_install(&mut self, agent: &str) -> Result<String, String> {
        let (_, name, _) = SETUP_AGENTS.iter().find(|(program, ..)| *program == agent).ok_or("agent: claude ou codex.")?;
        let command = install_command(agent, std::env::consts::OS).ok_or("Sem instalador conhecido para este sistema.")?;

        // with no agent at all, the one that shows up is told (`setup_ui`)
        if self.installed_agents().is_empty() {
            self.setup.watch = Some(self.now);
        }

        self.setup_terminal(&format!("Instalar {name}"), command);
        Ok(format!("Terminal \"Instalar {name}\" no canvas com `{command}` digitado. Nada rodou: a pessoa confere o comando e aperta Enter nele."))
    }

    /// The same for the login of an installed `agent`.
    pub(crate) fn setup_login(&mut self, agent: &str) -> Result<String, String> {
        let (agent, name, _) = *SETUP_AGENTS.iter().find(|(program, ..)| *program == agent).ok_or("agent: claude ou codex.")?;
        let command = login_command(agent, std::env::consts::OS).ok_or("agent: claude ou codex.")?;

        if !self.setup_found(agent).0 {
            return Err(format!("{name} não está instalado: use install antes."));
        }

        self.setup_terminal(&format!("Entrar no {name}"), command);
        Ok(format!("Terminal \"Entrar no {name}\" no canvas com `{command}` digitado: a pessoa aperta Enter nele e segue o login."))
    }

    /// A plain shell named `name` in the middle of the view, selected, the canvas on it; `command` waits in
    /// `setup.typing` for its prompt. The terminal the setup already made for `command` is shown instead of a second
    /// one (nothing is typed again).
    // ponytail: remembered while the app runs; after a restart the old terminal is a bare shell and a new one is made
    fn setup_terminal(&mut self, name: &str, command: &'static str) {
        let terminals = |app: &Self, id: &str| app.scene.elements.iter().position(|element| element.id == id && element.terminal.is_some());

        // one the person removed since is not there to show
        let made = self.setup.made.iter().filter(|(_, typed)| *typed == command).find_map(|(id, _)| Some((id.clone(), terminals(self, id)?)));

        let (id, index) = made.clone().unwrap_or_else(|| {
            let at = self.free_spot(Rect::from_center_size(self.to_world(self.canvas_rect.center()), self.new_terminal_size()));
            let mut terminal = self.new_element(ElementKind::Rectangle { x: at.min.x, y: at.min.y, width: at.width(), height: at.height() });
            let preferred = self.prefs.terminal.resolve(&TermLook::default()).2.to_string();
            let shell = setup_shell(std::env::consts::OS, &preferred);
            // its own shell only where the preset one would not take the command
            let look = TermLook { shell: if shell == preferred { String::new() } else { shell.to_string() }, ..Default::default() };

            terminal.style = node_style(terminal.style);
            terminal.terminal = Some(TerminalSpec { name: self.unique_terminal_name(name, None), maestro: false, look, ..Default::default() });
            let id = terminal.id.clone();

            self.snapshot();
            self.scene.elements.push(terminal);
            self.publish_nodes();
            self.setup.typing.push((id.clone(), command));
            self.setup.made.push((id.clone(), command));

            (id, self.scene.elements.len() - 1)
        });

        self.selected = vec![index];
        self.setup.open = false;
        self.show_canvas();
        // the whole terminal in view, so the command is read to its end
        self.setup.frame = Some((id, self.now));

        self.toast(if made.is_some() {
            "O terminal desse comando já está aberto: confira e aperte Enter nele para rodar."
        } else {
            "O comando está digitado no terminal: confira e aperte Enter para rodar."
        });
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

    /// The view on the setup's terminal, all of it (zoomed out when the window is smaller than it), kept there for
    /// `FRAMING` seconds: the canvas takes its place on screen little by little (the sidebar slides in after the chat).
    fn setup_frame(&mut self, ctx: &Context) {
        const FRAMING: f64 = 0.6;
        let Some((id, since)) = self.setup.frame.clone() else { return };

        if let Some(bounds) = self.scene.elements.iter().find(|element| element.id == id).map(element_bounds) {
            self.fit_view(bounds, None);
        }

        if self.now - since < FRAMING {
            ctx.request_repaint();
        } else {
            self.setup.frame = None;
        }
    }

    /// The setup, every frame: the commands to type, the agent that showed up and the dialog.
    pub(crate) fn setup_ui(&mut self, ctx: &Context) {
        self.setup_type(ctx);
        self.setup_frame(ctx);
        // the dialog on screen waits for as long as it is there
        self.setup.watch = self.setup.watch.filter(|since| self.setup.open || self.now - since < WATCH);

        if !self.setup.open && self.setup.watch.is_none() {
            return;
        }

        // looked up every `SETUP_LOOK` meanwhile (`installed_agents`)
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(SETUP_LOOK));

        if self.setup.watch.is_some() && !self.installed_agents().is_empty() {
            self.setup.watch = None;

            // the dialog gives way to the chat; closed, the person is somewhere else (maybe typing in the installer's
            // terminal): the screen and the keyboard stay where they are
            if self.setup.open {
                self.setup.open = false;
                self.toast("Agente instalado: o chat está pronto.");
                self.start_draft_chat(true);
                self.show_chat();
            } else {
                self.toast("Agente instalado: abra uma conversa quando quiser.");
            }

            return;
        }

        if !self.setup.open {
            return;
        }

        let c = self.colors();
        let k = K::new(self.dark());

        let rows: Vec<(&str, &str, &str, (bool, bool))> =
            SETUP_AGENTS.iter().map(|(agent, name, hint)| (*agent, *name, *hint, self.setup_found(agent))).collect();

        let mut clicked = None;

        let (again, cancel) = dialog_ui(ctx, &c, "Configurar um agente", "Verificar", |ui| {
            for (agent, name, hint, (found, preset)) in &rows {
                let command = if *found { login_command(agent, std::env::consts::OS) } else { install_command(agent, std::env::consts::OS) };

                let state = match (found, preset) {
                    (true, true) => "Instalado",
                    (true, false) => "Instalado, sem início rápido em Ajustes › Agentes",
                    _ => "Não instalado",
                };

                if setup_row(ui, &k, name, hint, state, if *found { "Entrar" } else { "Instalar no terminal" }, command) {
                    clicked = Some((*agent, *found));
                }
            }

            let note = "O comando é digitado num terminal do canvas e só roda quando você apertar Enter. Se o agente não aparecer aqui depois de instalar, reabra o app.";

            dialog_note(ui, note, &c);
        });

        if cancel {
            self.setup.open = false;
            self.setup.watch = None;
        }

        // looked up again right now
        if again {
            self.chat_installed = None;
        }

        if let Some((agent, found)) = clicked {
            let done = if found { self.setup_login(agent) } else { self.setup_install(agent) };

            if let Err(why) = done {
                self.toast(why);
            }
        }
    }
}

/// One agent of the setup: its name and whether it is installed, the button at the right, then the command in full
/// (wrapped, never cut) and the hint. True when the button was clicked.
fn setup_row(ui: &mut egui::Ui, k: &K, name: &str, hint: &str, state: &str, label: &str, command: Option<&str>) -> bool {
    let mut clicked = false;
    let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
    let title = ui.painter().layout_no_wrap(name.into(), kit::semibold(14.0), k.fg);

    ui.painter().text(Pos2::new(bar.left() + title.size().x + 8.0, bar.center().y), egui::Align2::LEFT_CENTER, state, FontId::proportional(12.5), k.muted_fg);
    ui.painter().galley(Pos2::new(bar.left(), bar.center().y - title.size().y / 2.0), title, k.fg);

    if command.is_some() {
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
