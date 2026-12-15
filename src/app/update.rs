use super::*;

/// The frames a second asked in Ajustes (`Prefs.frame_rate`, stored each frame), for the places that time their frames
/// with no app at hand: the island and the pace below.
static FRAME_RATE: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(60);

/// The time between two frames at the rate asked in Ajustes.
pub(crate) fn frame_spacing() -> std::time::Duration {
    spacing(FRAME_RATE.load(std::sync::atomic::Ordering::Relaxed))
}

/// The time between two frames of what moves by itself while nobody touches it: the wizards at work, the minis, the
/// chat's pulses while an agent works, Luna's dance and the song's bars. Every frame paints the whole app (the island's
/// window is drawn in the app's own pass, but at rest, when it draws itself: `island/replay.rs`): the island's wizard at
/// the screen's rate kept an empty canvas at 34% of a core. All of them ask for this same spacing, so their frames fall
/// together; the pointer, the keys and the springs ask for theirs.
pub(crate) const AMBIENT: std::time::Duration = std::time::Duration::from_millis(33);

/// The time between two frames at `rate` a second (kept between 15 and 480).
fn spacing(rate: u16) -> std::time::Duration {
    std::time::Duration::from_secs_f64(1.0 / f64::from(rate.clamp(15, 480)))
}

/// Linux on X11, whose swap does not wait for the screen (main.rs): a frame that comes sooner than `spacing` after the
/// last one (`last`) waits the rest (`sleep`), as a swap waiting for the screen would, without the hang of a covered
/// window. Returns when this frame begins.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn pace(
    last: Option<std::time::Instant>,
    now: std::time::Instant,
    spacing: std::time::Duration,
    sleep: impl FnOnce(std::time::Duration),
) -> Option<std::time::Instant> {
    let Some(next) = last.map(|last| last + spacing).filter(|next| *next > now) else { return Some(now) };

    sleep(next - now);
    Some(next)
}

impl DrawingApp {
    /// Linux on X11: the window manager's resize waits for the app (`x11::frame_drawn`). The frame that just went
    /// drew the window's size when the size has not changed since it began; one that changed draws again at once, and
    /// that next frame tells it.
    #[cfg(target_os = "linux")]
    fn resize_sync(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let size = ctx.input(|input| input.viewport().inner_rect.map(|rect| rect.size()));
        let drawn = std::mem::replace(&mut self.drawn_size, size) == size;

        if !drawn {
            ctx.request_repaint();

            return;
        }

        let window = match frame.window_handle().map(|handle| handle.as_raw()) {
            Ok(RawWindowHandle::Xlib(handle)) => handle.window as u32,
            Ok(RawWindowHandle::Xcb(handle)) => handle.window.get(),
            _ => return,
        };

        crate::app::island::x11::frame_drawn(window);
    }
}

impl DrawingApp {
    /// What lives over the canvas each frame: the cards' live parts and what floats on them.
    pub(crate) fn canvas_live_parts(&mut self, ctx: &Context) {
        // a card's (or the mini chat's) picture big over the canvas; before the cards, so its keys are its own
        self.image_viewer(ctx);
        self.lift_backdrop(ctx);
        self.terminal_overlay(ctx);
        self.terminal_extras(ctx);
        self.filetree_overlay(ctx);
        self.chat_node_overlay(ctx);
        self.cover_live_parts(ctx);
        self.portal_chrome(ctx);
        self.dock_grip(ctx);
        self.element_links_ui(ctx);
        self.link_back_ui(ctx);
    }
}

impl eframe::App for DrawingApp {
    /// Closing mid-edit keeps the text being typed and anything not yet autosaved (that only runs
    /// while idle).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_on_exit();
        crate::mcp::bridge::remove_hook_endpoint();

        #[cfg(target_os = "macos")]
        crate::app::native::stop();

