//! Dúvidas (app/doubts/, panes/doubts.rs): an agent leaves its questions, the person answers them in the panel, on the
//! canvas or over the chat, and sends the answered ones or all of them back to it in one message.

use super::panes::{pane_click, pane_frame};
use super::*;
use crate::app::doubts::{Doubt, answers_message, asked_questions};
use crate::app::panes::Pane;
use egui::accesskit::Role;

fn doubt(id: u64, question: &str, answer: &str) -> Doubt {
    Doubt { id, agent: "luna".into(), question: question.into(), answer: answer.into(), ..Default::default() }
}

/// The recommendation shows apart from the question: its own field, or what the question says after "Recomendação:"
/// or on a line of its own; a question that only looks like one stays whole.
#[test]
fn the_recommendation_comes_apart_from_the_question() {
    let parts = |question: &str, recommendation: &str| Doubt { question: question.into(), recommendation: recommendation.into(), ..doubt(1, "", "") }.parts();
    let pair = |question: &str, recommendation: &str| (question.to_string(), recommendation.to_string());

    assert_eq!(parts("Qual banco?", " Postgres. "), pair("Qual banco?", "Postgres."));
    assert_eq!(parts("Qual banco?\n**Recomendo** Postgres: já está no projeto.", ""), pair("Qual banco?", "**Recomendo** Postgres: já está no projeto."));
    assert_eq!(parts("Qual banco? Recomendação: Postgres.", ""), pair("Qual banco?", "Recomendação: Postgres."));
    assert_eq!(parts("Recomendas Postgres?", ""), pair("Recomendas Postgres?", ""), "nothing left to ask: the question whole");
    assert_eq!(parts("Qual porta?", ""), pair("Qual porta?", ""));
}

/// The section of an agent says the branch it was on when it last asked.
#[test]
fn an_agents_section_has_its_last_branch() {
    let mut board = crate::app::doubts::DoubtBoard::default();

    board.list = vec![Doubt { branch: "main".into(), ..doubt(1, "a", "") }, Doubt { branch: "mago/luna".into(), ..doubt(2, "b", "") }, doubt(3, "c", "")];
    assert_eq!(board.branch("luna"), "mago/luna", "the last known, not the empty one after it");
    assert_eq!(board.branch("sol"), "");
}

/// The message back: the answered ones, or all with the rest as the agent's to decide; nothing answered, nothing sent.
#[test]
fn the_answers_go_back_as_one_message() {
    let (porta, banco) = (doubt(1, "Qual porta?", "8080"), doubt(2, "Qual banco?", ""));

    assert_eq!(answers_message(&[&porta, &banco], false).unwrap(), "Respostas às suas dúvidas (tela Dúvidas):\n1. Qual porta?\n   → 8080");
    assert!(answers_message(&[&porta, &banco], true).unwrap().ends_with("2. Qual banco?\n   → sem resposta: decida você"));
    assert_eq!(answers_message(&[&banco], false), None);
    // the questions as texts, as {question, options}, or one alone
    let banco = json!({ "question": "Qual banco?", "options": ["Postgres", " ", "SQLite"], "recommendation": "Postgres" });
    let asked = asked_questions(&json!({ "questions": ["Qual porta?", banco, ""] }));

    assert_eq!(
        asked,
        [("Qual porta?".into(), vec![], String::new()), ("Qual banco?".into(), vec!["Postgres".to_string(), "SQLite".into()], "Postgres".into())]
    );

    assert_eq!(asked_questions(&json!({ "question": "Só esta?" })).len(), 1);
}

