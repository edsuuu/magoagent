//! The mini chat: leaving the chat with a conversation open leaves a pill over the canvas (the
//! agent, what it does); a click opens the conversation in a small floating panel, 340 × 600,
//! dragged by its header and kept inside the window, like the reference's palette panels. The
//! messages, steps and box are the big chat's own (`conversation`, `work_band`, `send_from_box`).

use crate::app::chat::composer::Hints;
use crate::app::chat::list::{AMBER, CROSS, Look, clipped, glyph, quote_into};
use crate::app::chat::mini_agents::pressable;
use crate::app::chat::todos::{todo_band, todo_rows};
use crate::app::ui::agents::{AgentRow, AgentState};
use crate::prelude::*;

/// The panel's size at most and the gap it keeps from the window.
pub(crate) const WIDTH: f32 = 340.0;
pub(crate) const HEIGHT: f32 = 600.0;
const HEAD: f32 = 50.0;

/// What the conversation's widgets ask for; applied after the frame (`conv_apply`).
#[derive(Default)]
pub(crate) struct ConvOut {
    pub(crate) fold: Option<String>,
    pub(crate) cite: Option<String>,
    pub(crate) earlier: bool,
    pub(crate) unqueue: bool,
    /// Enviar agora on a queued message.
    pub(crate) send_now: bool,
    /// The provider picked before the first message: the chat and the agent's program.
    pub(crate) provider: Option<(String, String)>,
}

#[derive(Default)]
pub(crate) struct Mini {
    /// The pill is on: a conversation was left, and it stays until dismissed.
    pub(crate) on: bool,
    /// The panel is open (else the pill).
    pub(crate) open: bool,
    was_chat: bool,
    /// How many messages the person has seen; more than that is news.
    seen: usize,
    /// While the header is dragged: the panel's top left from the area's.
    drag: Option<Vec2>,
    /// While the pill is dragged: how far it went.
    pill_drag: Vec2,
    /// The pill's size as drawn last frame (its name and state set it), to keep all of it in the canvas.
    pill_size: Option<Vec2>,
    /// The panel as painted last frame, for the keys and the drops.
    pub(crate) rect: Option<Rect>,
    footer: f32,
    focus: bool,
    /// The panel is being drawn in its own window (chat/mini_window.rs), filling it.
    pub(crate) window: bool,
    /// The island as painted while its conversation draws the chat's chips: their menus stay in it
    /// (`footer::menu_height`).
    pub(crate) island_rect: Option<Rect>,
    /// Where its window opened: the window is built with it for as long as it is open (a builder that
    /// followed the window would fight the system's move and resize).
    pub(crate) opened_at: Option<[f32; 4]>,
    /// The pill's window: where it opened (kept while it shows, as `opened_at`).
    pub(crate) pill_opened_at: Option<Pos2>,
    /// The panel's and the pill's windows on their way onto the screen without Windows' border, square corners
    /// and fade (voice/popup.rs `plain::reveal`): shown from 1, whole at 3.
    pub(crate) plain: u8,
    pub(crate) pill_plain: u8,
    /// The pass each window was last shown in: not in the one before, it is a new window.
    pub(crate) panel_pass: u64,
    pill_pass: u64,
}

/// Where the pill (`size`) puts its top right for `at`: all of it inside the canvas, 4 in from the edges.
pub(crate) fn pill_place(area: Rect, at: Pos2, size: Vec2) -> Pos2 {
    let (x, y) = (area.left() + size.x + 4.0, area.bottom() - size.y - 4.0);

    Pos2::new(at.x.clamp(x.min(area.right() - 4.0), area.right() - 4.0), at.y.clamp(area.top() + 4.0, y.max(area.top() + 4.0)))
}

/// The panel's size in `area`: 340 × 600 at most, 24 in from the sides and 68 from the top and bottom.
pub(crate) fn mini_size(area: Rect) -> Vec2 {
    Vec2::new(WIDTH.min(area.width() - 24.0), HEIGHT.min(area.height() - 68.0)).max(Vec2::splat(0.0))
}

/// The panel in `area`: at `at` from its top left, else top right; never out of the area.
pub(crate) fn mini_place(area: Rect, size: Vec2, at: Option<Vec2>) -> Rect {
    let min = match at {
        Some(at) => area.min + at,
        None => Pos2::new(area.right() - 12.0 - size.x, area.top() + 56.0),
    };

    let most = (area.max - size).max(area.min);

    Rect::from_min_size(Pos2::new(min.x.clamp(area.min.x, most.x), min.y.clamp(area.min.y, most.y)), size)
}