        // Linux: the pages' X11 windows live inside the app's; they go first, so GTK never draws in a window that is gone
        #[cfg(target_os = "linux")]
        if !self.portals.is_empty() {
            self.portals.clear();
            crate::app::system::gtk::call(std::time::Duration::from_secs(1), || ());
        }
    }

    /// eframe clears every viewport with this one color: the avatar's and the call popup's windows
    /// need a see-through one (else a square shows around their rounded shapes), and the app's own
    /// window paints its whole background anyway (canvas and chat).
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        // the windows with see-through corners (the avatar's, the call's, the mini chat's) need it; the app's paints all of itself
        // and the island's while it draws itself (`island/replay.rs`): eframe clears that window with this colour then
        if self.avatar.shown || self.voice.on || self.mini.on || self.island.draws_itself() {
            [0.0; 4]
        } else {
            visuals.window_fill().to_normalized_gamma_f32()
        }
    }

    /// Minimized (Windows) or covered (macOS), eframe stops calling `ui`, where the bridge and the
    /// agents' states run: it paints unseen every 400 ms.
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        const EVERY: std::time::Duration = std::time::Duration::from_millis(400);

        FRAME_RATE.store(self.prefs.frame_rate, std::sync::atomic::Ordering::Relaxed);
        set_language(self.prefs.language);

        #[cfg(target_os = "linux")]
        if crate::app::island::x11::active() {
            self.paced = pace(self.paced, std::time::Instant::now(), frame_spacing(), std::thread::sleep);
            self.resize_sync(ctx, frame);
        }

        #[cfg(not(target_os = "linux"))]
        let _ = frame;

        self.background_window(ctx);

        #[cfg(target_os = "macos")]
        self.native_tick();

        if ctx.input(|i| i.viewport().visible()) != Some(false) {
            self.hidden_paint = None;

            return;
        }

        // every request reaches here while hidden: only one in 400 ms paints. The input's time
        // stands still meanwhile, so the clock is the system's
        let since = self.hidden_paint.map_or(EVERY, |t| t.elapsed());

        if since >= EVERY {
            self.hidden_paint = Some(std::time::Instant::now());
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint_after(EVERY);
        } else {
            ctx.request_repaint_after(EVERY - since);
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // the island's window drawing itself (`island/replay.rs`): its input is its own, and the script's steps the app's
        if raw.viewport_id != egui::ViewportId::ROOT {
            return;
        }

        if let Some(script) = &mut self.script {
            script.feed(ctx, raw);
        }

        if TITLE_BAR > 0.0 {
            edge_resize(ctx, raw);
            self.caption_drag(ctx, raw);
        }

        // Ctrl + wheel over the window while another has the keyboard (canvas/wheel.rs); a script's keys are its own
        if self.script.is_none() {
            let current = ctx.input(|input| input.modifiers);

            crate::app::canvas::wheel::wheel_modifiers(&mut raw.events, raw.focused, current, crate::app::canvas::wheel::system_modifiers);
        }

        // Tab on the bare canvas moves no focus: egui would hand the keys to the first button, and
        // the shortcuts and Space would stop until the next click
        if !self.keyboard_taken(ctx) {
            raw.events.retain(|e| !matches!(e, egui::Event::Key { key: Key::Tab, .. }));
        }
    }

    fn ui(&mut self, root: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();

        // the frame's clock before anything is laid out by it: read only in `handle_canvas`, the canvas's
        // edge was a frame behind the sidebar sliding beside it, and the window's ground showed between them
        self.now = ctx.input(|i| i.time);

        if ctx.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::WindowFocused(true)))) {
            self.window_back = self.now;
        }

        self.panes.performance.meter.frame(self.now, frame.info().cpu_usage);

        if let Some(perf) = &mut self.perf {
            perf.frame(ctx.input(|i| i.time), frame.info().cpu_usage, &ctx.repaint_causes());
        }

        if let Some(theme) = ctx.system_theme() {
            self.system_dark = theme == egui::Theme::Dark;
        }

        configure_visuals(&ctx, self.dark());

        if self.prefs.ligatures != self.ligatures_shown {
            install_fonts(&ctx, self.prefs.ligatures);
            self.ligatures_shown = self.prefs.ligatures;
        }

        #[cfg(target_os = "macos")]
        crate::place_window_buttons(LIGHTS_Y as f64);

        self.screen_keys(&ctx);
        self.handle_shortcuts(&ctx);
        self.sync_filetrees(&ctx);
        self.sync_terminals(&ctx);
        self.voice_tick(&ctx);
        self.dictation_tick(&ctx);
        wsl_choose(&self.prefs.wsl);
        self.check_agents();
        self.tasks_tick();
        self.doubts_tick(&ctx);
        self.usage_tick();
        self.poll_chats();
        self.take_chat_titles();
        self.poll_cmds();
        self.poll_updates();
        self.integrations_tick(&ctx);
        self.chat_nodes_tick(&ctx);
        self.avatar_ui(&ctx);
        self.voice_popup(&ctx);
        self.chat_popup_ui(&ctx);
        self.mini_chat_ui(&ctx);
        self.hotkeys_tick(&ctx);
        self.island_ui(&ctx);
        self.maestro_note_ui(&ctx);
        self.maestro_tick(&ctx);
        self.actions_tick(&ctx);

        if self.swing_ropes(ctx.input(|i| i.stable_dt).min(0.05)) {
            ctx.request_repaint();
        }

        // every window clears see-through while a popup is up (clear_color): this one's ground stays solid
        root.painter().rect_filled(root.max_rect(), 0, ctx.global_style().visuals.window_fill());

        egui::CentralPanel::no_frame().show(root, |ui| {
            // not focusable: Tab would park the keyboard on the canvas and turn the shortcuts and Space off
            // the workspaces' sidebar keeps the left strip (its clicks and the pages stay off it)
            let rect = ui.available_rect_before_wrap();
            let rect = rect.with_min_x(rect.min.x + self.sidebar_width()).with_max_x(rect.max.x - self.pane_width());
            // Alterações over the whole canvas: no press, wheel or pointer reaches it, and the panel's ground covers it
            // to the window's top
            let covered = self.changes_is_full();
            let response = ui.allocate_rect(if covered { Rect::from_min_size(rect.min, Vec2::ZERO) } else { rect }, Sense::CLICK | Sense::DRAG);
            let painter = ui.painter_at(rect);

            self.handle_canvas(&response, rect);

            if !covered {
                // the wheel and the pinch: the canvas's, a long note's or a window's (canvas/wheel.rs)
                self.canvas_wheel(&ctx, &response, rect);
                self.update_cursor(&ctx, &response);
            }

            self.paint_stage(&ctx, &painter, rect);

            if covered {
                ui.painter().rect_filled(ui.max_rect(), 0, self.colors().island);
            }
        });

        if !self.floors_ui.fx.engaged {
            self.text_editor(&ctx);

            // the chat screen covers the canvas, and so does Alterações over all of it: nothing of a note floats over them
            if !self.chat_open && !self.changes_is_full() {
                self.note_buttons_ui(&ctx);
                self.stack_tabs_ui(&ctx);
            }
        }

        // under the toolbar: the windows' live parts stack on it (canvas/cover.rs)
        egui::Area::new(crate::app::canvas::cover::anchor().id).order(egui::Order::Middle).fixed_pos(Pos2::ZERO).interactable(false).show(&ctx, |_| {});
        self.floating_controls(&ctx);
        self.sidebar(&ctx);

        if TITLE_BAR > 0.0 {
            self.title_bar(&ctx);
        }

        self.panes_ui(&ctx);

        // the canvas's own popovers, not over Alterações when it covers the canvas
        if !self.changes_is_full() {
            self.note_color_ui(&ctx);
            self.links_popover_ui(&ctx);
            self.context_ui(&ctx);
            self.rename_ui(&ctx);
        }

        let time = ctx.input(|i| i.time);

        if self.chat_was_open && !self.chat_open {
            self.chat_left_at = Some(time);
            self.chat_pics.get_mut().viewer = None;
        }

        self.chat_was_open = self.chat_open;

        if let Some(left) = self.chat_left_at.filter(|_| !self.chat_open) {
            // ponytail: a plain fade of the ground, about as long as the chat's own fade in
            let k = ((time - left) / 0.2) as f32;

            if k >= 1.0 {
                self.chat_left_at = None;
            } else {
                let ground = crate::app::chat::list::Look::new(self.dark(), &self.colors()).bg;
                let veil = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("chat_leave"));
                let ease = 1.0 - (1.0 - k) * (1.0 - k);

                ctx.layer_painter(veil).rect_filled(ctx.content_rect(), 0, ground.gamma_multiply(1.0 - ease));
                ctx.request_repaint();
            }
        }

        self.chat_zoom_ui(&ctx);

        if self.chat_open {
            self.chat_screen(&ctx);
        } else if self.floors_ui.fx.engaged || self.changes_is_full() {
            // the floors' stage: the canvas is a card in 3D, what floats over its nodes waits; so it does under Alterações
            // over all of the canvas. A picture of the mini chat's still opens over it
            self.image_viewer(&ctx);
        } else {
            self.canvas_live_parts(&ctx);
        }

        self.setup_ui(&ctx);
        self.welcome_ui(&ctx);
        self.tour_ui(&ctx);
        self.changelog_ui(&ctx);

        if TITLE_BAR > 0.0 {
            crate::app::ui::titlebar::edge_cursor(&ctx);
        }

        #[cfg(windows)]
        if !self.caption_hooked {
            self.caption_hooked = crate::app::ui::titlebar::native_caption::install(&*frame);
        }

        #[cfg(target_os = "macos")]
        if crate::app::browser::pages_in_swift() {
            // the pages go into SwiftUI's canvas, and wait while it is off screen (browser/native.rs)
            if let Some(host) = crate::app::browser::page_host() {
                self.sync_portals(&host, &ctx);
            }
        } else {
            self.sync_portals(&*frame, &ctx);
        }

        #[cfg(not(target_os = "macos"))]
        self.sync_portals(&*frame, &ctx);

        #[cfg(not(target_os = "linux"))]
        self.sync_voice_page(&*frame, &ctx);

        #[cfg(any(target_os = "macos", target_os = "linux"))]
        if let Some(path) = self.script.as_mut().and_then(Script::take_pages) {
            self.save_page_shots(&path);
        }

        let _ = frame;
        let idle = !self.in_gesture() && self.multi.is_none() && self.editing.is_none();

        self.save_prefs_when_due(&ctx);
        let now = ctx.input(|i| i.time);

        self.laser.retain(|(_, t)| now - *t < 1.0);

        if let Some(id) = self.reveal.front() {
            match self.scene.elements.iter().find(|e| &e.id == id) {
                Some(e) if self.reveal_progress(e) < 1.0 => {}
                done => {
                    if let (Some(e), Some(agent)) = (done, &mut self.agent) {
                        (agent.1, agent.2) = (reveal_pen(e), now);
                    }

                    self.reveal.pop_front();
                    self.reveal_since = now;
                }
            }

            ctx.request_repaint();
        } else if self.agent.as_ref().is_some_and(|a| now - a.2 < AGENT_LINGER) {
            ctx.request_repaint();
        }

        if !self.laser.is_empty() {
            ctx.request_repaint();
        }

        if idle && !self.autosave_busy() && now - self.last_poll > 0.4 {
            self.last_poll = now;
            self.sync_from_file();
        }

        // changes are written 0.4 s after the first one not yet on disk: a burst (arrow nudges,
        // typing) goes in a write every 0.4 s, not one per change, and a long one is never all lost
        if !self.dirty {
            self.dirty_since = now;
        }

        self.finish_autosave(false);

        // and at once when the window loses the focus
        let unfocused = ctx.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::WindowFocused(false))));

        if self.dirty && idle && (unfocused || now - self.dirty_since >= 0.4) {
            self.write_autosave_in_background();
        }

        if self.glide.is_some() {
            ctx.request_repaint();
        }

        if std::mem::take(&mut self.attention) {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(400));
    }
}

