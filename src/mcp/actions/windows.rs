use super::*;

impl DrawingApp {
    /// The MCP's `skills`; `show` opens a skill's file in a file tree on the canvas, the rest is the folder's own, with
    /// a toast for the person when a skill is made or turned.
    pub(super) fn act_skills(&mut self, action: &str, name: &str, description: &str) -> Result<String, String> {
        use crate::app::maestro::skills;
        let path = skills::skills_path().ok_or("a pasta de dados não está disponível")?;

        match action {
            "show" => self.show_in_tree(&skills::file(&path, name)?.to_string_lossy()),
            _ => {
                let said = skills::act(&path, action, name, description)?;

                if matches!(action, "enable" | "disable") {
                    self.skill_turned(&path, name, action == "enable");
                }

                // what changes which instructions the next agents get is never done behind the person's back
                match action {
                    "create" => self.toast(format!("Um agente criou a skill {name}, desligada: {}", description.trim())),
                    "enable" => self.toast(format!("Um agente ligou a skill {name}: os próximos agentes a recebem.")),
                    "disable" => self.toast(format!("Um agente desligou a skill {name}.")),
                    _ => {}
                }

                Ok(said)
            }
        }
    }

    /// The MCP's `connection_history`: the last `n` messages between terminals `a` and `b`, by name.
    pub(super) fn act_connection_history(&self, a: &str, b: &str, n: usize) -> Result<String, String> {
        let rows = self.agent_rows();

        let find = |name: &str| {
            rows.iter()
                .find(|r| r.id == name || r.spec.label().to_lowercase() == name.to_lowercase())
                .map(|r| (r.id.clone(), r.spec.label().to_string()))
                .ok_or_else(|| format!("Nenhum agente chamado {name}."))
        };

        let ((a, a_name), (b, b_name)) = (find(a)?, find(b)?);
        let events = self.connection_events(&a, &b, n);

        if events.is_empty() {
            return Ok(format!("{a_name} e {b_name} ainda não conversaram pela conexão."));
        }

        let mut out = format!("Mensagens entre {a_name} e {b_name}, da mais antiga à mais nova:");

        for e in &events {
            out += &format!("\n- {} · {}", crate::app::ui::agents::ago(e.age()), self.event_line(e));
        }

        Ok(out)
    }

    /// The file tree on `path` (the one already there, or a new one), enlarged, and the folder's
    /// structure for the agent.
    pub(super) fn act_ide_folder(&mut self, path: &str) -> Result<String, String> {
        let index = self.tree_for_folder(path)?;

        self.show_tree(index);
        let root = self.scene.elements[index].filetree.as_ref().map(|t| t.root.clone()).unwrap_or_default();

        Ok(format!("A pasta {root} está aberta na Árvore de Arquivos. Estrutura:\n{}", folder_tree(Path::new(&root), 3, 300)))
    }

    /// The file tree whose root is `path`, made in the middle of the view (editor open) when there is none.
    pub(crate) fn tree_for_folder(&mut self, path: &str) -> Result<usize, String> {
        self.tree_for_folder_near(path, None)
    }

