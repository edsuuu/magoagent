//! In the chat's box, under the words: the chat's folder and permission as chips, its model and
//! effort as one button, each changing it for the next message. The model's chip opens a menu like the desktop app's: the
//! models with what each is for and their number keys, Esforço, and Mais modelos for the older
//! ones. The chips show what the agent really runs: its own default model and effort (Claude
//! Code's settings.json, Codex's config.toml) until the chat picks others; Codex's models are
//! the ones its own cache lists.

use crate::app::chat::direct::{CHAT_MODES, Chat, chat_name, folder_label, no_folder};
use crate::app::chat::list::{CHECK, DOWN, Look, glyph};
use crate::prelude::*;
use std::sync::OnceLock;

/// A model or an effort: what the agent is told, what the menu shows, and what it is for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Choice {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) note: String,
}

fn choice(id: &str, name: &str, note: &str) -> Choice {
    Choice { id: id.into(), name: name.into(), note: note.into() }
}

/// What the CLI says a model is for, in Portuguese when it is one of its usual lines.
fn note_pt(note: &str) -> String {
    match note {
        "Best for everyday, complex tasks" => "O melhor para o dia a dia e tarefas complexas",
        "Most capable for your hardest and longest-running tasks" => "O mais capaz, para as tarefas mais difíceis e longas",
        "Efficient for routine tasks" => "Eficiente para tarefas de rotina",
        "Fastest for quick answers" => "O mais rápido, para respostas rápidas",
        other => other,
    }
    .to_string()
}

/// Claude's models as Claude Code lists them (cli_models.rs): a new model comes with a new Claude Code, not a
/// new MagoAgent. The fixed lists below only when it has not answered yet, ever. The one a session says it runs
/// (`ran_model`, named by `pretty`) shows even when it is in neither.
fn claude_models() -> Vec<Choice> {
    let (now, _) = crate::app::chat::cli_models::split(&crate::app::chat::cli_models::claude_cli_models());

    if now.is_empty() { fixed_claude_models() } else { now.into_iter().map(|(id, name, note, _)| choice(&id, &name, &note_pt(&note))).collect() }
}

fn claude_more() -> Vec<Choice> {
    let models = crate::app::chat::cli_models::claude_cli_models();

    if models.is_empty() {
        return fixed_claude_more();
    }

    crate::app::chat::cli_models::split(&models).1.into_iter().map(|(id, name, _, _)| choice(&id, &name, "")).collect()
}

/// The efforts Claude Code says `model` takes; None when it has not said.
fn claude_efforts(model: &str) -> Option<Vec<String>> {
    let (now, older) = crate::app::chat::cli_models::split(&crate::app::chat::cli_models::claude_cli_models());

    now.into_iter().chain(older).find(|m| m.0 == model).map(|m| m.3).filter(|e| !e.is_empty())
}

/// Claude's models when Claude Code could not say its own (cli_models.rs): the current ones.
fn fixed_claude_models() -> Vec<Choice> {
    vec![
        choice("claude-opus-5-5", "Opus 5.5", "O mais capaz, para trabalho complexo"),
        choice("claude-fable-5-2", "Fable 5.2", "O Fable mais recente"),
        choice("claude-sonnet-5-5", "Sonnet 5.5", "Equilíbrio entre capacidade e velocidade"),
        choice("claude-haiku-5-5", "Haiku 5.5", "O mais rápido, para tarefas simples"),
    ]
}

/// And the older ones.
fn fixed_claude_more() -> Vec<Choice> {
    [
        ("claude-fable-5-1", "Fable 5.1"),
        ("claude-haiku-4-5", "Haiku 4.5"),
        ("claude-sonnet-5", "Sonnet 5"),
        ("claude-opus-5", "Opus 5"),
        ("claude-fable-5", "Fable 5"),
        ("claude-opus-4-8", "Opus 4.8"),
        ("claude-opus-4-7", "Opus 4.7"),
        ("claude-opus-4-6", "Opus 4.6"),
        ("claude-sonnet-4-6", "Sonnet 4.6"),
    ]
    .into_iter()
    .map(|(id, name)| choice(id, name, ""))
    .collect()
}

const EFFORT_NAMES: [(&str, &str); 6] = [("low", "Baixo"), ("medium", "Médio"), ("high", "Alto"), ("xhigh", "Extra"), ("max", "Máx"), ("ultra", "Ultra")];

pub(crate) fn effort_name(id: &str) -> String {
    EFFORT_NAMES.iter().find(|(e, _)| *e == id).map_or_else(|| id.to_string(), |(_, n)| n.to_string())
}