/// The agent adds its questions (the panel opens), the person answers one and sends it: it goes to the chat that asked
/// and leaves the panel; Enviar todas sends the rest as the agent's to decide.
#[test]
fn an_agent_asks_and_the_answered_ones_go_back_to_it() {
    let mut app = DrawingApp::default();
    let id = push_chat(&mut app, "Luna");
    let add = json!({ "action": "add", "asker": id, "questions": ["Qual porta?", { "question": "Qual banco?", "options": ["Postgres", "SQLite"] }] });

    assert!(app.act("doubts", &json!({ "action": "add", "questions": ["x"] })).is_err(), "no agent behind it: nobody to answer to");
    assert!(app.act("doubts", &add).unwrap().contains("ids 1, 2"));
    assert_eq!((app.panes.open, app.doubts.unanswered()), (Some(Pane::Doubts), 2));
    app.act("doubts", &json!({ "action": "answer", "id": 1, "answer": "8080" })).unwrap();
    assert!(app.act("doubts", &json!({ "action": "list", "asker": id })).unwrap().contains("1. Qual porta? → 8080"));
    app.doubts_send(&id, false).unwrap();
    assert!(matches!(&app.chat_outbox[..], [(to, text)] if *to == id && text.contains("→ 8080") && !text.contains("banco")));
    assert_eq!(app.doubts.list.iter().map(|doubt| doubt.id).collect::<Vec<_>>(), [2], "the sent one leaves the panel");
    assert!(app.doubts_send(&id, false).is_err(), "none answered");
    app.doubts_send(&id, true).unwrap();
    assert!(app.chat_outbox[1].1.contains("Qual banco?\n   → sem resposta: decida você"));
    assert!(app.doubts.list.is_empty());
}

/// Over the chat the title bar keeps only the Dúvidas button, and the panel opens on top of the conversation with the
/// questions and their buttons.
#[test]
fn the_doubts_panel_opens_over_the_chat() {
    let ctx = Context::default();
    let mut app = DrawingApp::default();
    let id = push_chat(&mut app, "Luna");

    let banco = json!({ "question": "Qual banco?", "options": ["Postgres", "SQLite"], "recommendation": "Postgres, já está no projeto" });

    app.act("doubts", &json!({ "action": "add", "asker": id, "questions": ["Qual porta?", banco] })).unwrap();
    app.chat_open = true;
    app.set_pane(None);

    for _ in 0..4 {
        pane_frame(&mut app, &ctx, vec![]);
    }

    let shown = pane_frame(&mut app, &ctx, vec![]);
    let button = shown.iter().find(|(role, text, _)| *role == Role::Button && text == "Dúvidas").map(|(_, _, rect)| rect.center());

    assert!(!shown.iter().any(|(_, text, _)| text == "Alterações"), "the canvas's panels stay off the chat");
    pane_click(&mut app, &ctx, button.expect("the Dúvidas button over the chat"));
    assert_eq!(app.panes.open, Some(Pane::Doubts));
    // a new area sizes itself on its first frame
    pane_frame(&mut app, &ctx, vec![]);
    let shown = pane_frame(&mut app, &ctx, vec![]);

    assert!(shown.iter().any(|(_, text, _)| text.contains("Qual porta?")), "{shown:?}");
    assert!(shown.iter().any(|(role, text, _)| *role == Role::Button && text == "Enviar todas"));
    // the agent's section, each question folds; the suggested answers are buttons, the recommendation folds apart
    assert!(shown.iter().any(|(role, text, _)| *role == Role::DisclosureTriangle && text.starts_with("Luna")), "{shown:?}");
    assert!(shown.iter().any(|(role, text, _)| *role == Role::Button && text == "Postgres"));

    let recommendation =
        shown.iter().find(|(role, text, _)| *role == Role::DisclosureTriangle && text == "Recomendação do agente").map(|(.., rect)| rect.center());

    assert!(!shown.iter().any(|(_, text, _)| text.contains("já está no projeto")), "folded until asked");
    pane_click(&mut app, &ctx, recommendation.expect("the recommendation's fold"));
    let shown = pane_frame(&mut app, &ctx, vec![]);

    assert!(shown.iter().any(|(role, text, _)| *role == Role::Label && text.contains("já está no projeto")), "{shown:?}");
}

