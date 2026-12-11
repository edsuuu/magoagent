use super::*;

/// O evento que a ponte manda no lugar do relay quando a conexão dele cai antes da resposta: quem esperava a pessoa foi
/// respondido em outro lugar (no terminal). Leva o `mago_request` do pedido.
pub(crate) const HOOK_GONE: &str = "MagoHookGone";
/// De quanto em quanto tempo a ponte confere se o relay que espera ainda está conectado.
const CLIENT_POLL: Duration = Duration::from_millis(100);
/// How the messages of the outbox reach Claude Code: the reason of the Stop hook's block, over what the person wrote.
pub(crate) const MESSAGE_FRAME: &str = "Mensagem da pessoa pelo MagoAgent:";
/// De quanto em quanto tempo um `ask` confere se o terminal ocupado ficou livre.
const BUSY_POLL: Duration = Duration::from_millis(250);

/// Why a command stops while the caller's workspace is off view. A page lives only while its workspace is on screen: the
/// agent is told to go on with another browser instead of waiting for the person.
fn off_view(space: &str, cmd: &str) -> String {
    // the command as it is typed (`note create`), not the bridge's name for it
    let typed = cmd.replace('_', " ");

    format!(
        "O espaço \"{space}\" deste terminal não está aberto na tela: abra-o no MagoAgent para usar {typed}. Com ele fora da tela, list, check, ask, note read, notify, tasks e os navegadores ligados a você continuam funcionando."
    )
}