/// Whether a window shown each pass from `last` on is new this pass (not shown in the one before).
pub(crate) fn fresh(ctx: &Context, last: &mut u64) -> bool {
    // counted from 1: 0 is never shown
    let pass = ctx.cumulative_pass_nr() + 1;
    let new = *last == 0 || *last + 1 < pass;

    *last = pass;
    new
}

/// Around the pill in its own window: room for its shadow.
const PILL_MARGIN: f32 = 20.0;

/// The pill drawn at the cursor: the agent's mascot and a small ×; "Precisa de você" beside it while it waits on
/// the person (its name and state are the panel's). Its response (click, drag) and whether the × was clicked.
fn pill_body(ui: &mut egui::Ui, row: &AgentRow, color: Color32, look: &Look, time: f64, unread: bool, tip: Option<&str>) -> (egui::Response, bool) {
    let p = ui.painter().clone();
    let needs = row.state == AgentState::Waiting;
    let note = needs.then(|| p.layout_no_wrap("Precisa de você".into(), FontId::proportional(13.0), AMBER));
    let claude = crate::app::mascot::claude(&row.spec);
    let icon_w = if claude { 34.0 } else { 22.0 };
    let note_w = note.as_ref().map_or(0.0, |g| g.size().x + 8.0);
    let size = Vec2::new(10.0 + icon_w + note_w + 4.0 + 16.0 + 6.0, if claude { 44.0 } else { 40.0 });
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let cursor = if response.dragged() { CursorIcon::Grabbing } else { CursorIcon::PointingHand };
    // the pill's own window has no room around it for a tip: it would show cut
    let response = response.on_hover_cursor(cursor);
    let response = if let Some(tip) = tip { response.tip(tip) } else { response };

    ui.painter().add(egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(70) }.as_shape(rect, 20));
    ui.painter().rect_filled(rect, 20, if response.hovered() { look.surface } else { look.bg });
    ui.painter().rect_stroke(rect, 20, Stroke::new(1.0, if needs { AMBER } else { look.line }), StrokeKind::Inside);
    let icon = Pos2::new(rect.left() + 10.0 + icon_w / 2.0, rect.center().y);

    if claude {
        // Claude's mascot: thinking while it works, happy with news, waiting with its sign
        let state = match row.state {
            AgentState::Working(_) | AgentState::Waiting => MagoState::from_agent(row.state, time),
            _ if unread => MagoState::Done,
            _ => MagoState::Idle,
        };

        paint_agent_mago(ui.painter(), &format!("{}-pill", row.id), color, icon, 40.0, state, time);
    } else if matches!(row.state, AgentState::Working(_)) {
        crate::app::chat::thinking::spinner(ui.painter(), icon, 18.0, crate::app::chat::thinking::CLAUDE, time);
    } else {
        ui.painter().circle_filled(icon, 11.0, look.raised);
        let initial = row.spec.label().chars().next().unwrap_or('?').to_uppercase().to_string();

        ui.painter().text(icon, egui::Align2::CENTER_CENTER, initial, FontId::proportional(13.0), look.text);
    }

    if unread || needs {
        ui.painter().circle(icon + Vec2::new(10.0, -10.0), 5.0, AMBER, Stroke::new(2.0, look.bg));
    }

    if let Some(note) = note {
        ui.painter().galley(Pos2::new(rect.left() + 10.0 + icon_w + 8.0, rect.center().y - note.size().y / 2.0), note, AMBER);
    }

    let close = Rect::from_center_size(Pos2::new(rect.right() - 14.0, rect.center().y), Vec2::splat(16.0));
    let hit = ui.interact(close, ui.scope_id().with("mini_dismiss"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let hit = if tip.is_some() { hit.tip("Dispensar") } else { hit };

    glyph(ui.painter(), close.center(), 10.0, 2.0, if hit.hovered() { look.text } else { look.muted }, CROSS);
    (response, hit.clicked())
}

fn status(state: &AgentState, unread: bool) -> &'static str {
    match state {
        AgentState::Working(_) => "Trabalhando…",
        AgentState::Waiting => "Aguardando você",
        _ if unread => "Nova resposta",
        AgentState::Ended => "Encerrado",
        _ => "Pronto",
    }
}

