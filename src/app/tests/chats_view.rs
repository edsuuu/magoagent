//! The Chats area off the canvas (chat/list/running.rs): everything running in sections, the search,
//! the answers on a row, Ver no canvas, and the title bar's badge and title.

use super::*;
use crate::app::chat::decide::PersonAsk;
use crate::app::chat::list::LIST;
use crate::app::workspaces::Workspace;

const SIZE: Vec2 = Vec2::new(1400.0, 900.0);

/// One frame of the chat screen and the title bar: the texts painted, where.
fn shown(app: &mut DrawingApp, ctx: &Context, events: Vec<egui::Event>) -> Vec<(String, Rect)> {
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), events, ..Default::default() };

    let mut output = ctx.run_ui(raw, |_| {
        app.chat_screen(ctx);
        app.title_bar(ctx);
    });

    output.textures_delta.clear();

    output
        .shapes
        .iter()
        .filter_map(|s| if let Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect())) } else { None })
        .collect()
}

fn at(texts: &[(String, Rect)], prefix: &str) -> Option<Rect> {
    texts.iter().find(|(text, _)| text.starts_with(prefix)).map(|(_, rect)| *rect)
}

/// Where a text starting with `prefix` was painted in the list (not the conversation's header), the topmost.
fn in_list(texts: &[(String, Rect)], prefix: &str) -> Option<Rect> {
    let inside = texts.iter().filter(|(text, rect)| text.starts_with(prefix) && rect.left() < LIST + 16.0).map(|(_, rect)| *rect);

    inside.min_by(|a, b| a.top().total_cmp(&b.top()))
}

fn tap(app: &mut DrawingApp, ctx: &Context, pos: Pos2) -> Vec<(String, Rect)> {
    shown(app, ctx, vec![egui::Event::PointerMoved(pos), button(pos, true)]);
    shown(app, ctx, vec![button(pos, false)]);
    shown(app, ctx, vec![])
}

/// Chat `id` asks the person `request` (a permission, or an AskUserQuestion), shown long enough to take clicks.
fn ask(app: &mut DrawingApp, id: &str, request: Value) -> std::sync::mpsc::Receiver<Result<String, String>> {
    let (reply, answer) = std::sync::mpsc::channel();
    let mut ask = PersonAsk::new(id.into(), &request, reply);

    ask.shown = Some(-100.0);
    app.person_asks.get_mut().push(ask);
    answer
}

/// An app with the space Loja on screen: Revisor's card is on its canvas and Revisor asks for a permission; Migrador
/// has no card and rests; a Claude Code session outside the app works.
fn busy_app() -> (DrawingApp, std::sync::mpsc::Receiver<Result<String, String>>) {
    let mut app = DrawingApp::default();

    app.prefs.island = true;
    app.spaces.list.push(Workspace { id: "loja".into(), name: "Loja".into(), color: [0x0a, 0x84, 0xff], ..Default::default() });
    app.spaces.current = "loja".into();
    let revisor = push_chat(&mut app, "Revisor");

    push_chat(&mut app, "Migrador");
    app.add_chat_node(&revisor, None);
    let answer = ask(&mut app, &revisor, json!({ "tool_name": "Bash", "input": { "command": "cargo test" } }));

    app.take_outside_hook(&json!({ "hook_event_name": "UserPromptSubmit", "session_id": "fora-1", "cwd": "/tmp/site", "prompt": "arrume o rodapé" }), None);
    app.chat_open = true;
    app.chat_agent = Some("migrador".into());
    (app, answer)
}