    /// `tree_for_folder`, a new tree beside `around` (the chat or drawing that asked), its code panel open, when given.
    pub(crate) fn tree_for_folder_near(&mut self, path: &str, around: Option<Rect>) -> Result<usize, String> {
        let root = folder(path).filter(|p| p.is_dir()).ok_or_else(|| format!("A pasta {path} não existe."))?;
        let root = root.to_string_lossy().trim_end_matches(['/', '\\']).to_string();

        let same =
            |e: &Element| e.filetree.as_ref().is_some_and(|t| folder(&t.root).is_some_and(|p| p.to_string_lossy().trim_end_matches(['/', '\\']) == root));

        if let Some(index) = self.scene.elements.iter().position(same) {
            return Ok(index);
        }

        let at = match around {
            // to its right, as tall as the code panel wants, with the panel's width
            Some(around) => {
                let size = Vec2::new(
                    FILETREE_SIZE.x + crate::app::filetree::pane::EDITOR_W + crate::app::filetree::pane::SEAM,
                    FILETREE_SIZE.y.max(around.height()).min(720.0),
                );

                self.free_spot_near(Rect::from_min_size(around.right_top() + Vec2::new(60.0, 0.0), size), around)
            }
            None => self.free_spot(Rect::from_center_size(self.to_world(self.canvas_rect.center()), FILETREE_SIZE)),
        };

        let mut node = self.new_element(ElementKind::Rectangle { x: at.min.x, y: at.min.y, width: at.width(), height: at.height() });

        node.style = node_style(node.style);
        let tree_width = around.map(|_| FILETREE_SIZE.x);

        node.filetree = Some(FileTreeSpec { root, editor: true, tree_width, ..Default::default() });
        self.filetrees.views.insert(node.id.clone(), crate::app::filetree::view::TreeView::new());
        self.snapshot();
        self.scene.elements.push(node);
        Ok(self.scene.elements.len() - 1)
    }

    /// Enlarges the tree above the canvas.
    pub(crate) fn show_tree(&mut self, index: usize) {
        self.chat_open = false;
        self.uncover_canvas();
        self.enlarge(index);
    }

    /// A folder opens its file tree; a PDF, a picture or a page opens in a portal; any other file in the
    /// editor of the tree of its project (or of its folder), at `line`.
    pub(super) fn act_open_path(&mut self, path: &str, line: Option<usize>, asker: &str) -> Result<String, String> {
        let full = folder(path).filter(|p| p.exists()).ok_or_else(|| format!("{path} não existe."))?;

        if full.is_dir() {
            return self.act_ide_folder(path);
        }

        let ext = full.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();

        if PAGE_KINDS.contains(&ext.as_str()) {
            let url = format!("file:///{}", full.to_string_lossy().replace('\\', "/").trim_start_matches('/'));
            let name = full.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
            // a document stands up; a page opens as a notebook shows it
            let size = if matches!(ext.as_str(), "html" | "htm") { PORTAL_SIZE } else { Vec2::new(720.0, 860.0) };
            let at = self.free_spot(Rect::from_center_size(self.to_world(self.canvas_rect.center()), size));
            let mut portal = self.new_element(ElementKind::Rectangle { x: at.min.x, y: at.min.y, width: at.width(), height: at.height() });

            portal.style = node_style(portal.style);
            portal.portal = Some(PortalSpec { name: name.clone(), url, ..Default::default() });
            self.snapshot();
            let id = portal.id.clone();

            self.scene.elements.push(portal);
            // the chat or terminal that asked gets it on a rope, as the portals it creates: it reads and drives it
            self.rope_between(asker, &id, false);
            self.publish_nodes();
            self.show_canvas();
            self.fit_view(at, None);

            return Ok(format!("{name} aberto num navegador no canvas."));
        }

        // the tree whose project holds it, else one on its folder
        let inside = |e: &Element| e.filetree.as_ref().and_then(|t| folder(&t.root)).is_some_and(|root| full.starts_with(root));

        let index = match self.scene.elements.iter().position(inside) {
            Some(index) => index,
            None => self.tree_for_folder(&full.parent().unwrap_or(Path::new("")).to_string_lossy())?,
        };

        let id = self.scene.elements[index].id.clone();

        self.act_file_tree(&json!({ "action": "open", "tree": id, "path": full.to_string_lossy(), "line": line }))?;
        self.ft_show_editor(&id, true);
        self.show_tree(index);
        Ok(format!("{} aberto na Árvore de Arquivos.", full.display()))
    }