/// A chat named Luna in the space off view (INV-163) that asks `questions`: (its id, where its answer arrives).
fn asking_chat(app: &mut DrawingApp, questions: Value) -> (String, std::sync::mpsc::Receiver<Result<String, String>>) {
    let luna = push_chat(app, "Luna");
    let (reply, answer) = std::sync::mpsc::channel();
    let request = json!({ "tool_name": "AskUserQuestion", "input": { "questions": questions } });

    app.chats[0].space = app.space_named("INV-163").unwrap();
    app.person_asks.borrow_mut().push(crate::app::chat::decide::PersonAsk::new(luna.clone(), &request, reply));
    (luna, answer)
}

/// The Dúvidas panel after `frames` frames: what it shows.
fn panel_after(app: &mut DrawingApp, ctx: &Context, frames: usize) -> Vec<(Role, String, Rect)> {
    for _ in 0..frames {
        pane_frame(app, ctx, vec![]);
    }

    pane_frame(app, ctx, vec![])
}

fn button_at(shown: &[(Role, String, Rect)], name: &str) -> Pos2 {
    let found = shown.iter().find(|(role, text, _)| *role == Role::Button && text == name).map(|(.., rect)| rect.center());

    found.unwrap_or_else(|| panic!("no button {name}: {shown:?}"))
}

/// With one space on screen, a chat of another that asks a question shows in "Esperando você" with its space and its
/// options; picking one answers it from here, and the badge counts it with the doubts. Listing it for the MCP does not
/// start its guard, and a click right after the card shows does not count.
#[test]
fn a_question_of_another_space_is_answered_from_the_panel() {
    let ctx = Context::default();
    let (mut app, dir, _) = super::spaces_away::two_spaces("pendencias");
    let options = json!([{ "label": "Postgres" }, { "label": "SQLite" }]);
    let (luna, answer) = asking_chat(&mut app, json!([{ "question": "Qual banco?", "options": options }]));

    app.act("doubts", &json!({ "action": "add", "asker": luna, "questions": ["Qual porta?"] })).unwrap();
    assert_eq!(app.pending_count(), 2, "the doubt and the agent waiting");
    let pending = app.pending(None);

    assert_eq!(pending.len(), 1);
    assert_eq!((pending[0].name.as_str(), pending[0].space.as_str(), pending[0].line.as_str()), ("Luna", "INV-163", "Qual banco?"));
    assert_eq!(pending[0].choices(), "Postgres | SQLite");
    assert!(app.act("demands", &json!({})).unwrap().contains("[responda com choice: Postgres | SQLite]"));
    assert_eq!(app.person_asks.borrow()[0].shown, None, "listed, not shown: its guard has not started");
    // the panel: the card with the space, the question and its buttons, and the doubts' section with the space too
    app.set_pane(Some(Pane::Doubts));
    let shown = panel_after(&mut app, &ctx, 3);

    assert!(shown.iter().any(|(_, text, _)| text == "Esperando você"), "{shown:?}");
    assert!(shown.iter().any(|(_, text, _)| text.starts_with("Luna") && text.contains("espaço INV-163")), "{shown:?}");
    assert!(shown.iter().any(|(role, text, _)| *role == Role::DisclosureTriangle && text.contains("espaço INV-163")), "the doubts say the space: {shown:?}");
    // the card just showed: a click on it does not count yet
    pane_click(&mut app, &ctx, button_at(&shown, "SQLite"));
    assert!(answer.try_recv().is_err() && app.person_asks.borrow().len() == 1, "held by the guard");
    let shown = panel_after(&mut app, &ctx, 12);

    pane_click(&mut app, &ctx, button_at(&shown, "SQLite"));
    assert!(answer.try_recv().unwrap().unwrap().contains("SQLite"), "the answer reached the agent");
    assert!(app.pending(None).is_empty() && app.person_asks.borrow().is_empty());
    assert_eq!(app.space_name(&app.scope_key()), "INV-184", "without leaving the space on screen");
    let _ = fs::remove_dir_all(dir);
}

