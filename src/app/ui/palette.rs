//! Command palette.

use crate::app::hotkeys::local::AppAction;
use crate::app::ui::links::LinkAction;
use crate::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Command {
    DarkMode,
    Export,
    Save,
    SaveAs,
    Open,
    Undo,
    Redo,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ZoomFit,
    ZoomSelection,
    SelectAll,
    Clear,
    Tool(Tool),
    Duplicate,
    Delete,
    Group,
    Ungroup,
    Layer(Layer),
    Grid,
    LockSelection,
    LockAll,
    UnlockAll,
    ShowHints,
    Connect,
    Disconnect,
    RemoveConnections,
    /// A new chat, with its card on the canvas (chat/node.rs).
    NewChat,
}

/// What a palette line runs: a command, or the node picked in a connect / disconnect search.
#[derive(Clone, Debug)]
pub(crate) enum Run {
    Command(Command),
    Node(String),
}

/// One line of the palette.
pub(crate) struct Row {
    pub(crate) group: &'static str,
    pub(crate) icon: Icon,
    pub(crate) label: String,
    pub(crate) keys: String,
    pub(crate) run: Run,
}

impl Command {
    pub(crate) const ALL: [Command; 41] = [
        Command::NewChat,
        Command::LockAll,
        Command::UnlockAll,
        Command::LockSelection,
        Command::Grid,
        Command::ShowHints,
        Command::DarkMode,
        Command::Export,
        Command::Save,
        Command::SaveAs,
        Command::Open,
        Command::Undo,
        Command::Redo,
        Command::ZoomIn,
        Command::ZoomOut,
        Command::ZoomReset,
        Command::ZoomFit,
        Command::SelectAll,
        Command::Clear,
        Command::Tool(Tool::Hand),
        Command::Tool(Tool::Select),
        Command::Tool(Tool::Rectangle),
        Command::Tool(Tool::Diamond),
        Command::Tool(Tool::Ellipse),
        Command::Tool(Tool::Arrow),
        Command::Tool(Tool::Line),
        Command::Tool(Tool::Draw),
        Command::Tool(Tool::Text),
        Command::Tool(Tool::Eraser),
        Command::ZoomSelection,
        Command::Duplicate,
        Command::Delete,
        Command::Group,
        Command::Ungroup,
        Command::Connect,
        Command::Disconnect,
        Command::RemoveConnections,
        Command::Layer(Layer::Front),
        Command::Layer(Layer::Forward),
        Command::Layer(Layer::Backward),
        Command::Layer(Layer::Back),
    ];