#[test]
fn the_list_groups_everything_running_by_space_in_sections_that_fold_and_the_search_filters_it() {
    let ctx = Context::default();
    let (mut app, _answer) = busy_app();

    shown(&mut app, &ctx, vec![]);
    let texts = shown(&mut app, &ctx, vec![]);
    let (loja, none, outside) = (in_list(&texts, "LOJA"), in_list(&texts, "SEM ESPAÇO"), in_list(&texts, "FORA DO APP"));
    let (loja, none, outside) = (loja.expect("the space"), none.expect("no space"), outside.unwrap_or_else(|| panic!("outside: {texts:?}")));

    assert!(loja.top() < none.top() && none.top() < outside.top(), "the spaces, then none, then outside");
    let revisor = in_list(&texts, "Revisor").expect("Revisor's row");
    let migrador = in_list(&texts, "Migrador").expect("Migrador's row");

    assert!(loja.top() < revisor.top() && revisor.top() < none.top() && none.top() < migrador.top(), "each under its space");
    // a dot says each row's state, no word, and the session outside's last line is its prompt
    assert!(in_list(&texts, "arrume o rodapé").is_some(), "{texts:?}");
    assert!(["Pronto", "Esperando", "Trabalhando", "Todos"].iter().all(|word| in_list(&texts, word).is_none()), "no state words nor chips: {texts:?}");
    assert!(in_list(&texts, "Permissão: cargo test").is_some(), "what it waits on, under its name");
    // a section folds under its name, and opens again
    tap(&mut app, &ctx, loja.center());
    let texts = settled(&mut app, &ctx);

    assert!(in_list(&texts, "LOJA").is_some() && in_list(&texts, "Revisor").is_none() && in_list(&texts, "Migrador").is_some(), "{texts:?}");
    tap(&mut app, &ctx, in_list(&texts, "LOJA").unwrap().center());
    assert!(in_list(&settled(&mut app, &ctx), "Revisor").is_some());

    // the search, over everything
    app.chat_listing.filter = "rodapé".into();
    let texts = shown(&mut app, &ctx, vec![]);

    assert!(at(&texts, "FORA DO APP").is_some() && at(&texts, "LOJA").is_none(), "the last line found: {texts:?}");
    app.chat_listing.filter = "nada assim".into();
    let texts = shown(&mut app, &ctx, vec![]);

    assert!(at(&texts, "Nada com esse filtro.").is_some());
}

#[test]
fn a_permission_and_a_question_are_answered_right_on_their_row() {
    let ctx = Context::default();
    let (mut app, answer) = busy_app();

    shown(&mut app, &ctx, vec![]);
    let texts = shown(&mut app, &ctx, vec![]);
    let allow = at(&texts, "Permitir").unwrap_or_else(|| panic!("the row's buttons: {texts:?}"));

    assert!(at(&texts, "Negar").is_some_and(|deny| deny.left() > allow.right()));
    tap(&mut app, &ctx, allow.center());
    assert!(app.person_asks.borrow().is_empty(), "answered");
    assert!(answer.try_recv().unwrap().unwrap().contains("allow"), "as the card answers it");

    // a question: its options are the buttons
    let questions = json!({ "tool_name": "AskUserQuestion", "input": { "questions": [
        { "question": "Qual cor?", "header": "Cor", "multiSelect": false, "options": [{ "label": "Azul", "description": "" }, { "label": "Verde", "description": "" }] },
    ] } });

    let answer = ask(&mut app, "revisor", questions);

    shown(&mut app, &ctx, vec![]);
    let texts = shown(&mut app, &ctx, vec![]);

    assert!(at(&texts, "Qual cor?").is_some(), "the question under the name: {texts:?}");
    tap(&mut app, &ctx, at(&texts, "Verde").expect("an option").center());
    assert!(app.person_asks.borrow().is_empty());
    assert!(answer.try_recv().unwrap().unwrap().contains("Verde"));
}