/// Codex's models as its cache (~/.codex/models_cache.json) lists them, in its order, with the
/// efforts each takes; read once.
fn codex_cache() -> &'static Vec<(Choice, Vec<String>)> {
    static CACHE: OnceLock<Vec<(Choice, Vec<String>)>> = OnceLock::new();

    CACHE.get_or_init(|| {
        let path = std::env::home_dir().map(|h| h.join(".codex").join("models_cache.json"));
        let json: Value = path.and_then(|p| read_json(&p)).unwrap_or_default();
        let mut models: Vec<&Value> = json["models"].as_array().map(|a| a.iter().filter(|m| m["visibility"] == "list").collect()).unwrap_or_default();

        models.sort_by_key(|m| m["priority"].as_i64().unwrap_or(99));

        models
            .iter()
            .filter_map(|m| {
                let id = m["slug"].as_str()?;
                let name = m["display_name"].as_str().unwrap_or(id);

                let efforts = m["supported_reasoning_levels"]
                    .as_array()
                    .map(|l| l.iter().filter_map(|e| e["effort"].as_str().map(String::from)).collect())
                    .unwrap_or_default();

                Some((choice(id, name, m["description"].as_str().unwrap_or_default()), efforts))
            })
            .collect()
    })
}

pub(crate) fn models(agent: &str) -> Vec<Choice> {
    if agent != "codex" {
        return claude_models();
    }

    let cached: Vec<Choice> = codex_cache().iter().map(|(c, _)| c.clone()).collect();

    if cached.is_empty() { vec![choice("gpt-5-codex", "GPT-5 Codex", "")] } else { cached }
}

pub(crate) fn more_models(agent: &str) -> Vec<Choice> {
    if agent == "codex" { Vec::new() } else { claude_more() }
}

/// The efforts `model` takes: Codex's cache says per model; Claude's go up to Máx.
pub(crate) fn efforts(agent: &str, model: &str) -> Vec<Choice> {
    let ids: Vec<String> = match agent {
        "codex" => codex_cache()
            .iter()
            .find(|(c, _)| c.id == model)
            .map(|(_, e)| e.clone())
            .filter(|e| !e.is_empty())
            .unwrap_or_else(|| ["low", "medium", "high", "xhigh"].map(String::from).to_vec()),
        _ => claude_efforts(model).unwrap_or_else(|| ["low", "medium", "high", "xhigh", "max"].map(String::from).to_vec()),
    };

    ids.iter().map(|id| choice(id, &effort_name(id), if id == "high" { "Recomendado" } else { "" })).collect()
}

/// The agent's own default model and effort, as its settings say: Claude Code's settings.json
/// (`model`, an alias like "opus[1m]", and the model's `effortLevel`), Codex's config.toml
/// (`model`, `model_reasoning_effort`). ("", "") when it has none.
/// A top-level key of a TOML file (before the first [table]), its quotes off; "" when absent.
fn toml_top(config: &str, key: &str) -> String {
    config
        .lines()
        .take_while(|l| !l.trim_start().starts_with('['))
        .find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().trim_matches('"').to_string()))
        .unwrap_or_default()
}

/// The leave (an index of CHAT_MODES) Claude Code's settings give by `permissions.defaultMode`:
/// bypassPermissions is Bypass, any other is Auto; None when it says nothing.
fn claude_mode(settings: &Value) -> Option<usize> {
    settings["permissions"]["defaultMode"].as_str().map(|m| usize::from(m == "bypassPermissions"))
}

/// Codex's: no approvals and no sandbox is Bypass, any other set is Auto; None when it says nothing.
fn codex_mode(config: &str) -> Option<usize> {
    let (approval, sandbox) = (toml_top(config, "approval_policy"), toml_top(config, "sandbox_mode"));

    (!approval.is_empty() || !sandbox.is_empty()).then(|| usize::from(approval == "never" && sandbox == "danger-full-access"))
}

/// The leave the agent itself defaults to, read now from its settings; None when it has none
/// (then Ajustes says).
pub(crate) fn agent_mode(agent: &str) -> Option<usize> {
    let home = std::env::home_dir().unwrap_or_default();

    if agent == "codex" {
        codex_mode(&fs::read_to_string(home.join(".codex").join("config.toml")).unwrap_or_default())
    } else {
        let settings: Value = read_json(&home.join(".claude").join("settings.json")).unwrap_or_default();

        claude_mode(&settings)
    }
}