    pub(crate) fn group(self) -> &'static str {
        match self {
            Command::DarkMode | Command::NewChat => "App",
            Command::Export | Command::Save | Command::SaveAs | Command::Open => "Exportar",
            Command::Tool(_) => "Ferramentas",
            Command::ZoomSelection
            | Command::Duplicate
            | Command::Delete
            | Command::Group
            | Command::Ungroup
            | Command::LockSelection
            | Command::Connect
            | Command::Disconnect
            | Command::RemoveConnections
            | Command::Layer(_) => "Elementos",
            _ => "Editor",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Command::DarkMode => "Modo escuro",
            Command::NewChat => "Novo chat",
            Command::Export => "Exportar imagem...",
            Command::Save => "Salvar no computador",
            Command::SaveAs => "Salvar como...",
            Command::Open => "Abrir",
            Command::Undo => "Desfazer",
            Command::Redo => "Refazer",
            Command::ZoomIn => "Aumentar zoom",
            Command::ZoomOut => "Diminuir zoom",
            Command::ZoomReset => "Redefinir zoom",
            Command::ZoomFit => "Ampliar para encaixar todos os elementos",
            Command::ZoomSelection => "Zoom para caber na tela",
            Command::SelectAll => "Selecionar tudo",
            Command::Clear => "Limpar a tela",
            Command::Tool(tool) => tool.label(),
            Command::Duplicate => "Duplicar",
            Command::Delete => "Apagar",
            Command::Group => "Agrupar seleção",
            Command::Ungroup => "Desagrupar seleção",
            Command::Layer(Layer::Front) => "Trazer para o primeiro plano",
            Command::Layer(Layer::Forward) => "Trazer para a frente",
            Command::Layer(Layer::Backward) => "Enviar para trás",
            Command::Layer(Layer::Back) => "Enviar para o fundo",
            Command::Grid => "Alinhar à grade",
            Command::LockSelection => "Bloquear / desbloquear seleção",
            Command::LockAll => "Bloquear tudo",
            Command::UnlockAll => "Desbloquear tudo",
            Command::ShowHints => "Mostrar dicas",
            Command::Connect => "Conectar a…",
            Command::Disconnect => "Desconectar…",
            Command::RemoveConnections => "Remover todas as conexões",
        }
    }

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
            // the palette lists no other tool; one that enters `ALL` takes its own name here
            Command::Tool(_) => "tool",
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

    /// It waits for the person: the system's file dialog, or the palette's own search of nodes. Asked by an agent it
    /// would hold the app, so the MCP's `command` leaves these to the tools that take the answer as an argument
    /// (save_file, open_file, connect, disconnect).
    pub(crate) fn asks(self) -> bool {
        matches!(self, Command::Save | Command::SaveAs | Command::Open | Command::Connect | Command::Disconnect)
    }

    /// The shortcut of the command, whose keys Ajustes › Atalhos sets.
    pub(crate) fn shortcut(self) -> Option<AppAction> {
        Some(match self {
            Command::DarkMode => AppAction::Theme,
            Command::Export => AppAction::Export,
            Command::Save => AppAction::Save,
            Command::SaveAs => AppAction::SaveAs,
            Command::Open => AppAction::Open,
            Command::Undo => AppAction::Undo,
            Command::Redo => AppAction::Redo,
            Command::ZoomIn => AppAction::ZoomIn,
            Command::ZoomOut => AppAction::ZoomOut,
            Command::ZoomReset => AppAction::ZoomReset,
            Command::ZoomFit => AppAction::FitAll,
            Command::ZoomSelection => AppAction::FitSelection,
            Command::SelectAll => AppAction::SelectAll,
            Command::Clear => AppAction::ClearCanvas,
            Command::Duplicate => AppAction::Duplicate,
            Command::Group => AppAction::Group,
            Command::Ungroup => AppAction::Ungroup,
            Command::Layer(Layer::Front) => AppAction::LayerFront,
            Command::Layer(Layer::Forward) => AppAction::LayerForward,
            Command::Layer(Layer::Backward) => AppAction::LayerBackward,
            Command::Layer(Layer::Back) => AppAction::LayerBack,
            Command::Grid => AppAction::Grid,
            Command::LockSelection => AppAction::Lock,
            _ => return None,
        })
    }

    /// The keys that never change: a tool's letter and Delete.
    pub(crate) fn fixed_keys(self) -> &'static str {
        match self {
            Command::Tool(tool) => tool.badge(),
            Command::Delete => "Delete",
            _ => "",
        }
    }

    pub(crate) fn icon(self) -> Icon {
        match self {
            Command::DarkMode => Icon::Moon,
            Command::Export => Icon::Export,
            Command::Save | Command::SaveAs => Icon::Download,
            Command::Open => Icon::Open,
            Command::Undo => Icon::Undo,
            Command::Redo => Icon::Redo,
            Command::ZoomIn => Icon::Plus,
            Command::ZoomOut => Icon::Minus,
            Command::ZoomReset | Command::ZoomFit | Command::ZoomSelection => Icon::Search,
            Command::SelectAll => Icon::Tool(Tool::Select),
            Command::Clear | Command::Delete => Icon::Trash,
            Command::Tool(tool) => Icon::Tool(tool),
            Command::Duplicate => Icon::Duplicate,
            Command::Group => Icon::Group,
            Command::Ungroup => Icon::Ungroup,
            Command::Layer(Layer::Front) => Icon::ToFront,
            Command::Layer(Layer::Forward) => Icon::Forward,
            Command::Layer(Layer::Backward) => Icon::Backward,
            Command::Layer(Layer::Back) => Icon::ToBack,
            Command::Grid => Icon::Grid,
            Command::LockSelection | Command::LockAll => Icon::Lock(true),
            Command::UnlockAll => Icon::Lock(false),
            Command::ShowHints => Icon::Check,
            Command::Connect | Command::Disconnect => Icon::Connect,
            Command::RemoveConnections => Icon::Trash,
            Command::NewChat => Icon::Agents,
        }
    }
}