/// O que `magoagent hook` mandou vai para o app. Quando o hook espera a pessoa (`wait`), o pedido ganha um número
/// (`mago_request`) e a resposta volta por aqui; sem resposta no prazo, ou com o pedido solto pelo app, não há o que
/// imprimir. `gone` diz se o relay desligou: aí o app é avisado (`HOOK_GONE`) para tirar o que mostrava. O `Stop` de
/// uma sessão com mensagens na fila (`Shared::outbox`) leva todas como a resposta do hook.
pub(super) fn relay_hook(request: &Value, shared: &Mutex<Shared>, sender: &mpsc::Sender<UiCommand>, gone: &dyn Fn() -> bool) -> Result<String, String> {
    let from = request["from"].as_str().unwrap_or_default();
    let wait = Duration::from_secs_f64(request["wait"].as_f64().unwrap_or(0.0).clamp(0.0, 600.0));
    let send = |payload: Value, reply| sender.send(UiCommand::Hook { from: from.into(), payload, reply }).map_err(|_| "o app fechou".to_string());
    let mut payload = request["payload"].clone();

    if let Some(answer) = deliver(shared, &mut payload) {
        // the messages go to Claude Code even with the app gone: the event is only for the pill
        let _ = send(payload, None);

        return Ok(answer);
    }

    if wait.is_zero() {
        send(payload, None)?;

        return Ok(String::new());
    }

    let number = new_id();

    if let Some(fields) = payload.as_object_mut() {
        fields.insert("mago_request".into(), number.clone().into());
    }

    let session = payload["session_id"].clone();
    let (reply, answers) = mpsc::channel();

    send(payload, Some(reply))?;
    let deadline = Instant::now() + wait;

    loop {
        let left = deadline.saturating_duration_since(Instant::now());

        match answers.recv_timeout(left.min(CLIENT_POLL)) {
            Ok(answer) => return Ok(answer.unwrap_or_default()),
            // no answer in time, or the app let it go: nothing to print
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(String::new()),
            Err(mpsc::RecvTimeoutError::Timeout) if left <= CLIENT_POLL => return Ok(String::new()),
            Err(mpsc::RecvTimeoutError::Timeout) if gone() => {
                send(json!({ "hook_event_name": HOOK_GONE, "mago_request": number, "session_id": session }), None)?;

                return Ok(String::new());
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

/// The turn of a session ends (`Stop`, not `StopFailure`) with messages waiting for it: they leave the outbox, all at
/// once and only this time, as the hook's answer that blocks the stop (Claude Code goes on with the reason), and the
/// event tells the app how many went (`mago_delivered`).
fn deliver(shared: &Mutex<Shared>, payload: &mut Value) -> Option<String> {
    if hook_name(payload) != "Stop" {
        return None;
    }

    let session = payload["session_id"].as_str().filter(|session| !session.is_empty())?;
    let messages = locked(shared).outbox.remove(session).filter(|messages| !messages.is_empty())?;

    payload["mago_delivered"] = messages.len().into();
    Some(json!({ "decision": "block", "reason": format!("{MESSAGE_FRAME}\n{}", messages.join("\n\n")) }).to_string())
}

pub(crate) fn handle(request: &Value, shared: &Mutex<Shared>, sender: &mpsc::Sender<UiCommand>) -> Result<String, String> {
    // who speaks, as the token says
    let who = request["from"].as_str().unwrap_or_default();
    let name = request["name"].as_str().unwrap_or_default();
    let text = request["text"].as_str().unwrap_or_default();

    // a terminal of a workspace off view sees its own drawing (as it left the screen), and only
    // reads and talks: what changes the drawing or a page waits for its workspace to be open.
    // A chat belongs to no workspace: it builds on the canvas shown, and finds names in its card's space first (`home`)
    // ponytail: those nodes are frozen while off view (a note its MCP writes shows on return); upgrade: re-read the space's file on change
    let (nodes, away, chat) = {
        let shared = locked(shared);
        let chat = shared.chats.get(who).cloned();

        match shared.away.values().find(|(_, nodes)| chat.is_none() && !who.is_empty() && nodes.iter().any(|n| n.id == who)) {
            Some((space, nodes)) => (nodes.clone(), Some(space.clone()), chat),
            None => (shared.nodes.clone(), None, chat),
        }
    };

    // a chat with no card on the canvas shown speaks from outside it, as it always did
    let from = if chat.is_some() && !nodes.iter().any(|n| n.id == who) { "" } else { who };
    // what it builds (a recruit, a portal, a rope of its own) hangs from its card all the same: the
    // app puts the Maestro's card on the canvas when it is not there (app/terminal.rs)
    let builder = if chat.is_some() { who } else { from };
    let cmd = request["cmd"].as_str().unwrap_or_default();

    if chat.is_none()
        && nodes.iter().any(|node| node.id == from && !node.maestro)
        && matches!(cmd, "show" | "set_folder" | "screenshot" | "review" | "look" | "raise")
    {
        return Err("Só um terminal da Luna (ou um chat) pode usar esse comando.".into());
    }

    // a chat, or an MCP outside the app, is tied to no canvas: what the one shown lacks it finds in the spaces off view
    let roaming = away.is_none() && (chat.is_some() || who.is_empty());

    // its tasks, its questions and the shared notes are no part of the drawing, and its pages stay loaded off view
    // (`away_portals`): they go on with the workspace off screen
    let apart = cmd == "act" && matches!(request["action"].as_str(), Some("tasks" | "doubts" | "memory" | "performance" | "binder"))
        || (cmd.starts_with("portal_") && cmd != "portal_create")
        || cmd == "vault_fill";

    if let Some(space) = away
        && !apart
        && !matches!(cmd, "list" | "check" | "ask" | "note_read" | "notify" | "hook")
    {
        // an action by its own name (`file_tree`), not the bridge's `act`
        return Err(off_view(&space, request["action"].as_str().filter(|_| cmd == "act").unwrap_or(cmd)));
    }

    let elsewhere = |name: &str, kind: NodeKind| if roaming { find_away(&locked(shared).away, who, name, kind) } else { None };
    // a chat that sees the whole canvas shown (its card off view, or roped to nothing here) means its own team first:
    // what its card is roped to in its space off view, before a namesake of another space on screen
    // ponytail: names only, so a node on screen with the name of one of its own is out of its reach; upgrade: take a node's id or a space in `name`
    let sees_all = chat.is_some() && chat::outside(&nodes, from);
    let home = |name: &str, kind: NodeKind| if sees_all { find_roped(&locked(shared).away, who, name, kind) } else { None };

    // what only reads or talks reaches a space off view
    let reach = |name: &str, kind: NodeKind| match home(name, kind) {
        Some((_, node)) => Ok(node),
        None => find(&nodes, from, name, kind).or_else(|why| elsewhere(name, kind).map(|(_, node)| node).ok_or(why)),
    };

    let off = |(space, node): (String, Node)| {
        format!("\"{}\" está no espaço \"{space}\", fora da tela: abra-o (workspaces switch) para usar {}.", node.name, cmd.replace('_', " "))
    };

    // what changes the drawing or drives a page needs it on screen: found off view, the answer says where it is
    let shown = |name: &str, kind: NodeKind| match home(name, kind) {
        Some(found) => Err(off(found)),
        None => find(&nodes, from, name, kind).map_err(|why| elsewhere(name, kind).map_or(why, off)),
    };

    let handle_of = |node: &Node| locked(shared).terminals.get(&node.id).cloned().ok_or("esse terminal não está rodando");
    let send = |command: UiCommand| sender.send(command).map_err(|_| "o app fechou".to_string());
    let answer = |rx: mpsc::Receiver<Result<String, String>>| rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "o app não respondeu".to_string())?;

    // `connect` reaches the whole canvas, not only what is roped to the caller: building the team is the point
    let anywhere = |n: &str| {
        let exact = nodes.iter().find(|x| x.name == n);

        exact
            .or_else(|| nodes.iter().find(|x| x.name.to_lowercase() == n.trim().to_lowercase()))
            .map(|x| x.id.clone())
            .ok_or(format!("Nada chamado \"{n}\" no canvas."))
    };

    // a child agent builds nothing: only a Maestro recruits, opens portals and connects
    if matches!(request["cmd"].as_str(), Some("recruit" | "portal_create" | "connect")) && nodes.iter().any(|n| n.id == from && !n.maestro) {
        return Err("Só um terminal da Luna pode criar terminais, navegadores ou conexões.".into());
    }

    match request["cmd"].as_str().unwrap_or_default() {
        "list" => {
            let mut spaces: Vec<(String, Vec<Node>)> = if roaming { locked(shared).away.values().cloned().collect() } else { Vec::new() };

            spaces.sort_by(|a, b| a.0.cmp(&b.0));
            // such a chat lists the space of its card first: its team is there, not on screen
            let home = spaces.iter().position(|(_, nodes)| sees_all && nodes.iter().any(|n| n.id == who)).map(|i| spaces.remove(i));

            let mut out = match home {
                Some((space, team)) => {
                    format!("Seu espaço \"{space}\" (fora da tela):\n{}\n\nNa tela:\n{}", describe(&team, who, shared), describe(&nodes, from, shared))
                }
                None => describe(&nodes, from, shared),
            };

            for (space, nodes) in spaces {
                // by the ropes of the chat's card there, when it has one
                let me = if nodes.iter().any(|n| n.id == who) { who } else { "" };

                if !reachable(&nodes, me).is_empty() {
                    out += &format!("\n\nEspaço \"{space}\" (fora da tela):\n{}", describe(&nodes, me, shared));
                }
            }

            Ok(out)
        }
        "check" => {
            let target = reach(name, NodeKind::Terminal)?;

            if target.kind == NodeKind::Chat {
                let (reply, rx) = mpsc::channel();

                send(UiCommand::CheckChat { id: target.id, reply })?;

                return answer(rx);
            }

            Ok(handle_of(&target)?.screen_text())
        }
        "ask" => {
            let target = reach(name, NodeKind::Terminal)?;

            if target.id == who {
                return Err("um agente não pode perguntar a si mesmo".into());
            }

            let to_chat = target.kind == NodeKind::Chat;

            if to_chat && request["raw"] == true {
                return Err(format!("\"{}\" é um chat: não recebe teclas, só perguntas.", target.name));
            }

            let timeout = Duration::from_secs_f64(request["timeout"].as_f64().unwrap_or(600.0).clamp(1.0, 3600.0));
            let deadline = Instant::now() + timeout;
            let pair = (from.to_string(), target.id.clone());
            // a chat with no card here still asks by its name
            let asker = nodes.iter().find(|n| n.id == from).map(|n| n.name.as_str()).or(chat.as_deref()).unwrap_or("um agente fora do canvas");

            let transcript = loop {
                let mut shared = locked(shared);

                // two questions at once would mix in its typing box and in its answer
                if let Some((asker, _)) = shared.asking.iter().find(|(_, asked)| *asked == target.id) {
                    let who = nodes.iter().find(|n| n.id == *asker).map_or("outro agente", |n| n.name.as_str());

                    return Err(format!("\"{}\" já está respondendo a {who}: espere essa resposta ou leia a tela com check.", target.name));
                }

                // busy with something else (or an ask that timed out): the words would queue behind
                // it and its answer mix with that work's, so the question waits here for it to be free,
                // as long as the asker waits; keys (`raw`) go at once, to interrupt it.
                // A busy chat keeps the question in its line instead (app/chat/ask.rs)
                let busy = !to_chat && request["raw"] != true && matches!(shared.states.get(&target.id), Some(AgentState::Working(_) | AgentState::Active(_)));

                if !busy {
                    shared.asking.push(pair.clone());

                    break shared.transcripts.get(&target.id).cloned();
                }

                // still busy when the asker stops waiting: the question waits in its line, and goes once it is free
                if Instant::now() >= deadline {
                    drop(shared);
                    send(UiCommand::QueueAsk { from: who.into(), to: target.id.clone(), asker: asker.into(), text: text.trim().into() })?;

                    let back =
                        if chat.is_some() { "a resposta chega neste chat sozinha quando ele terminar a vez" } else { "leia a resposta depois com check" };

                    return Ok(format!(
                        "\"{}\" continua trabalhando: a pergunta ficou na fila dele e vai assim que ele ficar livre; {back}. Não pergunte de novo.",
                        target.name
                    ));
                }

                drop(shared);
                std::thread::sleep(BUSY_POLL);
            };

            // what is left of the asker's wait, once the question went
            let timeout = deadline.saturating_duration_since(Instant::now()).max(Duration::from_secs(1));

            let _asking = Asking(shared, pair.clone());

            // kept once typed, as the asker's for the chat and an event
            let delivered = || {
                let mut shared = locked(shared);

                shared.asked.push((target.id.clone(), text.trim().to_string(), asker.to_string()));
                let extra = shared.asked.len().saturating_sub(50);

                shared.asked.drain(..extra);
                let what = tool_summary(if request["raw"] == true { "teclas" } else { "pergunta" }, &json!({ "prompt": text }));

                shared.events.push((from.to_string(), target.id.clone(), what));
            };

            let answer = if to_chat {
                chat::ask(&target, from, asker, text, timeout, sender)
            } else {
                handle_of(&target)
                    .map_err(String::from)
                    .and_then(|h| ask(&h, text, request["raw"] == true, timeout, transcript, delivered).map_err(|why| format!("\"{}\" {why}", target.name)))
            };

            let mut shared = locked(shared);

            let what = match &answer {
                Ok((Asked::Answered, _)) => "respondeu",
                Ok((Asked::StillWorking, _)) => "ainda trabalha na pergunta",
                Ok((Asked::Waiting, _)) => "parou numa pergunta no próprio terminal",
                Ok((Asked::Exited, _)) => "encerrou sem responder",
                Ok((Asked::Silent, _)) => "não reagiu à pergunta",
                Err(_) => "não recebeu a pergunta",
            };

            // what went back to the asker: the answer, or why there is none
            let what = if from.is_empty() { format!("{what} (a quem perguntou de fora do canvas)") } else { what.to_string() };

            shared.events.push((target.id.clone(), from.to_string(), what));
            answer.map(|(_, text)| text)
        }
        "note_read" => Ok(reach(name, NodeKind::Note)?.text),
        "note_write" => {
            let note = shown(name, NodeKind::Note)?;

            sender.send(UiCommand::WriteNote { id: note.id, text: text.into() }).map_err(|_| "o app fechou")?;
            Ok(format!("Nota \"{}\" atualizada.", note.name))
        }
        "note_create" => {
            if from.is_empty() {
                return Err("crie notas de dentro de um terminal do MagoAgent".into());
            }

            sender.send(UiCommand::CreateNote { from: from.into(), text: text.into() }).map_err(|_| "o app fechou")?;
            Ok("Nota criada e conectada a este terminal.".into())
        }
        "portal_navigate" => {
            let portal = reach(name, NodeKind::Portal)?;
            let url = normalize_url(text);

            sender.send(UiCommand::PortalNavigate { id: portal.id, url: url.clone() }).map_err(|_| "o app fechou")?;
            Ok(format!("Navegador \"{}\" abrindo {url}.", portal.name))
        }
        "portal_history" => {
            let action = request["action"].as_str().unwrap_or_default();

            let Some(did) = portal_history_action(action) else {
                return Err("ação de histórico desconhecida: use back, forward ou reload".into());
            };

            let portal = reach(name, NodeKind::Portal)?;

            sender.send(UiCommand::PortalHistory { id: portal.id, action: action.into() }).map_err(|_| "o app fechou")?;
            Ok(format!("Navegador \"{}\" {did}.", portal.name))
        }
        cmd @ ("portal_text" | "portal_eval" | "portal_console" | "portal_shot" | "portal_click" | "portal_fill" | "vault_fill" | "portal_wait"
        | "portal_scroll") => {
            // a vault login goes to the portal open on that site; the secret in `text` is typed and never kept
            let portal =
                if cmd == "vault_fill" { portal_of_site(&nodes, from, request["site"].as_str().unwrap_or_default())? } else { reach(name, NodeKind::Portal)? };

            // a picture is the app's to take, not a script's
            if cmd == "portal_shot" {
                let (reply, picture) = mpsc::channel();

                sender.send(UiCommand::PortalShot { id: portal.id, reply }).map_err(|_| "o app fechou")?;

                return picture.recv_timeout(Duration::from_secs(20)).map_err(|_| "o app não respondeu")?;
            }

            let script = match cmd {
                "portal_text" => "document.body ? document.body.innerText : ''".into(),
                "portal_eval" => portal_eval_script(text),
                "portal_console" => crate::app::browser::console::read_script(request["level"].as_str(), request["clear"].as_bool().unwrap_or(false))?,
                "portal_wait" => {
                    let selector = request["selector"].as_str().unwrap_or_default();
                    let timeout = Duration::from_millis(request["timeout_ms"].as_u64().unwrap_or(5000).min(30_000));

                    return portal_wait(selector, timeout, |script| {
                        let (reply, answer) = mpsc::channel();

                        sender.send(UiCommand::PortalEval { id: portal.id.clone(), script: script.into(), reply }).map_err(|_| "o app fechou".to_string())?;
                        answer.recv_timeout(Duration::from_secs(2)).map_err(|_| "a página não respondeu".to_string())?
                    });
                }
                "portal_scroll" => portal_scroll_script(request["selector"].as_str(), request["dy"].as_i64()),
                _ => {
                    let who = nodes.iter().find(|n| n.id == from).map_or("IA", |n| n.name.as_str());

                    cursor_script(who, request["selector"].as_str().unwrap_or_default(), matches!(cmd, "portal_fill" | "vault_fill").then_some(text))
                }
            };

            let (reply, answer) = mpsc::channel();

            sender.send(UiCommand::PortalEval { id: portal.id, script, reply }).map_err(|_| "o app fechou")?;
            let timeout = if cmd == "portal_wait" { Duration::from_secs(35) } else { Duration::from_secs(20) };
            let json = answer.recv_timeout(timeout).map_err(|_| "a página não respondeu")??;

            if cmd == "portal_console" {
                return Ok(crate::app::browser::console::format_response(&json));
            }

            // strings come back JSON-quoted; plain text reads better
            Ok(serde_json::from_str::<Value>(&json).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or(json))
        }
        "recruit" | "portal_create" if builder.is_empty() => Err("isso só funciona de dentro de um terminal do MagoAgent".into()),
        "recruit" => {
            let (reply, rx) = mpsc::channel();
            let command = if text.trim().is_empty() { "claude" } else { text };
            // the model and effort the Maestro picked, as its agent's own flags (maestro/tuning.rs)
            let tuned = |key: &str| request[key].as_str().unwrap_or_default().to_string();
            let command = crate::app::maestro::tuning::with_tuning(command, &tuned("model"), &tuned("effort"));

            send(UiCommand::Recruit {
                from: builder.into(),
                name: name.into(),
                command,
                worktree: request["worktree"] == true,
                mode: request["mode"].as_str().and_then(AgentMode::parse),
                reply,
            })?;

            answer(rx)
        }
        "portal_create" => {
            let (reply, rx) = mpsc::channel();

            send(UiCommand::CreatePortal { from: builder.into(), url: text.into(), name: name.into(), reply })?;
            answer(rx)
        }
        "connect" => {
            let to = request["to"].as_str().unwrap_or_default();

            let (a, b) = match to {
                "" if builder.is_empty() => return Err("diga as duas pontas: connect <a> <b>".into()),
                "" => (builder.to_string(), anywhere(name)?),
                to => (anywhere(name)?, anywhere(to)?),
            };

            if a == b {
                return Err("as duas pontas são a mesma coisa".into());
            }

            let (reply, rx) = mpsc::channel();

            send(UiCommand::Connect { a, b, reply })?;
            answer(rx)
        }
        "raise" => {
            send(UiCommand::Raise)?;
            Ok("Janela de volta.".into())
        }
        "notify" => {
            send(UiCommand::Notify { from: from.into(), text: text.into() })?;
            Ok("Aviso mostrado.".into())
        }
        "show" => {
            send(UiCommand::Show { screen: text.into() })?;
            Ok(format!("Mostrando {}.", if text.is_empty() { "o canvas" } else { text }))
        }
        "set_folder" => {
            let (reply, rx) = mpsc::channel();

            send(UiCommand::SetFolder { path: text.into(), reply })?;
            answer(rx)
        }
        "screenshot" => {
            let (reply, rx) = mpsc::channel();

            send(UiCommand::Screenshot { reply })?;
            answer(rx)
        }
        "review" => {
            let (reply, rx) = mpsc::channel();

            send(UiCommand::Review { path: text.into(), reply })?;
            answer(rx)
        }
        "act" => {
            let (reply, rx) = mpsc::channel();
            // who asked, as the token says: a task an agent makes or moves knows it (a chat's
            // agent is the Maestro, as it was before it had a token: no caller)
            let mut args = request["args"].clone();
            let action = request["action"].as_str().unwrap_or_default();

            // a terminal that is no Maestro reaches only the trees roped to it, its own tasks and questions (doubts) and the shared notes (memory,
            // binder: a recruit writes what it learned there, in the files the Maestro reads): what
            // changes the whole app, or acts on a name anywhere on the canvas, is for a Maestro or a chat
            if chat.is_none() && nodes.iter().any(|n| n.id == from && !n.maestro) {
                if !matches!(action, "file_tree" | "tasks" | "doubts" | "memory" | "performance" | "binder") {
                    return Err("Só um terminal da Luna (ou um chat) pode usar essa ação; um terminal comum só mexe nas árvores ligadas a ele.".into());
                }

                if action == "file_tree" {
                    // `aim` runs first so that a tree left unnamed means the roped one, never the app's choice
                    let object = args.as_object_mut().ok_or("args inválidos")?;

                    tree::aim(action, object, &nodes, from);
                    tree::confine(object, &nodes, from)?;
                }
            }

            if let Some(args) = args.as_object_mut() {
                args.insert("caller".into(), if chat.is_some() { "" } else { from }.into());
                // who asked, chat or terminal: what an action opens for it is roped to it
                args.insert("asker".into(), builder.into());
                // `file_tree` with no `tree` is the tree roped to who asks, a chat's too
                tree::aim(action, args, &nodes, from);
            }

            send(UiCommand::Act { action: action.into(), args, reply })?;
            answer(rx)
        }
        "ask_person" => {
            let (reply, rx) = mpsc::channel();

            send(UiCommand::AskPerson { from: who.into(), request: request["payload"].clone(), reply })?;
            // the person takes their time: an hour, then the agent hears no
            rx.recv_timeout(Duration::from_secs(3600)).map_err(|_| "a pessoa não respondeu".to_string())?
        }
        // pela conexão de verdade o `serve` chama `relay_hook` com quem vigia o relay
        "hook" => relay_hook(request, shared, sender, &|| false),
        "look" => {
            let (reply, rx) = mpsc::channel();

            send(UiCommand::Look { at: text.into(), zoom: request["zoom"].as_f64().map(|z| z as f32), reply })?;
            answer(rx)
        }
        // the IDE is gone: a file tree roped to the caller opens the file in its own editor pane, or searches the project
        cmd @ ("ide_open" | "ide_search") => {
            let tree = tree::named(&nodes, from, name).ok_or("Nenhuma árvore de arquivos conectada a você: ligue uma por corda (Vincular).")?;

            let args = if cmd == "ide_open" {
                let path = ide_path(Path::new(&tree.text), request["path"].as_str().unwrap_or_default())?;

                json!({ "action": "open", "tree": tree.id, "path": path.to_string_lossy(), "line": request["line"] })
            } else {
                json!({ "action": "find_in_files", "tree": tree.id, "query": text })
            };

            let (reply, rx) = mpsc::channel();

            send(UiCommand::Act { action: "file_tree".into(), args, reply })?;
            answer(rx)
        }
        other => Err(format!("comando desconhecido: {other}")),
    }
}

/// An `ask` in flight, taken out of `asking` however the call ends (a panic included).
struct Asking<'a>(&'a Mutex<Shared>, (String, String));

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        locked(self.0).asking.retain(|pair| *pair != self.1);
    }
}