#[test]
fn ver_no_canvas_goes_to_the_agents_space_and_card() {
    let dir = std::env::temp_dir().join(format!("mago-chats-ver-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);

    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("autosave.mago"), r#"{"version":1,"elements":[]}"#).unwrap();
    let mut app = DrawingApp { autosave: Some(dir.join("autosave.mago")), ..Default::default() };

    app.load_spaces();
    app.load_autosave();
    // a Claude Code terminal of the space Principal
    let mut terminal = app.new_element(ElementKind::Rectangle { x: 2000.0, y: 1500.0, width: 400.0, height: 300.0 });

    terminal.terminal = Some(TerminalSpec { name: "Zelador".into(), command: "claude".into(), ..Default::default() });
    let id = terminal.id.clone();

    app.scene.elements.push(terminal);
    app.terminals.insert(id.clone(), Err("sem shell no teste".into()));
    app.dirty = true;
    // the person is in another space and opens its conversation
    let other = app.create_space("Outro", "").unwrap();

    app.switch_space(&other).unwrap();
    app.chat_on(&id);
    let ctx = Context::default();

    shown(&mut app, &ctx, vec![]);
    let texts = shown(&mut app, &ctx, vec![]);
    let group = at(&texts, "PRINCIPAL").unwrap_or_else(|| panic!("its space's group: {texts:?}"));

    assert!(in_list(&texts, "Zelador").is_some_and(|row| row.top() > group.top()));
    assert!(texts.iter().any(|(text, _)| text.ends_with("· Principal")), "the header says its space: {texts:?}");
    // on the Mac the header's row is the window buttons' row: it ends before Dúvidas', 8 apart
    let doubts = app.pane_button(SIZE.x, crate::app::panes::PANES.len() - 1);

    assert!(TITLE_BAR > 0.0 || at(&texts, "Ver no canvas").is_some_and(|text| text.right() < doubts.left() - 8.0), "{doubts:?} {texts:?}");
    tap(&mut app, &ctx, at(&texts, "Ver no canvas").expect("the header's button").center());
    assert!(!app.chat_open, "the canvas");
    assert_eq!(app.spaces.current, "principal", "in the agent's space");
    assert_eq!(app.terminal_focus.as_deref(), Some(id.as_str()), "on its card");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_chat_button_shows_who_waits_and_the_title_what_runs() {
    let ctx = Context::default();
    let (mut app, _answer) = busy_app();

    app.chat_open = false;
    shown(&mut app, &ctx, vec![]);
    let texts = shown(&mut app, &ctx, vec![]);
    let button = app.top_button(1);
    let badge = texts.iter().find(|(text, rect)| text == "1" && rect.center().distance(button.right_top()) < 14.0);

    assert!(badge.is_some(), "an amber 1 on the chat's button: {texts:?}");
    assert!(at(&texts, "Chats").is_none(), "no title over the canvas");
    app.chat_open = true;
    let texts = shown(&mut app, &ctx, vec![]);
    // macOS has no title bar: the title would sit under the chat's header, so only the buttons are there
    let titled = crate::app::ui::TITLE_BAR > 0.0;

    assert_eq!(at(&texts, "Chats").is_some() && at(&texts, " · 2 rodando · 1 esperando").is_some(), titled, "{texts:?}");
    // answered, the badge goes
    app.answer_person("revisor", true);
    let texts = shown(&mut app, &ctx, vec![]);

    assert!(!texts.iter().any(|(text, rect)| text == "1" && rect.center().distance(button.right_top()) < 14.0));
    assert_eq!(at(&texts, " · 1 rodando · 0 esperando").is_some(), titled);
}

#[test]
fn the_mcp_opens_the_area_and_says_what_it_lists() {
    let (mut app, _answer) = busy_app();

    app.chat_open = false;
    let report = app.act("chats_view", &json!({})).unwrap();

    assert!(app.chat_open);
    assert!(report.starts_with("Chats · 2 rodando · 1 esperando"), "{report}");
    assert!(report.contains("Loja:\n- Revisor — Esperando — Permissão: cargo test") && report.contains("Migrador"), "{report}");
    let report = app.act("chats_view", &json!({ "query": "migra" })).unwrap();

    assert!(report.contains("(busca: migra)") && report.contains("Sem espaço:\n- Migrador — Pronto") && !report.contains("Revisor"), "{report}");
    app.act("chats_view", &json!({ "state": "close" })).unwrap();
    assert!(!app.chat_open);
}

/// A line of Claude Code's conversation file.
fn said(kind: &str, text: &str) -> String {
    let content = if kind == "user" { json!(text) } else { json!([{ "type": "text", "text": text }]) };

    format!("{}\n", json!({ "type": kind, "message": { "content": content } }))
}

/// A session outside, picked in the list, shows its conversation in the chat's own area (and in the island), read
/// from the file Claude Code keeps under the folder it names after the session's; one with no message yet says so.
#[test]
fn a_session_outside_picked_in_the_list_opens_its_conversation_here_and_in_the_island() {
    let dir = std::env::temp_dir().join(format!("mago-chats-fora-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    // where Claude Code files it: every UTF-16 unit not an ASCII letter or digit is a dash
    let cwd = r"C:\Users\eu\Área de Trabalho\loja_v2.0";

    assert_eq!(crate::transcript::project_folder(cwd), "C--Users-eu--rea-de-Trabalho-loja-v2-0");
    assert_eq!(crate::transcript::project_folder(r"C:\Users\edsu\.magoagent"), "C--Users-edsu--magoagent", "as on the owner's machine");
    assert_eq!(crate::transcript::project_folder("/home/eu/a😀b"), "-home-eu-a--b", "an emoji is two units");
    let file = crate::transcript::transcript_path(&dir, &crate::transcript::project_folder(cwd), "fora-lida");

    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, said("user", "arrume o login") + &said("assistant", "Vou olhar o formulário.")).unwrap();
    let ctx = Context::default();
    let mut app = DrawingApp::default();

    app.prefs.island = true;
    let hook = json!({ "hook_event_name": "UserPromptSubmit", "session_id": "fora-lida", "cwd": cwd, "transcript_path": file.display().to_string(), "prompt": "arrume o login" });

    app.take_outside_hook(&hook, None);
    // a session just started: its file comes with the first message
    let empty = dir.join("projects").join("-tmp-novo").join("fora-nova.jsonl");

    app.take_outside_hook(
        &json!({ "hook_event_name": "SessionStart", "session_id": "fora-nova", "cwd": "/tmp/novo", "transcript_path": empty.display().to_string() }),
        None,
    );

    let pill = app.outside_pills().into_iter().find(|pill| pill.session == "fora-lida").expect("its pill").id;

    app.chat_open = true;
    shown(&mut app, &ctx, vec![]);
    let texts = shown(&mut app, &ctx, vec![]);
    let row = in_list(&texts, "arrume o login").unwrap_or_else(|| panic!("its row: {texts:?}"));
    let texts = tap(&mut app, &ctx, row.center());

    assert_eq!(app.chat_agent.as_deref(), Some(pill.as_str()), "the chat shows it");
    assert_eq!(app.island.focus(), Some(pill.as_str()), "and so does the island");
    let main = |texts: &[(String, Rect)], words: &str| texts.iter().any(|(text, rect)| text == words && rect.left() > LIST + 16.0);

    assert!(main(&texts, "Vou olhar o formulário.") && main(&texts, "arrume o login"), "the conversation in the chat's area: {texts:?}");
    assert!(texts.iter().all(|(text, _)| !text.contains("não pode ser lida")), "{texts:?}");
    // it goes on: the new answer shows in a moment
    std::io::Write::write_all(&mut fs::OpenOptions::new().append(true).open(&file).unwrap(), said("assistant", "Pronto, corrigido.").as_bytes()).unwrap();
    app.now += 1.0;
    let texts = shown(&mut app, &ctx, vec![]);

    assert!(main(&texts, "Pronto, corrigido."), "{texts:?}");
    // the one with no message yet
    let row = in_list(&texts, "Sem atividade ainda").unwrap_or_else(|| panic!("its row: {texts:?}"));
    let texts = tap(&mut app, &ctx, row.center());

    assert!(main(&texts, "Ainda não há mensagens nesta sessão."), "{texts:?}");
    let _ = fs::remove_dir_all(dir);
}

/// Luna (a chat with its card) and the two agents it recruited in chat mode, roped to it: Ana works, Bia rests.
fn luna_and_team(app: &mut DrawingApp) -> String {
    let luna = push_chat(app, "Luna");

    app.add_chat_node(&luna, None);

    for name in ["Ana", "Bia"] {
        let recruit = push_chat(app, name);

        app.chats.last_mut().unwrap().recruit = true;
        app.add_chat_node(&recruit, None);
        app.rope_between(&luna, &recruit, false);
    }

    app.chat_runs.insert("ana".into(), crate::app::chat::direct::ChatRun::held(app.now));
    app.chat_open = true;
    app.chat_agent = Some(luna.clone());
    luna
}

/// A second of frames: what eases has eased.
fn settled(app: &mut DrawingApp, ctx: &Context) -> Vec<(String, Rect)> {
    (0..70).map(|_| shown(app, ctx, vec![])).last().unwrap()
}

#[test]
fn a_maestros_recruits_fold_under_it_in_conversas_and_a_search_shows_the_ones_it_finds() {
    let ctx = Context::default();
    let mut app = DrawingApp::default();
    let luna = luna_and_team(&mut app);
    let texts = settled(&mut app, &ctx);
    let fold = in_list(&texts, "2 agentes · 1 trabalhando").unwrap_or_else(|| panic!("the fold under Luna: {texts:?}"));

    assert!(in_list(&texts, "Luna").is_some_and(|row| row.top() < fold.top()));
    assert!(in_list(&texts, "Ana").is_none() && in_list(&texts, "Bia").is_none(), "folded until opened: {texts:?}");
    tap(&mut app, &ctx, fold.center());
    assert!(app.team_open(&luna), "kept in the preferences");
    let texts = settled(&mut app, &ctx);
    let (ana, bia) = (in_list(&texts, "Ana").expect("opened"), in_list(&texts, "Bia").expect("opened"));

    assert!(fold.top() < ana.top() && ana.top() < bia.top() && ana.left() > in_list(&texts, "Luna").unwrap().left(), "under the fold, indented");
    tap(&mut app, &ctx, fold.center());
    assert!(!app.team_open(&luna));
    let texts = settled(&mut app, &ctx);

    assert!(in_list(&texts, "Ana").is_none(), "folded back");
    // a search shows whom it finds, with no fold in the way
    app.chat_listing.filter = "ana".into();
    let texts = settled(&mut app, &ctx);

    assert!(in_list(&texts, "Ana").is_some() && in_list(&texts, "2 agentes").is_none(), "{texts:?}");
    // the MCP opens and folds them by Luna's name, and lists them under it
    app.chat_listing.filter.clear();
    let said = app.act("chats_view", &json!({ "team": "Luna" })).unwrap();

    assert!(app.team_open(&luna) && said.starts_with("Agentes de Luna abertos (2 agentes · 1 trabalhando)."), "{said}");

    assert!(
        said.contains("\n- Luna") && said.contains("\n  agentes dele: 2 agentes · 1 trabalhando (abertos na lista)") && said.contains("\n  - Ana"),
        "{said}"
    );

    app.act("chats_view", &json!({ "team": "luna", "team_open": false })).unwrap();
    assert!(!app.team_open(&luna));
}

/// The conversation before /clear is a row of Conversas of its own, which opens it.
#[test]
fn the_conversation_before_clear_stays_in_conversas_and_opens() {
    let ctx = Context::default();
    let mut app = DrawingApp::default();
    let luna = push_chat(&mut app, "Arrumar o login");

    app.add_chat_node(&luna, None);
    // a Codex chat: what it said is the app's to keep (a Claude Code one's is read from its session file)
    (app.chats[0].agent, app.chats[0].session, app.chats[0].named) = ("codex".into(), Some("s1".into()), true);
    app.chat_transcript(&luna).items.push(crate::transcript::ChatItem::Agent("login arrumado".into()));
    app.chat_open = true;
    app.chat_agent = Some(luna.clone());
    app.chat_clear(&luna);
    let texts = settled(&mut app, &ctx);
    let earlier = in_list(&texts, "Arrumar o login").unwrap_or_else(|| panic!("the conversation before /clear: {texts:?}"));
    let cleared = in_list(&texts, "Codex").unwrap_or_else(|| panic!("the chat cleared, under its agent's name until its next message: {texts:?}"));
    // its row and the top of its conversation say it is a new session, since when
    let mark = crate::app::chat::direct::new_session_mark(now_ms());

    assert!(in_list(&texts, &mark).is_some_and(|line| line.top() > cleared.top()), "{mark}: {texts:?}");
    assert!(texts.iter().any(|(text, rect)| *text == mark && rect.left() > LIST + 16.0), "atop the conversation: {texts:?}");
    tap(&mut app, &ctx, earlier.center());
    assert_eq!(app.chat_agent.as_deref(), Some(app.chats[1].id.as_str()));
    let texts = settled(&mut app, &ctx);

    assert!(at(&texts, "login arrumado").is_some(), "what was said, there to read: {texts:?}");
}

/// Three chats of no space, made in this order: Caio (Claude Code, done 5 min ago), Ana (Codex, 2 min) and Bia (Claude
/// Code, 10 s); Caio's conversation open.
fn three_chats() -> DrawingApp {
    let mut app = DrawingApp { now: 1000.0, ..Default::default() };

    for (name, agent, ended) in [("Caio", "claude", 700.0), ("Ana", "codex", 880.0), ("Bia", "claude", 990.0)] {
        let id = push_chat(&mut app, name);

        app.chats.last_mut().unwrap().agent = agent.into();
        app.chat_ended.insert(id, ended);
    }

    app.chat_open = true;
    app.chat_agent = Some("caio".into());
    app
}

/// The rows of the list from the top: the names among `names` it shows, in their order.
fn rows(texts: &[(String, Rect)], names: &[&str]) -> Vec<String> {
    let mut found: Vec<(f32, String)> = names.iter().filter_map(|name| Some((in_list(texts, name)?.top(), name.to_string()))).collect();

    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, name)| name).collect()
}

/// Where Exibição's button is: left of + and «, on the title's line.
fn display_button(texts: &[(String, Rect)]) -> Pos2 {
    let title = at(texts, "Conversas").expect("the list's title");
    let y = if cfg!(target_os = "macos") { LIGHTS_Y } else { title.center().y };

    Pos2::new(16.0 + LIST - 8.0 - 14.0 - 64.0, y)
}

#[test]
fn exibicao_makes_the_list_compact_one_line_a_chat_from_its_menu() {
    let ctx = Context::default();
    let mut app = three_chats();

    shown(&mut app, &ctx, vec![]);
    let texts = shown(&mut app, &ctx, vec![]);
    let in_rows = |texts: &[(String, Rect)], words: &str| texts.iter().filter(|(text, rect)| text == words && rect.left() < LIST + 16.0).count();
    let gap = |texts: &[(String, Rect)]| in_list(texts, "Ana").unwrap().top() - in_list(texts, "Caio").unwrap().top();

    assert_eq!((in_rows(&texts, "Nenhuma mensagem ainda"), in_rows(&texts, "Pronto")), (3, 0), "comfortable: two lines and a dot: {texts:?}");
    let comfortable = gap(&texts);
    let texts = tap(&mut app, &ctx, display_button(&texts));

    for words in [
        "Densidade",
        "Confortável",
        "Compacta",
        "Agrupar",
        "Sem grupos",
        "Por espaço",
        "Por pasta",
        "Por dia",
        "Ordenar",
        "Criação",
        "Recentes",
        "Nome",
        "Agente",
        "Claude Code",
        "Codex",
        "Todos os espaços",
        "Só este espaço",
        "Mostrar a Luna",
    ] {
        assert!(at(&texts, words).is_some(), "the menu's {words}: {texts:?}");
    }

    let texts = tap(&mut app, &ctx, at(&texts, "Compacta").unwrap().center());

    assert!(app.prefs.chat_list.compact, "kept with the preferences");
    assert!(at(&texts, "Densidade").is_some(), "the menu stays open while the list changes behind it");
    assert_eq!(in_rows(&texts, "Nenhuma mensagem ainda"), 0, "one line a chat: {texts:?}");
    assert!(gap(&texts) < comfortable * 0.7, "the rows are shorter: {} against {comfortable}", gap(&texts));
    // the space's name goes with Sem grupos
    assert!(in_list(&texts, "SEM ESPAÇO").is_some());
    let texts = tap(&mut app, &ctx, at(&texts, "Sem grupos").unwrap().center());

    assert!(!app.prefs.chat_list.grouped && in_list(&texts, "SEM ESPAÇO").is_none(), "{texts:?}");
    assert_eq!(rows(&texts, &["Caio", "Ana", "Bia"]), ["Caio", "Ana", "Bia"], "still all three, in the order they were made");
    // without Luna the names start where her wizard was
    let with_luna = in_list(&texts, "Caio").unwrap().left();
    let texts = tap(&mut app, &ctx, at(&texts, "Mostrar a Luna").unwrap().center());

    assert!(!app.prefs.chat_list.luna && in_list(&texts, "Caio").unwrap().left() < with_luna - 10.0, "{texts:?}");
}

#[test]
fn exibicao_groups_the_list_by_folder_or_by_day() {
    let ctx = Context::default();
    let mut app = three_chats();

    (app.chats[0].cwd, app.chats[1].cwd, app.chats[2].cwd) = ("/p/loja".into(), "/p/site".into(), "/p/loja".into());
    app.act("set_setting", &json!({ "name": "chat_list_group", "value": "folder" })).unwrap();
    shown(&mut app, &ctx, vec![]);
    let texts = shown(&mut app, &ctx, vec![]);
    let (loja, site) = (in_list(&texts, "LOJA").expect("loja's section"), in_list(&texts, "SITE").expect("site's section"));
    let (caio, ana, bia) = (in_list(&texts, "Caio").unwrap(), in_list(&texts, "Ana").unwrap(), in_list(&texts, "Bia").unwrap());

    assert!(loja.top() < caio.top() && bia.top() < site.top() && site.top() < ana.top(), "Caio and Bia under loja, Ana under site: {texts:?}");
    // by day: all three ran today (`chat_ended`)
    let said = app.act("set_setting", &json!({ "name": "chat_list_group", "value": "dia" })).unwrap();

    assert!(said.contains("agrupada por dia"), "{said}");
    let texts = shown(&mut app, &ctx, vec![]);

    // (Ontem, run in the first minutes of a day)
    assert!(
        in_list(&texts, "HOJE").or_else(|| in_list(&texts, "ONTEM")).is_some_and(|today| today.top() < in_list(&texts, "Caio").unwrap().top()),
        "{texts:?}"
    );
}

#[test]
fn exibicao_orders_by_name_or_recency_and_shows_one_agents_chats() {
    let ctx = Context::default();
    let mut app = three_chats();
    let names = ["Caio", "Ana", "Bia"];

    shown(&mut app, &ctx, vec![]);
    assert_eq!(rows(&shown(&mut app, &ctx, vec![]), &names), ["Caio", "Ana", "Bia"], "as they were made, the default");
    app.act("set_setting", &json!({ "name": "chat_list_order", "value": "name" })).unwrap();
    assert_eq!(rows(&shown(&mut app, &ctx, vec![]), &names), ["Ana", "Bia", "Caio"]);
    app.act("set_setting", &json!({ "name": "chat_list_order", "value": "recent" })).unwrap();
    assert_eq!(rows(&shown(&mut app, &ctx, vec![]), &names), ["Bia", "Ana", "Caio"], "the newest first");
    // only Codex's: the others go
    let said = app.act("set_setting", &json!({ "name": "chat_list_agent", "value": "codex" })).unwrap();

    assert!(said.contains("só Codex"), "{said}");
    let texts = shown(&mut app, &ctx, vec![]);

    assert_eq!(rows(&texts, &names), ["Ana"], "{texts:?}");
    app.act("set_setting", &json!({ "name": "chat_list_agent", "value": "claude" })).unwrap();
    assert_eq!(rows(&shown(&mut app, &ctx, vec![]), &names), ["Bia", "Caio"]);
    app.prefs.chat_list.agent = crate::app::chat::list::display::AgentFilter::All;
    app.chat_listing.filter = "nada assim".into();
    assert!(at(&shown(&mut app, &ctx, vec![]), "Nada com esse filtro.").is_some());
    assert!(app.act("set_setting", &json!({ "name": "chat_list_order", "value": "tamanho" })).is_err());
}

/// A chat kept with a folder that is not where Claude Code filed its session (`api` inside the project) still finds
/// the conversation, by the session's id, in whichever project folder has it.
#[test]
fn a_chat_kept_with_another_folder_finds_its_conversation_by_the_session() {
    let projects = std::env::temp_dir().join(format!("mago-sessao-achada-{}", std::process::id()));
    let _ = fs::remove_dir_all(&projects);
    let filed = projects.join(crate::transcript::project_folder("/u/budget-master")).join("abc.jsonl");

    fs::create_dir_all(filed.parent().unwrap()).unwrap();
    fs::create_dir_all(projects.join(crate::transcript::project_folder("/u/budget-master/api"))).unwrap();
    fs::write(&filed, "{}").unwrap();

    assert_eq!(crate::app::chat::direct::session_anywhere(&projects, "abc.jsonl"), Some(filed));
    assert_eq!(crate::app::chat::direct::session_anywhere(&projects, "outra.jsonl"), None);

    let _ = fs::remove_dir_all(&projects);
}