/// "Cmd+Shift+E" -> ["Cmd", "Shift", "E"]; keeps the "+" key in "Cmd++".
pub(crate) fn shortcut_keys(keys: &str) -> Vec<&str> {
    if keys.is_empty() {
        return Vec::new();
    }

    match keys.strip_suffix("++") {
        Some(rest) => rest.split('+').chain(["+"]).collect(),
        None => keys.split('+').collect(),
    }
}

/// Lowercase without accents, so "acao" finds "ação".
pub(crate) fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|ch| match ch {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'ê' | 'è' => 'e',
            'í' | 'ì' => 'i',
            'ó' | 'ô' | 'õ' | 'ò' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

pub(crate) fn key_chip(ui: &mut egui::Ui, key: &str, c: &UiColors) {
    let galley = ui.painter().layout_no_wrap(key.to_string(), FontId::proportional(11.0), c.text);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(galley.size().x + 8.0, 16.0), Sense::hover());

    ui.painter().rect_filled(rect, 4, c.selected);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, c.text);
}

impl DrawingApp {
    pub(crate) fn open_palette(&mut self) {
        self.palette_open = true;
        self.palette_links = None;
        self.palette_query.clear();
        self.palette_index = 0;
        self.palette_focused = false;
    }

    /// Commands matching the search, grouped.
    pub(crate) fn palette_items(&self) -> Vec<Command> {
        let query = fold(&self.palette_query);
        let words: Vec<&str> = query.split_whitespace().collect();

        Command::ALL
            .iter()
            .copied()
            .filter(|cmd| cmd.group() != "Elementos" || !self.selected.is_empty())
            .filter(|cmd| {
                let label = fold(cmd.label());

                words.iter().all(|w| label.contains(w))
            })
            .collect()
    }

    /// The lines of the palette now: the node search of a connect / disconnect, else the commands.
    pub(crate) fn palette_rows(&self) -> Vec<Row> {
        if let Some(action) = self.palette_links {
            let Some(source) = self.active_node().map(|e| e.id.clone()) else { return Vec::new() };
            let query = fold(&self.palette_query);
            let words: Vec<&str> = query.split_whitespace().collect();

            return self
                .link_candidates(&source, action)
                .into_iter()
                .filter(|(_, _, name)| {
                    let name = fold(name);

                    words.iter().all(|w| name.contains(w))
                })
                .map(|(id, icon, label)| Row { group: "", icon, label, keys: String::new(), run: Run::Node(id) })
                .collect();
        }

        self.palette_items()
            .into_iter()
            .map(|cmd| {
                let keys = cmd.shortcut().map_or_else(|| cmd.fixed_keys().to_string(), |action| self.app_keys_text(action));

                Row { group: cmd.group(), icon: cmd.icon(), label: cmd.label().into(), keys, run: Run::Command(cmd) }
            })
            .collect()
    }