/// A permission that comes with the panel open, on a terminal off view: Permitir takes no click right away (the card
/// came up under the pointer), then it answers the hook. An answer holds the buttons again: a second click of a double
/// click does not fall on the card that took its place.
#[test]
fn a_permission_that_just_came_waits_before_taking_a_click() {
    let ctx = Context::default();
    let (mut app, dir, _) = super::spaces_away::two_spaces("pendencias-trava");
    let ids = [super::spaces_away::terminal(&mut app, "Revisor"), super::spaces_away::terminal(&mut app, "Tester")];

    app.scene.elements.iter_mut().for_each(|element| element.terminal.as_mut().unwrap().command = "claude".into());
    app.switch_space(&app.space_named("INV-163").unwrap()).unwrap();
    app.set_pane(Some(Pane::Doubts));
    panel_after(&mut app, &ctx, 16);
    let asks = json!({ "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": { "command": "cargo test" }, "session_id": "s1" });
    let replies: Vec<_> = ids.iter().map(|_| std::sync::mpsc::channel()).collect();

    for (id, (reply, _)) in ids.iter().zip(&replies) {
        app.take_hook(id, &asks, Some(reply.clone()));
    }

    let shown = panel_after(&mut app, &ctx, 0);
    let allow = button_at(&shown, "Permitir");

    assert!(shown.iter().any(|(_, text, _)| text.contains("espaço INV-184")), "{shown:?}");
    pane_click(&mut app, &ctx, allow);
    assert_eq!(app.hooks.pending.len(), 2, "the click right after the cards came does not count");
    panel_after(&mut app, &ctx, 12);
    // a double click: the first answers, the second finds the buttons held
    pane_click(&mut app, &ctx, allow);
    pane_click(&mut app, &ctx, allow);
    assert_eq!(app.hooks.pending.len(), 1, "one answered, the other card untouched");
    assert_eq!(app.space_name(&app.scope_key()), "INV-163", "and no Abrir clicked by accident");
    assert_eq!(replies.iter().filter(|(_, answer)| answer.try_recv().is_ok_and(|said| said.unwrap().contains("allow"))).count(), 1);
    let _ = fs::remove_dir_all(dir);
}

/// Abrir on a chat of another space with no card on the canvas shown: its conversation opens.
#[test]
fn abrir_opens_the_conversation_of_a_chat_with_no_card() {
    let ctx = Context::default();
    let (mut app, dir, _) = super::spaces_away::two_spaces("pendencias-abrir");
    let options = json!([{ "label": "Postgres" }, { "label": "SQLite" }]);
    let (luna, _answer) = asking_chat(&mut app, json!([{ "question": "Quais bancos?", "options": options, "multiSelect": true }]));

    app.set_pane(Some(Pane::Doubts));
    let shown = panel_after(&mut app, &ctx, 16);

    assert!(!shown.iter().any(|(role, text, _)| *role == Role::Button && text == "Postgres"), "several to pick: answered in the conversation");
    assert!(!app.chat_open);
    pane_click(&mut app, &ctx, button_at(&shown, "Abrir"));
    assert!(app.chat_open && app.chat_agent.as_deref() == Some(luna.as_str()), "the conversation, where the question is answered");
    let _ = fs::remove_dir_all(dir);
}