pub(crate) fn agent_default(agent: &str) -> (String, String) {
    static FOUND: OnceLock<[(String, String); 2]> = OnceLock::new();

    let found = FOUND.get_or_init(|| {
        let home = std::env::home_dir().unwrap_or_default();
        let settings: Value = read_json(&home.join(".claude").join("settings.json")).unwrap_or_default();
        let claude_model = claude_alias(settings["model"].as_str().unwrap_or_default());

        let claude_effort =
            settings["modelSettings"][&claude_model]["effortLevel"].as_str().or(settings["effortLevel"].as_str()).unwrap_or_default().to_string();

        let config = fs::read_to_string(home.join(".codex").join("config.toml")).unwrap_or_default();
        let top = |key: &str| toml_top(&config, key);

        [(claude_model, claude_effort), (top("model"), top("model_reasoning_effort"))]
    });

    found[(agent == "codex") as usize].clone()
}

/// Claude Code's aliases to the model they run now: "opus[1m]" → claude-opus-5-5.
pub(crate) fn claude_alias(model: &str) -> String {
    let base = model.split('[').next().unwrap_or(model).trim();

    match base {
        "opus" | "default" | "best" => "claude-opus-5-5",
        "sonnet" => "claude-sonnet-5-5",
        "haiku" => "claude-haiku-5-5",
        "fable" => "claude-fable-5-2",
        other => other,
    }
    .to_string()
}

/// The model and effort chat `chat` runs, by the menu's names ("Opus 5.5", "Alto"): its own picks,
/// else the model its session said it runs (`ran`) or its agent's defaults; "" for what isn't known.
pub(crate) fn tuning_names(chat: &Chat, ran: &str) -> (String, String) {
    let (default_model, default_effort) = agent_default(&chat.agent);
    let default_model = if ran.is_empty() { default_model } else { ran.to_string() };
    let model = if chat.model.is_empty() { default_model } else { chat.model.clone() };
    let effort = if chat.effort.is_empty() { default_effort } else { chat.effort.clone() };
    let all: Vec<Choice> = models(&chat.agent).into_iter().chain(more_models(&chat.agent)).collect();

    (if model.is_empty() { model } else { label(&all, &model) }, if effort.is_empty() { effort } else { effort_name(&effort) })
}

/// The name the menu gives `id`; one made from the id when it isn't on the lists (`pretty`).
pub(crate) fn label(list: &[Choice], id: &str) -> String {
    list.iter().find(|c| c.id == id).map_or_else(|| pretty(id), |c| c.name.clone())
}

/// A Claude model's id as a name: "claude-fable-5-2" → "Fable 5.2" (a date at the end left off); other ids as they are.
pub(crate) fn pretty(id: &str) -> String {
    let Some(rest) = id.strip_prefix("claude-") else { return id.to_string() };
    let mut parts = rest.split('-').filter(|p| p.len() < 8);
    let Some(family) = parts.next().filter(|f| f.chars().all(|c| c.is_ascii_alphabetic())) else { return id.to_string() };
    // a family and its version, numbers: anything else is not a model's id to rename
    let version: Vec<&str> = parts.collect();

    if version.is_empty() || !version.iter().all(|v| v.chars().all(|c| c.is_ascii_digit())) {
        return id.to_string();
    }

    format!("{}{} {}", family[..1].to_uppercase(), &family[1..], version.join("."))
}

/// The agent's flags for a model and an effort; none when they are its defaults.
pub(crate) fn tuning_args(agent: &str, model: &str, effort: &str) -> Vec<String> {
    let mut args = Vec::new();

    if !model.is_empty() {
        args.extend([if agent == "codex" { "-m" } else { "--model" }.to_string(), model.to_string()]);
    }

    if !effort.is_empty() {
        if agent == "codex" {
            args.extend(["-c".to_string(), format!("model_reasoning_effort={effort}")]);
        } else {
            args.extend(["--effort".to_string(), effort.to_string()]);
        }
    }

    args
}

/// A row of the menu in the app's menu look (`menu_look::menu_row`): the name, and a check at the right
/// when it is the one.
fn row(ui: &mut egui::Ui, name: &str, on: bool) -> bool {
    use crate::app::ui::menu_look::{ITEM_RADIUS, MENU_TEXT_SIZE, ROW_HEIGHT, ROW_PAD};
    let colors = menu_colors(ui.visuals().dark_mode);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter();

    if response.hovered() {
        painter.rect_filled(rect, ITEM_RADIUS, colors.hover);
    }

    painter.text(Pos2::new(rect.left() + ROW_PAD, rect.center().y), egui::Align2::LEFT_CENTER, name, FontId::proportional(MENU_TEXT_SIZE), colors.text);

    if on {
        paint_icon_scaled(painter, Icon::Check, Pos2::new(rect.right() - ROW_PAD - 7.0, rect.center().y), colors.text, 0.85, 0.0);
    }

    response.clicked()
}

