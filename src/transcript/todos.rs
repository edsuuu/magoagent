//! The steps an agent planned and how each stands, heard from its own tools: Claude Code's `TodoWrite` (the whole list
//! at each call) and `TaskCreate` / `TaskUpdate` (one at a time, its id in the answer), Codex's `todo_list` item.
//! The shapes are theirs, undocumented: anything unexpected is skipped.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TodoStatus {
    Pending,
    InProgress,
    Completed,
}

/// One step of the agent's plan.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Todo {
    /// Claude Code's task id (`TaskCreate`); empty for a list that comes whole.
    pub(crate) id: String,
    pub(crate) text: String,
    pub(crate) status: TodoStatus,
}

fn status(value: &Value) -> Option<TodoStatus> {
    match value.as_str()? {
        "pending" => Some(TodoStatus::Pending),
        "in_progress" => Some(TodoStatus::InProgress),
        "completed" => Some(TodoStatus::Completed),
        _ => None,
    }
}

/// A call of tool `name` with `input`: `TodoWrite` replaces the list, `TaskUpdate` changes one of its tasks (or takes
/// it away, "deleted"). A task not in the list (created before what was read of the file) is not made up.
pub(crate) fn called(todos: &mut Vec<Todo>, name: &str, input: &Value) {
    match name {
        "TodoWrite" => {
            let Some(list) = input["todos"].as_array() else { return };
            let one = |todo: &Value| Some(Todo { id: String::new(), text: todo["content"].as_str()?.into(), status: status(&todo["status"])? });

            *todos = list.iter().filter_map(one).collect();
        }
        "TaskUpdate" => {
            let Some(id) = input["taskId"].as_str() else { return };

            if input["status"] == "deleted" {
                todos.retain(|todo| todo.id != id);

                return;
            }

            let Some(todo) = todos.iter_mut().find(|todo| todo.id == id) else { return };

            if let Some(text) = input["subject"].as_str() {
                todo.text = text.into();
            }

            if let Some(new) = status(&input["status"]) {
                todo.status = new;
            }
        }
        _ => {}
    }
}

/// A new turn (the person's message): a plan all done is over, one with steps left goes on.
pub(crate) fn new_turn(todos: &mut Vec<Todo>) {
    if todos.iter().all(|todo| todo.status == TodoStatus::Completed) {
        todos.clear();
    }
}

/// The answer to a call of tool `name` (the line's `toolUseResult`): `TaskCreate`'s says the new task's id and subject.
/// A first task after a list all done starts a new plan.
// ponytail: a line with more than one tool_result carries no `toolUseResult` for each (the caller gives Null): a
// TaskCreate answered so makes no step; take the id from the answer's text if Claude Code is seen doing that.
pub(crate) fn answered(todos: &mut Vec<Todo>, name: &str, result: &Value) {
    let (Some(id), Some(text), "TaskCreate") = (result["task"]["id"].as_str(), result["task"]["subject"].as_str(), name) else { return };

    new_turn(todos);

    if todos.iter().any(|todo| todo.id == id) {
        return;
    }

    todos.push(Todo { id: id.into(), text: text.into(), status: TodoStatus::Pending });
}

/// Codex's `todo_list` item (`items`: text and whether it is done), the whole list each time. Codex does not say
/// which one it is at: the first not done is.
pub(crate) fn codex_list(todos: &mut Vec<Todo>, item: &Value) {
    let Some(list) = item["items"].as_array() else { return };
    let mut current = true;

    let one = |todo: &Value| {
        let status = match todo["completed"].as_bool()? {
            true => TodoStatus::Completed,
            false if std::mem::take(&mut current) => TodoStatus::InProgress,
            false => TodoStatus::Pending,
        };

        Some(Todo { id: String::new(), text: todo["text"].as_str()?.into(), status })
    };

    *todos = list.iter().filter_map(one).collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn states(todos: &[Todo]) -> Vec<(&str, TodoStatus)> {
        todos.iter().map(|todo| (todo.text.as_str(), todo.status)).collect()
    }

    #[test]
    fn a_todo_write_replaces_the_list() {
        let mut todos = Vec::new();

        called(
            &mut todos,
            "TodoWrite",
            &json!({"todos": [{"content": "ler", "status": "completed", "activeForm": "Lendo"}, {"content": "escrever", "status": "in_progress"}]}),
        );

        assert_eq!(states(&todos), [("ler", TodoStatus::Completed), ("escrever", TodoStatus::InProgress)]);

        called(&mut todos, "TodoWrite", &json!({"todos": [{"content": "testar", "status": "pending"}, {"content": 3}, {"content": "x", "status": "novo"}]}));
        assert_eq!(states(&todos), [("testar", TodoStatus::Pending)], "an item of another shape is skipped");

        // not a list: nothing changes
        called(&mut todos, "TodoWrite", &json!({"todos": "nada"}));
        called(&mut todos, "Bash", &json!({"command": "ls"}));
        assert_eq!(todos.len(), 1);
    }

    #[test]
    fn tasks_are_created_by_their_answer_and_updated_by_id() {
        let mut todos = Vec::new();

        answered(&mut todos, "TaskCreate", &json!({"task": {"id": "1", "subject": "ler"}}));
        answered(&mut todos, "TaskCreate", &json!({"task": {"id": "2", "subject": "escrever"}}));
        // the same answer read twice, another tool's answer with a task, an answer with no task
        answered(&mut todos, "TaskCreate", &json!({"task": {"id": "2", "subject": "escrever"}}));
        answered(&mut todos, "Agent", &json!({"task": {"id": "9", "subject": "outro"}}));
        answered(&mut todos, "TaskCreate", &json!({"stdout": "ok"}));
        assert_eq!(states(&todos), [("ler", TodoStatus::Pending), ("escrever", TodoStatus::Pending)]);

        called(&mut todos, "TaskUpdate", &json!({"taskId": "1", "status": "completed"}));
        called(&mut todos, "TaskUpdate", &json!({"taskId": "2", "status": "in_progress", "subject": "escrever tudo"}));
        // a task never read and a status never seen change nothing
        called(&mut todos, "TaskUpdate", &json!({"taskId": "7", "status": "completed"}));
        called(&mut todos, "TaskUpdate", &json!({"taskId": "1", "status": "parado"}));
        assert_eq!(states(&todos), [("ler", TodoStatus::Completed), ("escrever tudo", TodoStatus::InProgress)]);

        called(&mut todos, "TaskUpdate", &json!({"taskId": "1", "status": "deleted"}));
        called(&mut todos, "TaskUpdate", &json!({"taskId": "2", "status": "completed"}));
        assert_eq!(states(&todos), [("escrever tudo", TodoStatus::Completed)]);

        // a plan all done gives way to the next one
        answered(&mut todos, "TaskCreate", &json!({"task": {"id": "3", "subject": "de novo"}}));
        assert_eq!(states(&todos), [("de novo", TodoStatus::Pending)]);
    }

    #[test]
    fn a_codex_list_is_at_its_first_item_not_done() {
        let mut todos = vec![Todo { id: String::new(), text: "velho".into(), status: TodoStatus::Pending }];
        let item = json!({"id": "t1", "type": "todo_list", "items": [{"text": "a", "completed": true}, {"text": "b", "completed": false}, {"text": "c", "completed": false}]});

        codex_list(&mut todos, &item);
        assert_eq!(states(&todos), [("a", TodoStatus::Completed), ("b", TodoStatus::InProgress), ("c", TodoStatus::Pending)]);

        codex_list(&mut todos, &json!({"type": "todo_list"}));
        assert_eq!(todos.len(), 3, "no list: kept");
    }
}