/// The MCP's `choice` goes by the option's text before its number, and says what was picked, for which question and
/// the question that is left.
#[test]
fn a_choice_is_the_options_text_before_its_number() {
    let (mut app, dir, _) = super::spaces_away::two_spaces("pendencias-choice");
    let label = |text: &str| json!({ "label": text });
    let how_many = json!({ "question": "Quantas réplicas?", "options": [label("2"), label("4"), label("1")] });
    let which = json!({ "question": "Qual banco?", "options": [label("Postgres"), label("SQLite")] });
    let (_, answer) = asking_chat(&mut app, json!([how_many, which]));

    assert_eq!(app.act("demands", &json!({ "agent": "Luna", "choice": "1" })).unwrap(), "Luna: 1 (Quantas réplicas?). Falta responder: Qual banco?");
    assert!(answer.try_recv().is_err(), "a question left");
    assert_eq!(app.act("demands", &json!({ "choice": "2" })).unwrap(), "Luna: SQLite (Qual banco?).", "no option reads 2: the second");
    let said = answer.try_recv().unwrap().unwrap();

    assert!(said.contains(r#""Quantas réplicas?":"1""#) && said.contains(r#""Qual banco?":"SQLite""#), "{said}");
    let _ = fs::remove_dir_all(dir);
}

/// A terminal off view whose hook holds a permission: Permitir and Negar on its card, with its space; the MCP's
/// `demands` lists the choices and takes one by its text or its number.
#[test]
fn a_permission_of_a_terminal_off_view_is_answered_by_choice() {
    let (mut app, dir, _) = super::spaces_away::two_spaces("pendencias-terminal");
    let id = super::spaces_away::terminal(&mut app, "Revisor");

    app.scene.elements.last_mut().unwrap().terminal.as_mut().unwrap().command = "claude".into();
    let asks = json!({ "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": { "command": "cargo test" }, "session_id": "s1" });
    let (reply, answer) = std::sync::mpsc::channel();

    app.take_hook(&id, &asks, Some(reply));
    app.switch_space(&app.space_named("INV-163").unwrap()).unwrap();
    assert!(app.away.contains_key(&id), "the terminal runs off view");
    let pending = app.pending(None);

    assert_eq!(pending.len(), 1);
    assert_eq!((pending[0].name.as_str(), pending[0].space.as_str()), ("Revisor", "INV-184"));
    assert_eq!((pending[0].line.as_str(), pending[0].choices().as_str()), ("pede permissão: Bash: cargo test", "Permitir | Negar"));
    assert_eq!(app.pending_count(), 1);
    assert!(app.act("demands", &json!({})).unwrap().contains("Revisor (INV-184)"));
    assert!(app.act("demands", &json!({ "agent": "Revisor", "choice": "Talvez" })).unwrap_err().contains("Permitir | Negar"));
    assert!(app.act("demands", &json!({ "choice": "2" })).unwrap().contains("negado"), "the only one waiting, by number");
    assert!(answer.try_recv().unwrap().unwrap().contains("deny"));
    assert!(app.pending(None).is_empty());
    assert!(app.act("demands", &json!({ "agent": "Revisor", "choice": "Permitir" })).is_err(), "nothing left to answer");
    let _ = fs::remove_dir_all(dir);
}

/// The answer to a doubt of a terminal that runs in a space off view is typed into it, and the doubt leaves the panel.
#[test]
fn a_doubts_answer_is_sent_to_a_terminal_off_view() {
    let (mut app, dir, _) = super::spaces_away::two_spaces("pendencias-envio");
    let id = super::spaces_away::terminal(&mut app, "Revisor");
    let program = if cfg!(windows) { ("powershell", &["-NoProfile", "-Command", "Start-Sleep 30"][..]) } else { ("sh", &["-c", "sleep 30"][..]) };

    app.terminals.insert(id.clone(), Ok(crate::terminal::TerminalSession::spawn("", "", (40, 5), None, vec![], Some(program), 10_000).unwrap()));
    app.act("doubts", &json!({ "action": "add", "asker": id, "questions": ["Posso apagar os testes antigos?"] })).unwrap();
    app.act("doubts", &json!({ "action": "answer", "id": 1, "answer": "Pode" })).unwrap();
    app.switch_space(&app.space_named("INV-163").unwrap()).unwrap();
    assert!(app.away.contains_key(&id), "the terminal runs off view");
    assert_eq!(app.doubts_send(&id, false).unwrap(), "Enviado a Revisor.");
    let typed = app.returned_prompts.1.recv_timeout(std::time::Duration::from_secs(10)).expect("the prompt typed into the terminal");

    assert_eq!((typed.id.as_str(), typed.why.as_str()), (id.as_str(), ""));
    assert!(typed.text.contains("Posso apagar os testes antigos?") && typed.text.contains("→ Pode"), "{}", typed.text);
    assert!(app.doubts.list.is_empty(), "the sent one leaves the panel");
    app.terminals.clear();
    let _ = fs::remove_dir_all(dir);
}