    pub(crate) fn run_command(&mut self, cmd: Command) {
        match cmd {
            Command::DarkMode => self.prefs.theme = if self.dark() { Theme::Light } else { Theme::Dark },
            Command::Export => self.export_open = true,
            Command::Save => self.save(),
            Command::SaveAs => self.save_as(),
            Command::Open => self.open(),
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
            Command::ZoomIn => self.zoom_step(0.1),
            Command::ZoomOut => self.zoom_step(-0.1),
            Command::ZoomReset => {
                let center = self.canvas_rect.center();

                self.zoom_at(1.0, center);
            }
            Command::ZoomFit => self.zoom_to_fit(false),
            Command::ZoomSelection => self.zoom_to_fit(true),
            Command::SelectAll => self.select_all(),
            Command::Clear => self.clear_canvas(),
            Command::Tool(tool) => self.select_tool(tool),
            Command::Duplicate => self.duplicate(),
            Command::Delete => self.delete_selected(),
            Command::Group => self.group_selection(),
            Command::Ungroup => self.ungroup_selection(),
            Command::Layer(layer) => self.reorder(layer),
            Command::Grid => self.prefs.grid = !self.prefs.grid,
            Command::LockSelection => self.toggle_lock_selected(),
            Command::LockAll => self.lock_all(),
            Command::UnlockAll => self.unlock(None),
            Command::ShowHints => self.prefs.show_hints = !self.prefs.show_hints,
            // the node search opens in the same palette, which stays up
            Command::Connect | Command::Disconnect => {
                self.palette_links = Some(if cmd == Command::Connect { LinkAction::Connect } else { LinkAction::Disconnect });
                self.palette_query.clear();
                self.palette_index = 0;
            }
            Command::RemoveConnections => {
                let ids: Vec<String> = self.selected.iter().filter_map(|i| self.scene.elements.get(*i)).map(|e| e.id.clone()).collect();

                self.unlink_all(&ids);
            }
            // as Ajustes presets it; its card lands near the middle of the view, selected
            Command::NewChat => {
                self.start_chat(false);
            }
        }
    }

    /// The MCP's `command`: a line of the palette by its id, run on `elements` (ids or names of nodes) when given, else
    /// on what is selected.
    pub(crate) fn act_command(&mut self, args: &Value) -> Result<String, String> {
        let id = args["action"].as_str().unwrap_or_default().trim();
        let cmd = Command::ALL.into_iter().find(|cmd| !cmd.asks() && cmd.id() == id).ok_or_else(|| format!("comando desconhecido: {id}"))?;
        let names = args["elements"].as_array().into_iter().flatten().filter_map(Value::as_str);

        let picked: Vec<usize> = names
            .map(|name| self.scene.elements.iter().position(|element| element.id == name.trim()).map_or_else(|| self.node_named(name), Ok))
            .collect::<Result<_, _>>()?;

        if !picked.is_empty() {
            self.selected = picked;
        }

        // as the palette, which lists these only with something selected
        if cmd.group() == "Elementos" && self.selected.is_empty() {
            return Err(format!("{}: nada selecionado; diga `elements` (ids ou nomes de nós).", cmd.label()));
        }

        self.run_command(cmd);
        Ok(format!("{}: feito.", cmd.label()))
    }

