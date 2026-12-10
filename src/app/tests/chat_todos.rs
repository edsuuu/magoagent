use super::*;
use crate::app::chat::todos::{Mark, mark, shown, todo_band, todo_rows};
use crate::transcript::Transcript;
use crate::transcript::todos::{Todo, TodoStatus};

fn todo(text: &str, status: TodoStatus) -> Todo {
    Todo { id: String::new(), text: text.into(), status }
}

/// The plan Claude Code writes in the conversation's file (a task created, its answer with the id, its updates) and
/// the one Codex says in its events are the transcript's steps, read as the file grows.
#[test]
fn the_agents_plan_is_read_from_its_conversation() {
    let dir = std::env::temp_dir().join(format!("magoagent-todos-{}", uuid::Uuid::new_v4()));

    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("s.jsonl");
    let call = |id: &str, name: &str, input: Value| json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}});
    let answer = |id: &str, result: Value| json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": "ok"}]}, "toolUseResult": result});

    let lines = [
        call("a", "TaskCreate", json!({"subject": "ler", "description": "tudo", "activeForm": "Lendo"})),
        answer("a", json!({"task": {"id": "1", "subject": "ler"}})),
        call("b", "TaskCreate", json!({"subject": "escrever", "description": "tudo"})),
        answer("b", json!({"task": {"id": "2", "subject": "escrever"}})),
        call("c", "TaskUpdate", json!({"taskId": "1", "status": "in_progress"})),
        answer("c", json!({"success": true, "taskId": "1", "updatedFields": ["status"], "statusChange": {"from": "pending", "to": "in_progress"}})),
    ];

    fs::write(&file, lines.iter().map(|line| format!("{line}\n")).collect::<String>()).unwrap();
    let mut transcript = Transcript::new(file.clone());

    transcript.poll();

    let read = [
        Todo { id: "1".into(), text: "ler".into(), status: TodoStatus::InProgress },
        Todo { id: "2".into(), text: "escrever".into(), status: TodoStatus::Pending },
    ];

    assert_eq!(transcript.todos, read);

    // appended later: the list follows; a side agent's own tasks are not this one's
    let mut side = call("s", "TodoWrite", json!({"todos": [{"content": "do ajudante", "status": "pending"}]}));

    side["isSidechain"] = json!(true);
    let more = [call("d", "TaskUpdate", json!({"taskId": "1", "status": "completed"})), side];
    let mut all = fs::read_to_string(&file).unwrap();

    all.extend(more.iter().map(|line| format!("{line}\n")));
    fs::write(&file, all).unwrap();
    transcript.poll();
    assert_eq!(transcript.todos.iter().map(|todo| todo.status).collect::<Vec<_>>(), [TodoStatus::Completed, TodoStatus::Pending]);
    let _ = fs::remove_dir_all(dir);

    // Codex: the whole list in one event
    let mut codex = Transcript::new(PathBuf::new());
    let item = json!({"id": "t", "type": "todo_list", "items": [{"text": "a", "completed": true}, {"text": "b", "completed": false}]});

    crate::app::chat::direct::codex_event(&mut codex, &json!({"type": "item.updated", "item": item}), 1.0);
    assert_eq!(codex.todos, [todo("a", TodoStatus::Completed), todo("b", TodoStatus::InProgress)]);
}