impl DrawingApp {
    /// What other agents asked this one over the bridge: (prompt, who asked).
    pub(crate) fn asked_of(&self) -> Vec<(String, String)> {
        match (&self.bridge, &self.chat_agent) {
            (Some(bridge), Some(id)) => {
                locked(&bridge.shared).asked.iter().filter(|(to, ..)| to == id).map(|(_, prompt, who)| (prompt.clone(), who.clone())).collect()
            }
            _ => Vec::new(),
        }
    }

    fn talk_len(&self, id: &str) -> usize {
        self.transcripts.get(id).map_or(0, |t| t.items.len())
    }

    /// The window below the title bar and beside the sidebar: where the mini chat lives.
    fn mini_area(&self, ctx: &Context) -> Rect {
        let r = ctx.content_rect();

        Rect::from_min_max(Pos2::new(r.min.x + self.sidebar_width(), r.min.y + TITLE_BAR), r.max)
    }

    /// The pill's click, the header's expand and the MCP: open or fold the panel.
    pub(crate) fn mini_set(&mut self, open: bool) {
        self.mini.open = open;
        self.mini.focus = open;
        self.mini.on |= open;

        if open {
            self.mini.seen = self.chat_agent.as_deref().map_or(0, |id| self.talk_len(id));
        }
    }

