use super::*;

impl DrawingApp {
    pub(crate) fn handle_canvas(&mut self, response: &egui::Response, rect: Rect) {
        // SwiftUI draws the canvas and sends its pointer (canvas/native.rs)
        #[cfg(target_os = "macos")]
        if crate::app::native::enabled("canvas") {
            return;
        }

        self.canvas_rect = rect;

        if self.design.is_some() && response.is_pointer_button_down_on() {
            self.design_exit();
        }

        let ctx = response.ctx.clone();

        if ctx.current_pass_index() > 0 {
            return;
        }

        self.mods = ctx.input(|input| input.modifiers);
        self.now = ctx.input(|input| input.time);
        self.step_glide();
        // images dragged in land where they're dropped; with the chat open, in its box
        let dropped: Vec<PathBuf> = ctx.input(|input| input.raw.dropped_files.iter().map(|file| file.path().to_path_buf()).collect());

        // an image pasted (Ctrl+V with no text on the clipboard) goes in as a png in the temp folder
        let pasted = || -> Vec<PathBuf> {
            let images: Vec<_> = ctx.input(|input| {
                input.events.iter().filter_map(|event| if let egui::Event::PasteImage(image) = event { Some(image.clone()) } else { None }).collect()
            });

            images.iter().filter_map(|image| save_pasted(image, &std::env::temp_dir())).collect()
        };

        if self.chat_open || self.mini_takes_files(&ctx) {
            // the open chat hides the drawing: what's dropped goes into its box (pictures as
            // previews), as paths Claude Code reads
            self.chat_add_files(&ctx, dropped, false);
            self.chat_add_files(&ctx, pasted(), true);
        } else {
            // a chat card's box with the keys takes the pictures pasted, and keeps the keys
            if let Some(card) = self.focused_chat_card(&ctx) {
                let pasted = pasted();

                if !pasted.is_empty() {
                    self.with_card_box(&ctx, &card, |app| app.chat_add_files(&ctx, pasted, true));
                    ctx.memory_mut(|m| m.request_focus(crate::app::chat::node_ui::card_box_id(&card)));
                }
            }

            if !dropped.is_empty() {
                let at = ctx.input(|input| input.pointer.hover_pos()).unwrap_or(self.canvas_rect.center());

                // over a chat card's conversation or box it is that chat's, as on the chat screen
                if let Some(card) = self.chat_card_at(&ctx, at) {
                    self.with_card_box(&ctx, &card, |app| app.chat_add_files(&ctx, dropped, false));
                    ctx.memory_mut(|m| m.request_focus(crate::app::chat::node_ui::card_box_id(&card)));
                } else if let Err(error) = self.drop_on_canvas(&dropped, self.to_world(at)) {
                    self.toast(error);
                }
            }
        }

        let space = self.space_pan(&ctx);
        let events = ctx.input(|input| input.events.clone());

        for event in events {
            match event {
                egui::Event::PointerButton { pos, button: button @ (egui::PointerButton::Primary | egui::PointerButton::Middle), pressed: true, modifiers } => {
                    // the open chat hides the drawing: a press in the strip above it would act unseen
                    // while "Conectar" waits, a click on a window drawn over the canvas (a file tree, a chat card) is the canvas's
                    // not the middle button's: over a chat card it scrolls the conversation (chat/autoscroll.rs)
                    let to_window = button == egui::PointerButton::Primary
                        && self.connecting.is_some()
                        && ctx.layer_id_at(pos).is_none_or(|layer| layer.order <= egui::Order::Middle);

                    if self.chat_open || !rect.contains(pos) || !(to_window || self.on_canvas(&ctx, pos, response.layer_id)) {
                        continue;
                    }

                    if self.press_canvas(pos, button == egui::PointerButton::Middle, space, modifiers, pos.y - rect.top() < TOOLBAR_BOTTOM - 4.0) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                }
                // right click: the menu of what is under the pointer (ui/context.rs)
                egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed: true, .. } => {
                    if self.chat_open || !rect.contains(pos) || !self.on_canvas(&ctx, pos, response.layer_id) {
                        continue;
                    }

                    self.last_pointer = Some(pos);

                    if self.editing.is_some() {
                        self.finish_text();
                    }

                    self.open_context(pos, self.to_world(pos));
                }
                egui::Event::PointerMoved(pos) => self.update_gesture(pos),
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary | egui::PointerButton::Middle, pressed: false, .. } => {
                    self.update_gesture(pos);
                    self.release(pos);
                }
                _ => {}
            }
        }

        // a release the canvas never got (focus lost mid-drag, an overlay took it) still ends the drag
        if self.in_gesture() && !ctx.input(|input| input.pointer.any_down()) {
            self.release(self.last_pointer.unwrap_or(rect.center()));
        }

        let double = ctx.input(|input| input.pointer.button_double_clicked(egui::PointerButton::Primary));

        if let (true, Some(pos)) = (double, ctx.input(|input| input.pointer.interact_pos())) {
            let on_canvas = rect.contains(pos) && self.on_canvas(&ctx, pos, response.layer_id);

            self.double_click_canvas(pos, rect.contains(pos), on_canvas);
        }

        self.update_bindings();
    }

    /// A primary or middle press on the canvas, by the tool (egui's and the native canvas's). `window_strip`: it fell in the
    /// empty strip along the window buttons; true back means the window should be dragged from there.
    pub(crate) fn press_canvas(&mut self, pos: Pos2, middle: bool, space: bool, modifiers: Modifiers, window_strip: bool) -> bool {
        // the press that brought the window back from another program, wherever the pointer was: the note being typed
        // (or the window in focus) stays as the person left it (egui's canvas and Swift's)
        if self.coming_back() && (self.editing.is_some() || self.terminal_elevated.is_some()) {
            return false;
        }

        self.context = None;
        // any press on the canvas dismisses the unlock button (its own clicks never get here)
        self.active_locked = None;
        self.note_press = None;
        self.mods = modifiers;
        self.last_pointer = Some(pos);

        // "Conectar" takes the click before anything else (the middle button still pans): a
        // node gets the rope, a locked one says why it doesn't, anywhere else cancels
        if !middle && let Some(from) = self.connecting.take() {
            let world = self.to_world(pos);

            if let Some(index) = self.connect_target(&from, world) {
                let to = self.scene.elements[index].id.clone();

                self.connect(&from, &to);
            } else if self.scene.elements.iter().any(|element| {
                element.locked && element.id != from && (element.is_node() || element.created.is_some()) && element_bounds(element).contains(world)
            }) {
                self.toast("Nó bloqueado: desbloqueie para conectar");
                self.connecting = Some(from);
            }

            return false;
        }

        if self.editing.is_some() {
            self.finish_text();

            return false;
        }

        let world = self.to_world(pos);

        if let Some(index) = self.multi {
            // click on the last placed point finishes, any other click adds a point
            let points = self.line_points(index);
            let last = points.len().checked_sub(2).map(|point_index| points[point_index]);

            if last.is_some_and(|point| self.to_screen(Pos2::new(point[0], point[1])).distance(pos) <= 10.0) {
                self.finish_multi();
            } else if let Some(points) = self.line_points_mut(index) {
                let floating = *points.last().unwrap_or(&[world.x, world.y]);

                points.push(floating);
            }

            return false;
        }

        self.press_world = world;

        // macOS: the empty strip along the window buttons moves the window
        if cfg!(target_os = "macos") && window_strip && self.hit(world).is_none() && self.tool == Tool::Select {
            return true;
        }

        if middle || space || (self.tool == Tool::Hand && !self.window_at(world)) {
            self.panning = true;

            return false;
        }

        // an enlarged window: a press on the canvas around it puts it back, whatever the drawing tool (the hand and the middle button pan) (press_select)
        if let Some(index) = self.elevated_index().filter(|_| self.dock.is_none())
            && !self.terminal_frame(&self.scene.elements[index]).0.contains(pos)
        {
            self.press_select(pos, world, modifiers);

            return false;
        }

        match self.tool {
            Tool::Select => self.press_select(pos, world, modifiers),
            // the text tool labels a shape under it, leaves a window to the click, and writes on empty canvas
            Tool::Text => match self.hit(world).or_else(|| self.containing_shape(world)) {
                Some(index) if takes_label(&self.scene.elements[index]) => {
                    let label = self.owner_label(index);

                    self.begin_text_edit(label);
                }
                _ if self.window_at(world) => {
                    self.select_tool(Tool::Select);
                    self.press_select(pos, world, modifiers);
                }
                _ => self.start_text(world),
            },
            Tool::Eraser => {
                self.erasing = Some(Vec::new());
                self.erase_at(world);
            }
            Tool::Laser => {
                self.laser_down = true;
                self.laser.push((world, self.now));
            }
            Tool::Fill => self.fill_at(world),
            Tool::Lasso => self.lasso = Some(vec![world]),
            // a window is made on the empty canvas: a press on one already there picks it, as Seleção would
            Tool::Hand | Tool::Terminal | Tool::Portal | Tool::FileTree | Tool::Chat | Tool::Sticky if self.window_at(world) => {
                self.select_tool(Tool::Select);
                self.press_select(pos, world, modifiers);
            }
            _ => {
                let start = if matches!(self.tool, Tool::Draw | Tool::AutoShape) { world } else { self.snap_point(world) };

                self.drawing_start = Some(start);
                self.drawing_points = vec![[world.x, world.y]];
            }
        }

        false
    }

    /// A double-click on the canvas at `pos` (egui's and the native canvas's): `inside` the canvas's rect, `on_canvas`
    /// with nothing drawn over it there.
    pub(crate) fn double_click_canvas(&mut self, pos: Pos2, inside: bool, on_canvas: bool) {
        // a lifted note or portal goes back on a double-click on its title, even while its text is typed
        if let Some(index) = self.elevated_index() {
            let element = &self.scene.elements[index];

            let head = if element.portal.is_some() {
                PORTAL_HEADER
            } else if element.created.is_some() {
                NOTE_HEADER
            } else if element.filetree.is_some() {
                FT_BAR
            } else {
                0.0
            };

            let (frame, zoom) = self.terminal_frame(element);

            if head > 0.0 && frame.contains(pos) && pos.y - frame.top() < head * zoom {
                self.set_elevated(None);

                return;
            }
        }

        // a double-click on a group's pill opens its name
        if let Some(gid) = self.group_pill_at(pos).filter(|_| inside) {
            self.group_menu_action(&gid, "rename");

            return;
        }

        if self.tool != Tool::Select || !on_canvas {
            return;
        }

        // a note's title lifts it, though the double-click's first click already put its text in focus
        let world = self.to_world(pos);

        if let Some(index) = self.hit(world).filter(|&index| self.scene.elements[index].created.is_some() && self.on_title(index, world)) {
            self.toggle_lift(index);

            return;
        }

        if self.editing.is_some() {
            return;
        }

        // a transparent shape is hit only on its outline, but a double-click inside it labels it
        let hit = self.hit(world).or_else(|| self.containing_shape(world));

        match hit {
            // lines: double-click; arrows: Cmd + double-click (plain double-click labels arrows in the reference app)
            Some(index)
                if !self.scene.elements[index].rope
                    && matches!(self.scene.elements[index].kind, ElementKind::Line { arrow, .. } if !arrow || self.mods.command) =>
            {
                self.moving = false;
                self.point_drag = None;
                self.selected = vec![index];
                self.line_editor = Some(index);
                self.selected_point = None;
            }
            Some(index) if self.scene.elements[index].terminal.is_some() => self.double_click_terminal(index, world),
            Some(index) if self.scene.elements[index].chat.is_some() => self.open_chat_node(index),
            Some(index) if self.scene.elements[index].is_liftable() && self.on_title(index, world) => self.toggle_lift(index),
            Some(index) if matches!(self.scene.elements[index].kind, ElementKind::Text { .. }) || self.scene.elements[index].created.is_some() => {
                self.moving = false;
                self.begin_text_edit(index);
            }
            Some(index) if takes_label(&self.scene.elements[index]) => {
                self.moving = false;
                let label = self.owner_label(index);

                self.begin_text_edit(label);
            }
            None if !self.window_at(world) => {
                self.marquee = None;
                self.start_text(world);
            }
            _ => {}
        }
    }
}