/// Who sent this frame's scroll: `Some(true)` a mouse wheel, `Some(false)` a touchpad, `None` no scroll.
/// A wheel turns in whole notches (lines); a touchpad sends points, or fractions of a line on Windows.
// ponytail: a free-spinning hi-res wheel also sends fractions and reads as a touchpad; Trackpad/Mouse in Ajustes pin it
pub(crate) fn wheel_from_mouse(events: &[egui::Event]) -> Option<bool> {
    events.iter().rev().find_map(|event| match event {
        egui::Event::MouseWheel { source: egui::MouseWheelSource::Trackpad, .. } => Some(false),
        egui::Event::MouseWheel { source: egui::MouseWheelSource::Wheel, .. } => Some(true),
        egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, .. } => Some(false),
        egui::Event::MouseWheel { delta, .. } if *delta != Vec2::ZERO => Some(delta.x.fract() == 0.0 && delta.y.fract() == 0.0),
        _ => None,
    })
}

#[cfg(test)]
mod pace_tests {
    use super::*;

    #[test]
    fn frames_sooner_than_a_sixtieth_wait_the_rest() {
        let (start, sixtieth) = (std::time::Instant::now(), spacing(60));
        let mut slept = None;

        assert_eq!(pace(None, start, sixtieth, |time| slept = Some(time)), Some(start), "the first frame waits for nothing");
        assert_eq!(slept, None);
        let soon = start + std::time::Duration::from_millis(4);

        assert_eq!(pace(Some(start), soon, sixtieth, |time| slept = Some(time)), Some(start + sixtieth));
        assert_eq!(slept, Some(sixtieth - std::time::Duration::from_millis(4)), "it waits the rest of the sixtieth");
        slept = None;
        let late = start + std::time::Duration::from_millis(40);

        assert_eq!(pace(Some(start), late, sixtieth, |time| slept = Some(time)), Some(late), "a late frame goes at once");
        assert_eq!(slept, None);
    }

    #[test]
    fn the_rate_asked_in_ajustes_sets_the_time_between_frames() {
        assert_eq!(spacing(60).as_micros(), 16_666);
        assert_eq!(spacing(144).as_micros(), 6_944);
        assert_eq!(spacing(240).as_micros(), 4_166);
        assert_eq!(spacing(0), spacing(15), "a broken rate never asks for endless frames");

        for rate in FRAME_RATES {
            assert!(spacing(rate) > std::time::Duration::ZERO);
        }
    }
}