    /// `file_link`'s `open`: `path` (with its `:line` or not; a relative one from the folder of the chat or terminal
    /// that asked) opened as a click on a link to it opens it (filetree/link.rs).
    pub(super) fn act_file_link(&mut self, path: &str, line: Option<usize>, asker: &str) -> Result<String, String> {
        use crate::app::filetree::link::{FileLink, split_line};

        if path.is_empty() {
            return Err("diga `path`: o arquivo a abrir".into());
        }

        let (path, said) = split_line(path);

        let base = match self.chats.iter().find(|chat| chat.id == asker) {
            Some(chat) => folder(&chat.cwd),
            None => self.scene.elements.iter().find(|element| element.id == asker).and_then(|element| folder(&element.terminal.as_ref()?.cwd)),
        };

        // the tree, when new, beside the one that asked (its card), else beside the open chat
        let known = self.is_chat(asker) || self.scene.elements.iter().any(|element| element.id == asker);
        let near = if known { Some(asker.to_string()) } else { self.chat_agent.clone() };
        let link = FileLink { path: crate::app::chat::segments::resolve(path, base.as_deref()), line: line.or(said) };

        self.open_file_link(&link, near.as_deref())
    }

    /// The app's window (`app`: maximize, restore, minimize, or a size) or a terminal, portal or
    /// file tree on the canvas (enlarge, shrink, or a size).
    pub(super) fn act_resize(&mut self, target: &str, state: &str, width: Option<f64>, height: Option<f64>) -> Result<String, String> {
        let size = |w: f32, h: f32| Vec2::new(width.map_or(w, |v| v as f32).max(200.0), height.map_or(h, |v| v as f32).max(120.0));

        if target.is_empty() || target.eq_ignore_ascii_case("app") {
            let command = match state {
                "maximize" => egui::ViewportCommand::Maximized(true),
                "restore" => egui::ViewportCommand::Maximized(false),
                "minimize" => egui::ViewportCommand::Minimized(true),
                _ if width.is_some() || height.is_some() => egui::ViewportCommand::InnerSize(size(1280.0, 800.0)),
                _ => return Err("diga state (maximize, restore, minimize) ou width/height".into()),
            };

            self.viewport_commands.push(command);

            return Ok("Janela do MagoAgent ajustada.".into());
        }

        let index = self.node_named(target)?;
        let id = self.scene.elements[index].id.clone();

        match state {
            "enlarge" | "maximize" => {
                self.chat_open = false;
                self.set_elevated(Some(id));
                Ok(format!("{target} ampliado."))
            }
            "shrink" | "restore" => {
                if self.terminal_elevated.as_deref() == Some(id.as_str()) {
                    self.set_elevated(None);
                }

                Ok(format!("{target} de volta ao canvas."))
            }
            _ => {
                let ElementKind::Rectangle { width: w, height: h, .. } = &mut self.scene.elements[index].kind else {
                    return Err(format!("{target} não é uma janela"));
                };

                let new = size(*w, *h);

                self.snapshot();

                if let ElementKind::Rectangle { width: w, height: h, .. } = &mut self.scene.elements[index].kind {
                    (*w, *h) = (new.x, new.y);
                }

                Ok(format!("{target} agora tem {:.0}×{:.0}.", new.x, new.y))
            }
        }
    }

    /// A terminal, portal, IDE or note on the canvas by id or name (as list_agents shows it).
    pub(crate) fn node_named(&self, name: &str) -> Result<usize, String> {
        let wanted = name.trim().to_lowercase();
        let node = self.agent_nodes().into_iter().find(|n| n.id == name.trim() || n.name.to_lowercase() == wanted);

        node.and_then(|n| self.scene.elements.iter().position(|e| e.id == n.id)).ok_or_else(|| format!("Nada no canvas se chama {name}."))
    }

    /// The chat whose name has `name` (empty: the one shown).
    pub(crate) fn chat_named(&self, name: &str) -> Result<String, String> {
        if name.trim().is_empty() {
            return self.chat_agent.clone().filter(|id| self.is_chat(id)).ok_or_else(|| "Nenhum chat aberto.".into());
        }

        let wanted = name.trim().to_lowercase();

        let found = self
            .chats
            .iter()
            .find(|c| c.id.to_lowercase() == wanted || c.name.to_lowercase() == wanted)
            .or_else(|| self.chats.iter().find(|c| c.name.to_lowercase().contains(&wanted)));

        found.map(|c| c.id.clone()).ok_or_else(|| format!("Nenhum chat se chama {name}."))
    }
}