    /// Whether the mini chat takes dropped files and pasted pictures: open, with the pointer over it
    /// or its box focused.
    pub(crate) fn mini_takes_files(&self, ctx: &Context) -> bool {
        let Some(rect) = self.mini.rect.filter(|_| self.mini.open && !self.chat_open) else { return false };

        ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| rect.contains(p)) || ctx.memory(|m| m.has_focus(egui::Id::unique("chat_draft")))
    }

    /// Esc, Interromper: the agent stops what it does.
    pub(crate) fn interrupt_agent(&mut self) {
        if let Some(id) = self.chat_agent.clone().filter(|id| self.is_chat(id)) {
            self.chat_stop(&id);
        } else if let Some(Ok(session)) = self.chat_agent.as_ref().and_then(|id| self.terminals.get(id)) {
            session.handle.write(vec![0x1b]);
        }
    }

    /// The words of the box go to the agent `id`: a chat runs them (a local command or the agent),
    /// a terminal waiting on a menu queues them. Refused (its claude left): they stay in the box.
    pub(crate) fn send_from_box(&mut self, ctx: &Context, id: &str, text: String) {
        // the pictures above the box go first, as the paths Claude Code reads
        let prompt = self.attached_prompt(&text);

        // a session outside the app: to its terminal (maestro/message.rs); refused, the words stay with why
        if id.starts_with(crate::app::maestro::outside::PILL_PREFIX) {
            match self.outside_message(id, &prompt) {
                Ok(delivery) => {
                    self.chat_pics.get_mut().attached.clear();
                    self.toast(delivery.notice());
                }
                Err(why) => {
                    self.chat_draft = text;
                    self.toast(why);
                }
            }

            return;
        }

        if self.is_chat(id) {
            if self.chat_submit(ctx, id, &text, &prompt) {
                self.chat_pics.get_mut().attached.clear();
            } else {
                self.chat_draft = text;
            }
        } else if self.agent_state(id) == AgentState::Waiting {
            self.queue_message(id, prompt);
            self.chat_pics.get_mut().attached.clear();
        } else if self.send_prompt(id, &prompt) {
            self.chat_pics.get_mut().attached.clear();
        } else {
            self.chat_draft = text;
        }
    }

    /// Citar, the folded runs, Mostrar mensagens anteriores and Editar of a conversation drawn.
    pub(crate) fn conv_apply(&mut self, ctx: &Context, out: ConvOut, draft_id: egui::Id) {
        // Citar: the words go into the box as a quote, the box takes the keys
        if let Some(text) = out.cite {
            quote_into(&mut self.chat_draft, &text);
            ctx.memory_mut(|m| m.request_focus(draft_id));
        }

        // a run or a step opened or shut: the row clicked stays where it is while it eases (chat/follow.rs)
        if let Some(key) = out.fold {
            if let Some(id) = &self.chat_agent {
                crate::app::chat::follow::hold_scroll(ctx, id);
            }

            if !self.chat_unfolded.remove(&key) {
                self.chat_unfolded.insert(key);
            }
        }

        // one more page of this conversation
        if out.earlier
            && let Some(id) = self.chat_agent.clone()
        {
            let pages = if self.chat_earlier.0 == id { self.chat_earlier.1 + 1 } else { 1 };

            self.chat_earlier = (id, pages);
        }

        if let Some((id, agent)) = out.provider
            && let Err(e) = self.chat_switch_agent(&id, &agent)
        {
            self.toast(e);
        }

        // Editar: what was queued goes back into the box
        if out.unqueue
            && let Some(id) = self.chat_agent.clone()
        {
            self.unqueue(&id);
        }

        // Enviar agora: it goes without waiting for the agent (chat/queue.rs)
        if out.send_now
            && let Some(id) = self.chat_agent.clone()
            && let Err(why) = self.send_queued_now(&id)
        {
            self.toast(why);
        }
    }

    /// Every frame: the pill (or the panel) over the canvas while a conversation was left open.
    pub(crate) fn mini_chat_ui(&mut self, ctx: &Context) {
        // on the Mac with the chat in SwiftUI: no egui mini chat, only what SwiftUI sent that needs the frame (chat/native.rs)
        #[cfg(target_os = "macos")]
        if crate::app::native::enabled("chat") {
            return self.native_chat_frame(ctx);
        }

        if !self.mini.open {
            self.mini.opened_at = None;
        }

        let left = self.mini.was_chat && !self.chat_open;

        self.mini.was_chat = self.chat_open;

        if self.chat_open {
            self.mini.open = false;
            self.mini.rect = None;

            return;
        }

        let Some(id) = self.chat_agent.clone() else { return };

        if left && self.talk_len(&id) > 0 {
            self.mini.on = true;
            self.mini.seen = self.talk_len(&id);
        }

        let rows = self.agent_rows();
        let row = rows.iter().find(|r| r.id == id);

        // with the island on, the conversation left open is in the island: no pill of its own (the panel still opens on demand)
        let Some(row) = row.filter(|_| self.mini.on && !self.floors_ui.fx.engaged && (self.mini.open || !self.prefs.island)) else {
            self.mini.rect = None;

            return;
        };

        self.refresh_transcript();

        // a picture open covers the screen, whatever is under it
        if self.image_viewer(ctx, row.spec.label()) {
            return;
        }

        let (c, dark) = (self.colors(), self.dark());
        let look = Look::new(dark, &c);
        let time = ctx.input(|i| i.time);
        let working = matches!(row.state, AgentState::Working(_));

        if (working || row.state == AgentState::Waiting) && ctx.input(|i| i.viewport().visible()) != Some(false) {
            ctx.request_repaint_after(crate::app::update::AMBIENT);
        }

        let unread = !self.mini.open && !working && self.talk_len(&id) > self.mini.seen;
        let area = self.mini_area(ctx);

        if self.mini.open && ctx.embed_viewports() {
            // no windows of its own here (tests, a backend without them): over the canvas
            self.mini_panel(ctx, row, area, &look, &c, time);
        } else if self.mini.open {
            self.mini_window(ctx, row, &look, &c, time);
        } else if ctx.embed_viewports() {
            self.mini.rect = None;
            self.mini_pill(ctx, row, area, &look, time, unread);
        } else {
            self.mini.rect = None;
            self.mini_pill_window(ctx, row, &look, time, unread);
        }

        if !(self.mini.on && !self.mini.open) {
            self.mini.pill_opened_at = None;
        }
    }

    /// The pill in a window of its own, over every other window: dragged anywhere on the screen, out of the app's too.
    fn mini_pill_window(&mut self, ctx: &Context, row: &AgentRow, look: &Look, time: f64, unread: bool) {
        let pill = self.mini.pill_size.unwrap_or(Vec2::new(220.0, 44.0));
        let size = pill + Vec2::splat(2.0 * PILL_MARGIN);
        let saved = self.prefs.mini_pill_window;

        let at = *self.mini.pill_opened_at.get_or_insert_with(|| match saved {
            Some([x, y]) => Pos2::new(x, y),
            None => {
                // the first time: the app's top right, where the pill sat on the canvas
                let app = ctx.input(|i| i.viewport().outer_rect).unwrap_or(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0)));

                Pos2::new(app.right() - size.x - 4.0, app.top() + 70.0).round()
            }
        });

        // made again (the pill back after the panel), the window has the system's glass frame again
        if fresh(ctx, &mut self.mini.pill_pass) {
            self.mini.pill_plain = 0;
        }

        let builder = egui::ViewportBuilder::default()
            .with_title("Mini chat · pílula")
            .with_transparent(true)
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_active(false)
            // shown once the system's frame is off it (`plain::reveal`): no glass square for a frame
            .with_visible(!cfg!(windows) || self.mini.pill_plain > 0)
            .with_position(at)
            .with_inner_size(size);

        let id = egui::ViewportId::from_hash_of("mini_pill_window");
        let color = self.agent_color(&row.id);

        let (open, dismiss, pill_size, placed) = ctx.show_viewport_immediate(id, builder, |ui, _| {
            let inner = ui.max_rect().shrink(PILL_MARGIN);
            let (response, dismiss) = ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| pill_body(ui, row, color, look, time, unread, None)).inner;

            // the system moves the window: out of the app's, anywhere on the screen
            if response.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }

            let placed = ui.ctx().input(|i| i.viewport().outer_rect).map(|r| r.min);

            (response.clicked() && !dismiss, dismiss, response.rect.size(), placed)
        });

        #[cfg(windows)]
        if self.mini.pill_plain < 3 {
            crate::app::voice::popup::plain::reveal("Mini chat · pílula", &mut self.mini.pill_plain);
            ctx.request_repaint();
        }

        self.mini.pill_size = Some(pill_size);

        if let Some(p) = placed.filter(|p| self.prefs.mini_pill_window != Some([p.x, p.y])) {
            self.prefs.mini_pill_window = Some([p.x, p.y]);
        }

        if dismiss {
            self.mini.on = false;
        } else if open {
            // the panel opens where the pill is (another monitor too), its top right on the pill's, its size as last left
            if let Some(p) = placed {
                let [_, _, w, h] = self.prefs.mini_chat_window.unwrap_or([0.0, 0.0, WIDTH, HEIGHT]);
                let pill = Rect::from_min_size(p + Vec2::splat(PILL_MARGIN), pill_size);
                let r = panel_place(pill, Vec2::new(w, h), screen_work(ctx, pill.center()));

                self.mini.opened_at = Some([r.left().round(), r.top().round(), r.width().round(), r.height().round()]);
            }

            self.mini_set(true);
        }
    }

    /// The pill: the agent, what it does (the spinner, or a dot when news came), a × to dismiss.
    fn mini_pill(&mut self, ctx: &Context, row: &AgentRow, area: Rect, look: &Look, time: f64, unread: bool) {
        let (mut open, mut dismiss, mut moved, mut stopped, mut pill_size) = (false, false, Vec2::ZERO, false, None);
        // where it was left (dragged anywhere over the canvas), kept inside the canvas
        let saved = self.prefs.mini_pill_at.map(|[x, y]| area.min + Vec2::new(x, y) + self.mini.pill_drag);
        let pill = self.mini.pill_size.unwrap_or(Vec2::new(220.0, 44.0));
        let anchor = pill_place(area, saved.unwrap_or(Pos2::new(area.right() - 12.0, area.top() + 56.0) + self.mini.pill_drag), pill);
        let color = self.agent_color(&row.id);

        egui::Area::new(egui::Id::unique("mini_pill")).order(egui::Order::Foreground).pivot(egui::Align2::RIGHT_TOP).fixed_pos(anchor).show(ctx, |ui| {
            let (response, hit) = pill_body(
                ui,
                row,
                color,
                look,
                time,
                unread,
                Some(&format!("{} · {} · abrir o chat em miniatura (arraste para mudar de lugar)", row.spec.label(), status(&row.state, unread))),
            );

            pill_size = Some(response.rect.size());

            if response.dragged() {
                moved = response.drag_delta();
            }

            stopped = response.drag_stopped();
            dismiss = hit;
            open = response.clicked() && !dismiss;
        });

        self.mini.pill_size = pill_size;
        // the drag goes no further than the pill can: back the other way, it turns at once
        self.mini.pill_drag += pill_place(area, anchor + moved, pill) - anchor;

        if stopped {
            let at = pill_place(area, anchor + moved, pill) - area.min;

            self.prefs.mini_pill_at = Some([at.x, at.y]);
            self.mini.pill_drag = Vec2::ZERO;
        }

        if dismiss {
            self.mini.on = false;
        } else if open {
            self.mini_set(true);
        }
    }

    /// The panel: header (close, agent and state, expand), the conversation, the band, the box.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mini_panel(&mut self, ctx: &Context, row: &AgentRow, area: Rect, look: &Look, c: &UiColors, time: f64) {
        let id = row.id.clone();

        self.mini.seen = self.talk_len(&id);
        let window = self.mini.window;
        let size = if window { area.size() } else { mini_size(area) };
        let saved = self.prefs.mini_chat_at.map(|[x, y]| Vec2::new(x, y));
        let rect = if window { area } else { mini_place(area, size, self.mini.drag.or(saved)) };
        // its own window is see-through: the same round corners there
        let radius = 18;

        self.mini.rect = Some(rect);
        let draft_id = egui::Id::unique("chat_draft");
        // the box's menu of / commands; with it open, Esc and the arrows are its
        let slash = self.slash_entries();
        let focused = ctx.memory(|m| m.has_focus(draft_id));
        // egui drops the focus of the box at Esc before this frame runs: it had it a frame ago
        let had = ctx.memory(|m| m.had_focus_last_frame(draft_id));
        let menu_keys = slash.is_some() && (focused || had);
        let over = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| rect.contains(p));

        // the mini chat's own window has its own keys (chat/autoscroll.rs)
        crate::app::chat::autoscroll::stop_autoscroll(ctx);

        let esc = !menu_keys
            && !egui::Popup::is_any_open(ctx)
            && !self.dialog_open()
            && (focused || had || over)
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));

        let mut draft = std::mem::take(&mut self.chat_draft);
        let swallow = slash.as_ref().is_some_and(|entries| self.slash_keys(ctx, &mut draft, entries, draft_id));

        // with no menu, Tab does nothing in the box (lock_focus would type a tab)
        if slash.is_none() && focused {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
        }

        // the area is hidden on its first frame: the request is repeated until the box has the focus
        if self.mini.focus {
            self.mini.focus = !focused;
            ctx.memory_mut(|m| m.request_focus(draft_id));
        }

        let transcript = self.transcripts.get(&id);
        let talks = transcript.is_some_and(|t| !t.items.is_empty());
        let (waiting, only_chat) = (row.state == AgentState::Waiting, self.is_chat(&id) || row.spec.chat);
        let asked = self.asked_of();
        let cap = 140f32.min(rect.height() * 0.3);
        let hint = "Escreva uma mensagem…".to_string();
        let (mut close, mut expand, mut interrupt, mut attach, mut send) = (esc, false, false, false, None);
        let mut moved = None;
        let mut stopped = false;
        let mut conv = ConvOut::default();
        let mut slash_pick = None;
        let mut footer = self.mini.footer;
        let (mut dictate, mut voice, mut footer_act) = (false, (false, false, false), None);
        let mut switch = None;

        egui::Area::new(egui::Id::unique("mini_chat")).order(egui::Order::Foreground).fixed_pos(rect.min).constrain(false).show(ctx, |ui| {
            if !window {
                ui.painter().add(egui::epaint::Shadow { offset: [0, 10], blur: 32, spread: 0, color: Color32::from_black_alpha(90) }.as_shape(rect, 18));
            }

            ui.painter().rect_filled(rect, radius, look.bg);
            ui.painter().rect_stroke(rect, radius, Stroke::new(1.0, look.line), StrokeKind::Inside);
            // the whole panel is the panel's: a click in it never reaches the canvas
            ui.allocate_rect(rect, Sense::click_and_drag());
            let head = Rect::from_min_size(rect.min, Vec2::new(rect.width(), HEAD));
            let cy = head.center().y;
            // the arrow, like a title bar: Grab is the four-way Move cursor on Windows
            let grip = ui.interact(head, ui.scope_id().with("mini_grip"), Sense::drag());

            if window && grip.drag_started() {
                // its window goes where the system takes it
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            } else if !window && grip.dragged() {
                moved = Some(mini_place(area, size, Some(rect.min - area.min + grip.drag_delta())).min - area.min);
            }

            stopped = grip.drag_stopped();
            // the header's buttons take their press (the grip under them would move the window), and in the island no
            // tip covers the conversation under them
            let tip = |hit: egui::Response, text: &str| hit.tip(text);
            // close, at the left like the reference's panels
            let x = Rect::from_center_size(Pos2::new(rect.left() + 24.0, cy), Vec2::splat(22.0));
            let hit = tip(pressable(ui, x, ui.scope_id().with("mini_close"), "Recolher"), "Recolher (Esc)");

            ui.painter().circle_filled(x.center(), 10.0, if hit.hovered() { look.selected } else { look.raised });
            glyph(ui.painter(), x.center(), 13.0, 2.2, look.text, CROSS);
            close |= hit.clicked();
            // expand, at the right
            let big = Rect::from_center_size(Pos2::new(rect.right() - 24.0, cy), Vec2::splat(28.0));
            let hit = tip(pressable(ui, big, ui.scope_id().with("mini_expand"), "Abrir em tela cheia"), "Abrir em tela cheia (⌘1)");

            if hit.hovered() {
                ui.painter().rect_filled(big, 8, look.raised);
            }

            crate::app::ui::icons::paint_icon(ui.painter(), crate::app::ui::icons::Icon::Expand, big.center(), look.text);
            expand = hit.clicked();
            // the Maestro's agents, or the way back to it (mini_agents.rs)
            let room;

            (switch, room) = self.mini_agents(ui, row, big.left() - 2.0, cy, look, time);
            // who and how; the Maestro's chat with its crown
            let left = rect.left() + 46.0;
            let maestro = self.is_chat(&id) && row.spec.maestro;
            let crown = if maestro { 16.0 } else { 0.0 };
            let name = clipped(ui.painter(), self.chat_short_name(row), FontId::proportional(14.0), look.text, big.left() - left - 8.0 - room - crown);
            // one line: the name alone, without a state under it
            let top = cy - name.size().y / 2.0;
            let name_w = name.size().x;

            ui.painter().galley(Pos2::new(left + 1.0 / ui.painter().pixels_per_point(), top), name.clone(), look.text);
            ui.painter().galley(Pos2::new(left, top), name, look.text);

            if maestro {
                crate::app::ui::maestro_crown(ui.painter(), Pos2::new(left + name_w + 10.0, cy), 0.75, AMBER);
            }

            ui.painter().hline(rect.left() + 12.0..=rect.right() - 12.0, head.bottom(), Stroke::new(1.0, look.line));
            // the conversation and the box
            let body = Rect::from_min_max(Pos2::new(rect.left() + 10.0, head.bottom() + 2.0), Pos2::new(rect.right() - 10.0, rect.bottom() - 10.0));
            let width = body.width() - 4.0;

            ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
                ui.set_max_width(width);
                let footer_height = if self.mini.footer > 0.0 { self.mini.footer } else { 70.0 };

                ui.spacing_mut().scroll = crate::app::ui::scroll_style();
                let scroll = egui::ScrollArea::vertical().id_salt("mini_scroll").auto_shrink(false).max_height(ui.available_height() - footer_height);
                let mark = crate::app::chat::follow::talk_mark(transcript);

                crate::app::chat::follow::follow_scroll(ui, scroll, &row.id, "mini", mark, |ui| {
                    self.conversation(ui, row, transcript, talks, only_chat, waiting, &asked, None, width, look, c, true, time, &mut conv)
                });

                let top = ui.cursor().top();

                ui.add_space(6.0);

                // the plan in what the box and the work band leave of the panel (chat/todos.rs)
                let rows = todo_rows(body.height() - if working_now(row) { 166.0 } else { 104.0 });

                if todo_band(ui, transcript.map_or(&[], |transcript| &transcript.todos), working_now(row), rows, look, time) {
                    ui.add_space(6.0);
                }

                if working_now(row) {
                    interrupt |= self.work_band(ui, row, transcript, look, true, time);
                    ui.add_space(6.0);
                }

                if self.person_asked(&row.id) {
                    let id = row.id.clone();

                    self.decide_card(ui, &id, look, time);
                    ui.add_space(6.0);
                }

                // the big chat's card, without the line of keys under it
                let card = self.composer(ui, &mut draft, draft_id, &hint, width, cap, swallow, look, c, Hints::None, time);
                let r = card.rect;

                if let Some(entries) = &slash {
                    slash_pick = self.slash_menu_ui(ctx, entries, Pos2::new(r.left(), r.top() - 6.0), r.width(), look);
                }

                (attach, dictate, voice, footer_act) = (card.attach, card.dictate, card.voice, card.footer);

                if card.send {
                    send = Some(std::mem::take(&mut draft).trim_end().to_string());
                }

                footer = ui.cursor().top() - top;
            });

            if window {
                crate::app::chat::mini_window::resize_edges(ui, rect);
            }
        });

        self.chat_draft = draft;

        if let Some(at) = moved {
            self.mini.drag = Some(at);
        }

        if stopped && let Some(at) = self.mini.drag.take() {
            self.prefs.mini_chat_at = Some([at.x, at.y]);
        }

        if (footer - self.mini.footer).abs() > 0.5 {
            ctx.request_repaint();
        }

        self.mini.footer = footer;
        self.conv_apply(ctx, conv, draft_id);

        if let Some(name) = slash_pick {
            crate::app::chat::commands::complete_into(ctx, &mut self.chat_draft, &name, draft_id);
        }

        if crate::app::chat::commands::take_login_ask(ctx) && self.is_chat(&id) {
            self.chat_submit(ctx, &id, "/login", "/login");
        }

        if crate::app::chat::commands::take_retry_ask(ctx) && self.is_chat(&id) {
            self.chat_retry(ctx, &id);
        }

        if attach {
            self.chat_attach_pick(ctx);
        }

        if interrupt {
            self.interrupt_agent();
        }

        if dictate {
            self.dictate_toggle();
        }

        if voice.0 {
            self.voice_toggle();
        }

        if voice.1 {
            self.voice_mute();
        }

        if voice.2 {
            self.voice_speakers();
        }

        if let Some(act) = footer_act {
            self.chat_footer_act(act);
        }

        if let Some(text) = send {
            self.send_from_box(ctx, &id, text);
        }

        if let Some(other) = switch {
            // another chat in the same panel: the Maestro's agent, or back to the Maestro
            self.chat_agent = Some(other);
            self.mini_set(true);
        } else if expand {
            self.mini.open = false;
            self.chat_agent = Some(id);
            self.show_chat();
            // the app's window comes up with it, minimized, behind others or hidden in the background
            self.raise_window = true;
        } else if close {
            self.mini.open = false;
        }
    }
}