    /// Searchable command list with shortcuts (Cmd+/), styled after CommandPalette.scss.
    pub(crate) fn command_palette(&mut self, ctx: &Context) {
        let c = self.colors();
        let rows = self.palette_rows();

        self.palette_index = self.palette_index.min(rows.len().saturating_sub(1));

        let (down, up, enter, escape) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });

        if down && !rows.is_empty() {
            self.palette_index = (self.palette_index + 1) % rows.len();
        }

        if up && !rows.is_empty() {
            self.palette_index = (self.palette_index + rows.len() - 1) % rows.len();
        }

        let mut run = enter.then(|| rows.get(self.palette_index).map(|r| r.run.clone())).flatten();

        let (hint, empty) = match self.palette_links {
            Some(LinkAction::Connect) => ("Buscar nós para conectar…", "Nenhum nó para conectar"),
            Some(LinkAction::Disconnect) => ("Buscar nós conectados…", "Nenhum nó conectado"),
            None => ("Procure menus, comandos e descubra gemas ocultas", "Nenhum resultado"),
        };

        let screen = ctx.content_rect();

        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("palette_dim"))).rect_filled(
            screen,
            0.0,
            Color32::from_rgba_unmultiplied(12, 12, 14, 89),
        );

        let selected_bg = if self.dark() { Color32::from_rgb(24, 24, 27) } else { Color32::from_rgb(0xf6, 0xf6, 0xf9) };

        let dialog =
            egui::Area::new(egui::Id::unique("command_palette")).anchor(egui::Align2::CENTER_TOP, (0.0, 47.0)).order(egui::Order::Tooltip).show(ctx, |ui| {
                egui::Frame::new()
                    .fill(c.island)
                    .corner_radius(12)
                    .stroke(Stroke::new(1.0, if self.dark() { Color32::from_rgb(60, 60, 66) } else { Color32::from_rgb(0xeb, 0xeb, 0xeb) }))
                    .inner_margin(egui::Margin { left: 24, right: 24, top: 24, bottom: 16 })
                    .show(ui, |ui| {
                        ui.set_width(672.0);
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);

                        egui::Frame::new()
                            .fill(c.surface_high)
                            .stroke(Stroke::new(1.0, PRIMARY))
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                let input = ui.add(
                                    egui::TextEdit::singleline(&mut self.palette_query)
                                        .frame(egui::Frame::NONE)
                                        .font(FontId::proportional(16.0))
                                        .text_color(c.text)
                                        .hint_text(egui::RichText::new(hint).size(16.0).color(c.muted))
                                        .desired_width(f32::INFINITY),
                                );

                                if input.changed() {
                                    self.palette_index = 0;
                                }

                                if !self.palette_focused {
                                    input.request_focus();
                                    self.palette_focused = true;
                                }
                            });

                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            let hints = [("↑↓", "Selecionar"), ("↵", "Confirmar"), ("Esc", "Fechar")];
                            let width = 230.0;

                            ui.add_space((ui.available_width() - width) / 2.0);

                            for (key, label) in hints {
                                key_chip(ui, key, &c);
                                ui.label(egui::RichText::new(label).size(11.0).color(c.muted));
                                ui.add_space(12.0);
                            }
                        });

                        ui.add_space(12.0);
                        let max_height = (screen.height() - 230.0).max(120.0);

                        egui::ScrollArea::vertical().max_height(max_height).auto_shrink([false, true]).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let mut group = "";

                            if rows.is_empty() {
                                ui.add_space(8.0);
                                ui.label(egui::RichText::new(empty).size(14.0).color(c.muted));
                            }

                            for (k, row) in rows.iter().enumerate() {
                                if row.group != group {
                                    group = row.group;
                                    ui.add_space(if k == 0 { 0.0 } else { 16.0 });
                                    ui.label(egui::RichText::new(group).size(16.0).strong().color(c.text));
                                    ui.add_space(6.0);
                                }

                                let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
                                let response = response.on_hover_cursor(CursorIcon::PointingHand);

                                if response.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                                    self.palette_index = k;
                                }

                                let p = ui.painter();

                                if k == self.palette_index {
                                    p.rect_filled(rect, 8, selected_bg);

                                    if down || up {
                                        ui.scroll_to_rect(rect, None);
                                    }
                                }

                                paint_icon(p, row.icon, Pos2::new(rect.left() + 16.0, rect.center().y), c.text);

                                p.text(
                                    Pos2::new(rect.left() + 36.0, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    &row.label,
                                    FontId::proportional(16.0),
                                    c.text,
                                );

                                let mut x = rect.right() - 8.0;
                                let keys = keys_label(&row.keys);

                                for key in shortcut_keys(&keys).iter().rev() {
                                    let galley = p.layout_no_wrap(key.to_string(), FontId::proportional(11.0), c.text);

                                    let chip =
                                        Rect::from_min_max(Pos2::new(x - galley.size().x - 8.0, rect.center().y - 8.0), Pos2::new(x, rect.center().y + 8.0));

                                    p.rect_filled(chip, 4, c.selected);
                                    p.galley(chip.center() - galley.size() / 2.0, galley, c.text);
                                    x = chip.left() - 4.0;
                                }

                                if response.clicked() {
                                    run = Some(row.run.clone());
                                }
                            }
                        });
                    });
            });

        let clicked_outside =
            ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| !dialog.response.rect.contains(p));

        let picked = run.is_some();

        match run {
            Some(Run::Command(cmd)) => self.run_command(cmd),
            Some(Run::Node(id)) => self.pick_link_node(&id),
            None => {}
        }

        // a connect / disconnect command keeps the palette up for its node search
        if escape || clicked_outside || (picked && self.palette_links.is_none()) {
            self.palette_open = false;
            self.palette_links = None;
        }
    }
}