/// A part's title in the menu, small and muted.
fn section(ui: &mut egui::Ui, title: &str, c: &UiColors) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());

    ui.painter().text(
        Pos2::new(rect.left() + crate::app::ui::menu_look::ROW_PAD, rect.center().y + 2.0),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::proportional(12.0),
        c.muted,
    );
}

/// A row that folds a list open under it, its chevron turning; true when clicked.
fn fold(ui: &mut egui::Ui, name: &str, open: bool, c: &UiColors) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter();

    if response.hovered() {
        p.rect_filled(rect, crate::app::ui::menu_look::ITEM_RADIUS, menu_colors(ui.visuals().dark_mode).hover);
    }

    p.text(
        Pos2::new(rect.left() + crate::app::ui::menu_look::ROW_PAD, rect.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        FontId::proportional(crate::app::ui::menu_look::MENU_TEXT_SIZE),
        c.muted,
    );

    let at = Pos2::new(rect.right() - 17.0, rect.center().y);
    let chevron: &[&[(f32, f32)]] = if open { &[&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]] } else { &[&[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)]] };

    glyph(p, at, 12.0, 2.0, c.muted, chevron);
    response.clicked()
}

/// The efforts side by side, the chosen one raised; the one clicked.
fn segments(ui: &mut egui::Ui, list: &[Choice], current: &str, c: &UiColors) -> Option<String> {
    let (track, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
    let track = track.shrink2(Vec2::new(8.0, 2.0));
    let menu = menu_colors(ui.visuals().dark_mode);

    ui.painter().rect_filled(track, 9, menu.hover.gamma_multiply(0.5));
    let w = track.width() / list.len() as f32;
    let mut picked = None;

    for (i, e) in list.iter().enumerate() {
        let cell = Rect::from_min_size(Pos2::new(track.left() + w * i as f32, track.top()), Vec2::new(w, track.height())).shrink(2.0);
        let r = ui.interact(cell, ui.scope_id().with(("effort", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let r = if e.note.is_empty() { r } else { r.tip(e.note.clone()) };
        let on = e.id == current;
        let p = ui.painter();

        if on {
            p.rect_filled(cell, 7, menu.bg);
            p.rect_stroke(cell, 7, Stroke::new(1.0, menu.border), StrokeKind::Inside);
        } else if r.hovered() {
            p.rect_filled(cell, 7, menu.hover);
        }

        p.text(cell.center(), egui::Align2::CENTER_CENTER, &e.name, FontId::proportional(13.0), if on { c.text } else { c.muted });

        if r.clicked() {
            picked = Some(e.id.clone());
        }
    }

    picked
}

/// How tall a chip's menu can be over `chip` in `room` (the island, or the window): the room above it less the menu's
/// frame and its gap from the chip.
pub(crate) fn menu_height(chip: Rect, room: Rect) -> f32 {
    (chip.top() - room.top() - 2.0 * crate::app::ui::menu_look::MENU_PAD - 12.0).max(120.0)
}

/// A chip's menu: over the chip (the chips sit under the conversation, the room is above them), as tall as
/// `menu_height` lets it be, what is past it scrolling; under it, the island's went out of the island's window, cut
/// and out of the click's reach. A click in it leaves it open (egui's menu closed at Mais modelos): a pick closes it.
fn chip_menu(chip: &egui::Response, dark: bool) -> egui::Popup<'_> {
    egui::Popup::menu(chip)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .align(egui::RectAlign::TOP_START)
        .align_alternatives(&[egui::RectAlign::TOP_END])
        .frame(crate::app::ui::menu_look::menu_frame(dark))
}

/// The folder chip's menu, as the reference's: "Pesquisar pastas…" in focus, "Nenhuma pasta" (the app's own,
/// `projects_dir`), the recent ones by name (the favorites first) filtered by what is typed, the chat's own
/// checked, and "Abrir pasta…" (the system's picker).
fn folder_menu(ui: &mut egui::Ui, chip: &egui::Response, cwd: &str, folders: &Folders, c: &UiColors, height: f32) -> Option<FooterAct> {
    let none = crate::file::projects_dir().map(|d| d.display().to_string()).unwrap_or_default();
    let filter_id = chip.id.with("filter");

    if chip.clicked() {
        ui.data_mut(|d| d.remove::<String>(filter_id));
    }

    let mut act = None;
    let dark = ui.visuals().dark_mode;

    chip_menu(chip, dark).show(|ui| {
        // the menu in the look of what its chip is on (a card on the canvas has its own), not the window's
        *ui.visuals_mut() = crate::app::ui::app_visuals(dark);
        ui.set_width(240.0);
        ui.spacing_mut().item_spacing.y = 1.0;
        let mut filter = ui.data(|d| d.get_temp::<String>(filter_id)).unwrap_or_default();

        let field = egui::TextEdit::singleline(&mut filter)
            .hint_text(egui::RichText::new("Pesquisar pastas…").color(c.muted))
            .font(FontId::proportional(14.0))
            .text_color(c.text)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO);

        // the frameless field keeps no margin: its text lines up with the rows' (`ROW_PAD` in)
        let (strip, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
        let field = ui.put(strip.shrink2(Vec2::new(crate::app::ui::menu_look::ROW_PAD, 8.0)), field);

        if chip.clicked() {
            field.request_focus();
        }

        menu_line(ui, c);
        let words = filter.trim().to_lowercase();

        if words.is_empty() && row(ui, "Nenhuma pasta", same_folder(cwd, &none)) {
            act = Some(FooterAct::FolderPick(none.clone()));
        }

        // the chat's own folder first when the recent ones don't have it
        let own = (!folders.choices().iter().any(|(p, _)| same_folder(p, cwd))).then(|| cwd.to_string());

        let found: Vec<String> = own
            .into_iter()
            .chain(folders.choices().into_iter().map(|(path, _)| path))
            .filter(|p| !p.trim().is_empty() && !same_folder(p, &none) && folder_label(p).to_lowercase().contains(&words))
            .collect();

        if words.is_empty() && !found.is_empty() {
            section(ui, "Recente", c);
        }

        // the search, Nenhuma pasta, Recente and Abrir pasta… take about 150 of it
        let list = (height - 150.0).clamp(60.0, 280.0);

        egui::ScrollArea::vertical().max_height(list).min_scrolled_height(list).show(ui, |ui| {
            for path in &found {
                // the row's own click: the scope around it (for the tip) never has one, and a recent folder did nothing
                let picked = ui.scope(|ui| row(ui, &folder_label(path), same_folder(cwd, path)));

                picked.response.tip(path.as_str());

                if picked.inner {
                    act = Some(FooterAct::FolderPick(path.clone()));
                }
            }
        });

        if found.is_empty() && !words.is_empty() {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());

            ui.painter().text(
                Pos2::new(rect.left() + crate::app::ui::menu_look::ROW_PAD, rect.center().y),
                egui::Align2::LEFT_CENTER,
                "Nenhuma pasta encontrada",
                FontId::proportional(13.0),
                c.muted,
            );
        }

        menu_line(ui, c);

        if row(ui, "Abrir pasta…", false) {
            act = Some(FooterAct::Folder);
        }

        if act.is_some() {
            ui.close();
        }

        ui.data_mut(|d| d.insert_temp(filter_id, filter));
    });

    act
}

/// Whether two paths are the same folder, whatever their slashes, a trailing one and (off Linux) their case. The folder
/// chip's words: "Nenhuma pasta" for the app's own, not its name.
pub(crate) fn chip_folder(cwd: &str) -> String {
    if no_folder(cwd) { "Nenhuma pasta".into() } else { folder_label(cwd) }
}

fn same_folder(a: &str, b: &str) -> bool {
    let norm = |p: &str| {
        let p = p.trim().replace('\\', "/").trim_end_matches('/').to_string();

        if cfg!(target_os = "linux") { p } else { p.to_lowercase() }
    };

    !a.trim().is_empty() && norm(a) == norm(b)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FooterAct {
    /// Abrir pasta…: the system's folder picker.
    Folder,
    /// A folder of the menu ("Nenhuma pasta" is the app's own).
    FolderPick(String),
    Model(String),
    Effort(String),
    Mode(usize),
}

impl DrawingApp {
    /// The model chat `id`'s session last said it runs (its stream's init); "" before its first answer.
    pub(crate) fn ran_model(&self, id: &str) -> String {
        self.chat_ctx.info.get(id).and_then(|i| i.init.as_ref()).map(|i| i.model.clone()).unwrap_or_default()
    }
}

/// What picking `id` stores: "" when it is the agent's default (the chat keeps following it).
fn pick(id: &str, default: &str) -> String {
    if id == default { String::new() } else { id.to_string() }
}

impl DrawingApp {
    /// The chips on `row_rect` (the folder and permission from the left, the model and effort at
    /// the right, what fits); what was picked is applied outside the closure (`chat_footer_act`).
    pub(crate) fn chat_footer(&self, ui: &mut egui::Ui, row_rect: Rect, chat: &Chat, look: &Look) -> Option<FooterAct> {
        // the menus' ink, from where their box takes its look (`chip_menu`): the two never part
        let c = UiColors::new(ui.visuals().dark_mode);
        let fixed = chat.session.is_some();
        let (default_model, default_effort) = agent_default(&chat.agent);
        // the model its session said it runs comes before what the settings' alias stands for
        let ran = self.ran_model(&chat.id);
        let default_model = if ran.is_empty() { default_model } else { ran };
        let model_id = if chat.model.is_empty() { default_model.clone() } else { chat.model.clone() };
        let effort_id = if chat.effort.is_empty() { default_effort.clone() } else { chat.effort.clone() };
        let (mut list, more) = (models(&chat.agent), more_models(&chat.agent));

        // a model the lists don't have yet (a new one Claude Code runs): on the menu too, by its name
        if !model_id.is_empty() && !list.iter().chain(&more).any(|c| c.id == model_id) {
            list.insert(0, choice(&model_id, &pretty(&model_id), "O que esta conversa está usando"));
        }

        let all: Vec<Choice> = list.iter().chain(&more).cloned().collect();
        let effort_list = efforts(&chat.agent, &model_id);
        let model = if model_id.is_empty() { "Modelo padrão".to_string() } else { label(&all, &model_id) };
        let tuning = if effort_id.is_empty() { model } else { format!("{model} · {}", effort_name(&effort_id)) };
        let mode = CHAT_MODES[chat.mode.min(CHAT_MODES.len() - 1)].to_string();
        let font = FontId::proportional(13.0);
        let width = |text: &str, extra: f32| ui.painter().layout_no_wrap(text.into(), font.clone(), look.soft).size().x + extra;
        // the model and effort at the right; the folder, then the permission, from the left while they fit
        let tuning_w = width(&tuning, 10.0 + 4.0 + 12.0 + 8.0);
        let mut chips = vec![("model", tuning, "", true, Rect::from_min_max(Pos2::new(row_rect.right() - tuning_w, row_rect.top()), row_rect.max))];
        let end = chips[0].4.left() - 6.0;
        let mut x = row_rect.left();

        for (what, text, hint, enabled) in [("folder", chip_folder(&chat.cwd), "", !fixed), ("mode", mode, "", true)] {
            let w = width(&text, 10.0 + 13.0 + 6.0 + 10.0);

            if x + w > end {
                break;
            }

            chips.push((what, text, hint, enabled, Rect::from_min_size(Pos2::new(x, row_rect.top()), Vec2::new(w, row_rect.height()))));
            x += w + 6.0;
        }

        // a chat too narrow for the model's button keeps only what fits
        chips.retain(|chip| chip.4.left() >= row_rect.left());
        let mut act = None;
        let room = self.mini.island_rect.unwrap_or_else(|| ui.ctx().content_rect());

        for (what, text, hint, enabled, chip) in chips {
            let sense = if enabled { Sense::click() } else { Sense::hover() };
            let response = ui.interact(chip, ui.scope_id().with(("chat_footer", what)), sense);
            let response = if hint.is_empty() { response } else { response.tip(hint) };
            let p = ui.painter();

            if enabled && response.hovered() {
                p.rect_filled(chip, 14.0, look.hover);
                response.clone().on_hover_cursor(CursorIcon::PointingHand);
            }

            let color = if enabled { look.soft } else { look.muted };
            let y = chip.center().y;

            if what == "model" {
                let g = p.layout_no_wrap(text, font.clone(), color);

                p.galley(Pos2::new(chip.left() + 10.0, y - g.size().y / 2.0), g, color);
                glyph(p, Pos2::new(chip.right() - 14.0, y), 12.0, 2.4, color, DOWN);
            } else {
                p.rect_stroke(chip, 14.0, Stroke::new(1.0, look.line), StrokeKind::Inside);

                let icon: &[&[(f32, f32)]] =
                    if what == "folder" { &[&[(3.0, 7.0), (9.0, 7.0), (11.0, 9.0), (21.0, 9.0), (21.0, 19.0), (3.0, 19.0), (3.0, 7.0)]] } else { CHECK };

                glyph(p, Pos2::new(chip.left() + 16.5, y), 13.0, 2.0, color, icon);
                let g = p.layout_no_wrap(text, font.clone(), color);

                p.galley(Pos2::new(chip.left() + 29.0, y - g.size().y / 2.0), g, color);
            }

            if what == "folder" {
                if let Some(picked) = folder_menu(ui, &response, &chat.cwd, &self.prefs.folders, &c, menu_height(chip, room)) {
                    act = Some(picked);
                }

                continue;
            }

            // the others open a menu over the chip
            let dark = ui.visuals().dark_mode;

            chip_menu(&response, dark).show(|ui| {
                // in the look of what its chip is on, as the folder's
                *ui.visuals_mut() = crate::app::ui::app_visuals(dark);
                // as wide as their rows need: a row takes the whole width it is given
                ui.set_width(if what == "model" { 220.0 } else { 180.0 });

                egui::ScrollArea::vertical().max_height(menu_height(chip, room)).min_scrolled_height(menu_height(chip, room)).auto_shrink([false, true]).show(
                    ui,
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;

                        match what {
                            "model" => {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                section(ui, "Modelo", &c);

                                for model in &list {
                                    if row(ui, &model.name, model.id == model_id) {
                                        act = Some(FooterAct::Model(pick(&model.id, &default_model)));
                                        ui.close();
                                    }
                                }

                                if !more.is_empty() {
                                    let open_id = ui.scope_id().with("more_models");
                                    let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(more.iter().any(|m| m.id == model_id));

                                    if fold(ui, "Mais modelos", open, &c) {
                                        ui.data_mut(|d| d.insert_temp(open_id, !open));
                                    }

                                    if open {
                                        for model in &more {
                                            if row(ui, &model.name, model.id == model_id) {
                                                act = Some(FooterAct::Model(pick(&model.id, &default_model)));
                                                ui.close();
                                            }
                                        }
                                    }
                                }

                                if !effort_list.is_empty() {
                                    ui.add_space(4.0);
                                    menu_line(ui, &c);
                                    section(ui, "Esforço", &c);

                                    if let Some(e) = segments(ui, &effort_list, &effort_id, &c) {
                                        act = Some(FooterAct::Effort(pick(&e, &default_effort)));
                                        ui.close();
                                    }

                                    ui.add_space(4.0);
                                }
                            }
                            _ => {
                                for (index, name) in CHAT_MODES.iter().enumerate() {
                                    if row(ui, name, chat.mode == index) {
                                        act = Some(FooterAct::Mode(index));
                                        ui.close();
                                    }
                                }
                            }
                        }
                    },
                );
            });
        }

        act
    }

    /// A chip's pick: the folder opens the picker; the others set the chat's next message.
    pub(crate) fn chat_footer_act(&mut self, act: FooterAct) {
        match &act {
            FooterAct::Folder => {
                if let Some(dir) = rfd::FileDialog::new().set_title("Pasta de trabalho").pick_folder() {
                    self.chat_set_folder(&dir.to_string_lossy());
                }

                return;
            }
            FooterAct::FolderPick(dir) => return self.chat_set_folder(dir),
            _ => {}
        }

        let Some(chat) = self.current_chat_mut() else { return };

        match act {
            FooterAct::Model(model) => chat.model = model,
            FooterAct::Effort(effort) => chat.effort = effort,
            FooterAct::Mode(mode) => chat.mode = mode.min(CHAT_MODES.len() - 1),
            FooterAct::Folder | FooterAct::FolderPick(_) => {}
        }

        self.save_chats();
    }

    /// The chat's folder, while no message went (the agent's session lives in the folder).
    pub(crate) fn chat_set_folder(&mut self, dir: &str) {
        // the conversation lives in its folder: said, not a pick that does nothing
        if self.current_chat_mut().is_some_and(|chat| chat.session.is_some()) {
            self.toast("Esta conversa já começou na pasta dela: para usar outra pasta, abra uma conversa nova.".to_string());

            return;
        }

        let Some(chat) = self.current_chat_mut() else { return };

        chat.cwd = dir.trim().to_string();

        // a name the person gave stays
        if !chat.named {
            let agent = chat.name.split(" · ").next().unwrap_or(&chat.agent).to_string();

            chat.name = chat_name(&agent, &chat.cwd);
        }

        // the app's own folder ("Nenhuma pasta") is not one of the person's recent ones
        if !no_folder(dir) {
            self.prefs.folders.remember(dir);
        }

        self.save_chats();
    }

    fn current_chat_mut(&mut self) -> Option<&mut Chat> {
        let id = self.chat_agent.clone()?;

        self.chats.iter_mut().find(|c| c.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::chat::direct::NewChat;

    #[test]
    fn a_new_chat_takes_the_agents_own_leave() {
        assert_eq!(claude_mode(&serde_json::json!({ "permissions": { "defaultMode": "bypassPermissions" } })), Some(1));
        assert_eq!(claude_mode(&serde_json::json!({ "permissions": { "defaultMode": "acceptEdits" } })), Some(0));
        assert_eq!(claude_mode(&serde_json::json!({ "model": "opus" })), None);
        assert_eq!(codex_mode("approval_policy = \"never\"\nsandbox_mode = \"danger-full-access\"\n"), Some(1));
        assert_eq!(codex_mode("approval_policy = \"on-request\"\n"), Some(0));
        assert_eq!(codex_mode("model = \"gpt-5\"\n[profiles.x]\napproval_policy = \"never\"\n"), None, "a table's keys aren't the top's");
    }

    #[test]
    fn the_chips_change_the_next_message_and_the_folder_locks_after_the_first() {
        let mut app = DrawingApp::default();
        let installed = vec![Preset::new("Claude Code", "claude")];

        app.create_chat(&NewChat { agent: 0, cwd: "~/projeto".into(), mode: 0 }, &installed);
        app.chat_footer_act(FooterAct::Model("claude-opus-5-5".into()));
        app.chat_footer_act(FooterAct::Effort("medium".into()));
        app.chat_footer_act(FooterAct::Mode(1));
        let chat = app.chats[0].clone();

        assert_eq!((chat.model.as_str(), chat.effort.as_str(), chat.mode), ("claude-opus-5-5", "medium", 1));
        assert_eq!(tuning_args("claude", &chat.model, &chat.effort), ["--model", "claude-opus-5-5", "--effort", "medium"]);
        assert_eq!(tuning_args("codex", "gpt-5", "high"), ["-m", "gpt-5", "-c", "model_reasoning_effort=high"]);
        assert_eq!(tuning_args("claude", "", ""), Vec::<String>::new());
        // the menu names them; an id off the lists shows as it is
        assert_eq!(label(&more_models("claude"), "claude-opus-4-7"), "Opus 4.7");
        // a model the lists don't know yet still reads as a name
        assert_eq!(label(&[], "claude-fable-5-3"), "Fable 5.3");
        assert_eq!(pretty("claude-opus-4-1-20250805"), "Opus 4.1");
        assert_eq!(pretty("gpt-5-codex"), "gpt-5-codex");
        assert_eq!(claude_alias("fable[1m]"), "claude-fable-5-2");
        assert_eq!(label(&models("claude"), "claude-x"), "claude-x");
        // the agent's own default, by its alias; picking it keeps following it
        assert_eq!(claude_alias("opus[1m]"), "claude-opus-5-5");
        assert_eq!(claude_alias("claude-sonnet-4-6"), "claude-sonnet-4-6");
        assert_eq!((pick("claude-opus-5-5", "claude-opus-5-5"), pick("claude-haiku-5-5", "claude-opus-5-5")), (String::new(), "claude-haiku-5-5".into()));
        assert_eq!(efforts("claude", "").iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Baixo", "Médio", "Alto", "Extra", "Máx"]);
        app.chat_footer_act(FooterAct::Model(String::new()));
        assert_eq!(app.chats[0].model, "");
        app.chat_set_folder("C:\\trabalho\\loja");
        assert_eq!((app.chats[0].cwd.as_str(), app.chats[0].name.as_str()), ("C:\\trabalho\\loja", "Claude Code · loja"));
        app.chats[0].session = Some("s1".into());
        app.chat_set_folder("~/outra");
        assert_eq!(app.chats[0].cwd, "C:\\trabalho\\loja", "fixed once the session exists");
    }

    #[test]
    fn a_chat_without_a_folder_says_nenhuma_pasta_not_the_apps_own() {
        let own = crate::file::projects_dir().unwrap().display().to_string();

        assert_eq!(chip_folder(&own), "Nenhuma pasta");
        assert_eq!(chip_folder(&format!("{own}/")), "Nenhuma pasta");
        assert_eq!(chat_name("Claude Code", &own), "Claude Code");
        assert_eq!(chip_folder("C:/trabalho/loja"), "loja");
        assert_eq!(chat_name("Claude Code", "C:/trabalho/loja"), "Claude Code · loja");
    }
}