/// The band says how far the plan is and each step by name; it goes away once all is done and the agent stopped, and a
/// long plan shows only the steps around where the agent is.
#[test]
fn the_plans_band_shows_the_steps_while_there_is_work_left() {
    let ctx = Context::default();
    let look = crate::app::chat::list::Look::new(true, &DrawingApp::default().colors());
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0));

    let texts_in = |todos: &[Todo], working: bool, rows: Option<usize>| {
        let mut drew = false;

        let output =
            ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| drew = todo_band(ui, todos, working, rows, &look, 0.0));

        let texts: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|shape| if let egui::Shape::Text(text) = &shape.shape { Some(text.galley.text().to_string()) } else { None })
            .collect();

        (drew, texts)
    };

    let texts = |todos: &[Todo], working: bool| texts_in(todos, working, Some(6));

    let plan = [todo("ler", TodoStatus::Completed), todo("escrever", TodoStatus::InProgress), todo("testar", TodoStatus::Pending)];
    let (drew, said) = texts(&plan, true);

    assert!(drew && ["Etapas", "1/3", "ler", "escrever", "testar"].iter().all(|text| said.iter().any(|one| one == text)), "{said:?}");
    // stopped in the middle: still there (its step left with the three dots)
    assert!(texts(&plan, false).0);

    let done = [todo("ler", TodoStatus::Completed)];

    assert!(texts(&done, true).0, "the agent still works");
    assert_eq!(texts(&done, false), (false, Vec::new()));
    assert_eq!(texts(&[], true), (false, Vec::new()));

    // short of room: fewer steps, then only the one it is at on the title's line, then no band
    let (_, two) = texts_in(&plan, true, Some(2));

    assert!(two.iter().any(|text| text == "escrever") && !two.iter().any(|text| text == "testar"), "{two:?}");
    let (drew, none) = texts_in(&plan, true, Some(0));

    assert!(drew && ["Etapas", "1/3", "escrever"].iter().all(|text| none.iter().any(|one| one == text)) && none.len() == 4, "{none:?}");
    assert_eq!(texts_in(&plan, true, None), (false, Vec::new()));
    assert_eq!([todo_rows(60.0), todo_rows(72.0), todo_rows(100.0), todo_rows(130.0), todo_rows(900.0)], [None, Some(0), Some(0), Some(2), Some(6)]);

    let mut long: Vec<Todo> = (0..10).map(|index| todo(&format!("etapa {index}"), TodoStatus::Completed)).collect();

    assert_eq!(shown(&long, 6), 4..10, "all done: the last ones");
    long[5..].iter_mut().for_each(|todo| todo.status = TodoStatus::Pending);
    assert_eq!(shown(&long, 6), 4..10);
    long[2..].iter_mut().for_each(|todo| todo.status = TodoStatus::Pending);
    assert_eq!(shown(&long, 6), 1..7, "from the one before where it is");
    assert_eq!(shown(&long, 2), 1..3);
    assert!(shown(&long, 0).is_empty());
    assert_eq!(shown(&long[..3], 6), 0..3);
}

/// Each state has its mark: a check on what is done, the spinner on the step the agent is at, three dots on a step it
/// left in the middle (it stopped), a ring on what is to come.
#[test]
fn each_step_is_marked_by_how_it_stands() {
    assert_eq!(mark(TodoStatus::Completed, true), Mark::Check);
    assert_eq!(mark(TodoStatus::Completed, false), Mark::Check);
    assert_eq!(mark(TodoStatus::InProgress, true), Mark::Spinner);
    assert_eq!(mark(TodoStatus::InProgress, false), Mark::Dots);
    assert_eq!(mark(TodoStatus::Pending, true), Mark::Ring);
    assert_eq!(mark(TodoStatus::Pending, false), Mark::Ring);
}

/// The person's next message ends a plan all done (it would come back whole, every step checked, while the agent works
/// on something else); one with steps left goes on. The same at a Codex turn's start.
#[test]
fn a_plan_all_done_is_over_at_the_next_turn() {
    let dir = std::env::temp_dir().join(format!("magoagent-todos-turn-{}", uuid::Uuid::new_v4()));

    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("s.jsonl");

    let write =
        |todos: Value| json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "w", "name": "TodoWrite", "input": {"todos": todos}}]}});

    let asks = json!({"type": "user", "message": {"content": "agora outra coisa"}});
    let mut all = format!("{}\n{asks}\n", write(json!([{"content": "a", "status": "completed"}, {"content": "b", "status": "in_progress"}])));

    fs::write(&file, &all).unwrap();
    let mut transcript = Transcript::new(file.clone());

    transcript.poll();
    assert_eq!(transcript.todos.len(), 2, "steps left: the plan goes on");

    all += &format!("{}\n", write(json!([{"content": "a", "status": "completed"}, {"content": "b", "status": "completed"}])));
    fs::write(&file, &all).unwrap();
    transcript.poll();
    assert_eq!(transcript.todos.len(), 2, "done, until the person writes");
    all += &format!("{asks}\n");
    fs::write(&file, &all).unwrap();
    transcript.poll();
    assert!(transcript.todos.is_empty());
    let _ = fs::remove_dir_all(dir);

    let mut codex = Transcript::new(PathBuf::new());
    let list = |done: bool| json!({"type": "item.updated", "item": {"id": "t", "type": "todo_list", "items": [{"text": "a", "completed": done}]}});

    crate::app::chat::direct::codex_event(&mut codex, &list(false), 1.0);
    crate::app::chat::direct::codex_event(&mut codex, &json!({"type": "turn.started"}), 2.0);
    assert_eq!(codex.todos.len(), 1);
    crate::app::chat::direct::codex_event(&mut codex, &list(true), 3.0);
    crate::app::chat::direct::codex_event(&mut codex, &json!({"type": "turn.started"}), 4.0);
    assert!(codex.todos.is_empty());
}