fn working_now(row: &AgentRow) -> bool {
    matches!(row.state, AgentState::Working(_))
}

/// Where the panel opens from the pill (on the screen, in points): its top right on the pill's,
/// going down; left-aligned when that runs off the left, upward when it runs off the bottom, and
/// always within `work` (the monitor less the taskbar), smaller if it must.
pub(crate) fn panel_place(pill: Rect, size: Vec2, work: Rect) -> Rect {
    let size = size.min(work.size());
    let left = if pill.right() - size.x >= work.left() { pill.right() - size.x } else { pill.left() };
    let top = if pill.top() + size.y <= work.bottom() { pill.top() } else { pill.bottom() - size.y };
    let left = left.clamp(work.left(), work.right() - size.x);
    let top = top.clamp(work.top(), work.bottom() - size.y);

    Rect::from_min_size(Pos2::new(left, top), size)
}

/// The usable part of the screen around `at` (points): the monitor's work area on Windows, the screen less its Dock on
/// macOS (`island::macos::work_at`), the desktop's less its
/// panels on X11 (on the monitor), else the monitor's size from the origin; unknown, anywhere.
pub(crate) fn screen_work(ctx: &Context, at: Pos2) -> Rect {
    let scale = ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0);

    #[cfg(windows)]
    if let Some([l, t, r, b]) = crate::app::voice::popup::plain::work_area((at.x * scale) as i32, (at.y * scale) as i32) {
        return Rect::from_min_max(Pos2::new(l as f32, t as f32) / scale, Pos2::new(r as f32, b as f32) / scale);
    }

    #[cfg(target_os = "macos")]
    if let Some(work) = crate::app::island::macos::work_at(at) {
        return work;
    }

    // X11: the monitor it is on (GNOME's top bar and dock only on theirs), not the first one's from the corner
    #[cfg(target_os = "linux")]
    if crate::app::island::x11::active() {
        let pixels = |value: i32| value as f32 / scale;

        let works: Vec<Rect> = crate::app::island::x11::monitor_works()
            .iter()
            .map(|&[l, t, r, b]| Rect::from_min_max(Pos2::new(pixels(l), pixels(t)), Pos2::new(pixels(r), pixels(b))))
            .collect();

        if let Some(work) = work_at(&works, at) {
            return work;
        }
    }

    let _ = (at, scale);

    ctx.input(|i| i.viewport().monitor_size).map_or(Rect::EVERYTHING, |s| Rect::from_min_size(Pos2::ZERO, s))
}

/// Of the monitors' work areas (`works`), the one `at` is on, else the nearest: a place saved on a monitor that is gone,
/// or off them all, comes back onto one. Only X11 and macOS list the monitors' work areas (and the tests).
#[cfg(any(target_os = "linux", target_os = "macos", test))]
pub(crate) fn work_at(works: &[Rect], at: Pos2) -> Option<Rect> {
    works.iter().copied().filter(|work| work.is_positive()).min_by(|a, b| a.distance_sq_to_pos(at).total_cmp(&b.distance_sq_to_pos(at)))
}
