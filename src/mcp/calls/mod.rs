//! MCP tool list and dispatch, plus `view`, `save_file` and `show_app`.

use super::*;
mod tools;
pub(crate) use tools::*;

pub(crate) fn call(name: &str, args: &Value) -> Value {
    let outcome = match name {
        "get_scene" => with_scene(false, |scene| Ok(text(describe(scene)))),
        "add_elements" => with_scene(true, |scene| {
            let items = list(args, "elements")?;
            let caller = caller_id();

            may_build(scene, caller.as_deref(), items)?;
            let added = add_elements(scene, items)?;

            make_room(scene, caller.as_deref(), &added);
            // the windows it opened hang from it, by a rope in the same write
            let linked = tie_to_caller(scene, caller.as_deref(), &added)?;
            let mut reply = json!({ "created": added });

            if !linked.is_empty() {
                reply["linked"] = json!(linked);
                reply["note"] = "ligados a você por corda: list_agents os mostra e read_terminal lê a tela de um terminal".into();
            }

            Ok(text(reply.to_string()))
        }),
        "note" => with_scene(true, |scene| Ok(text(note_call(scene, args, caller_id().as_deref())?.to_string()))),
        "note_buttons" => with_scene(true, |scene| {
            if args["id"].as_str().is_none() {
                return Err("diga o `id` da nota".into());
            }

            Ok(text(note_call(scene, &json!({ "id": args["id"], "buttons": args["buttons"] }), None)?.to_string()))
        }),
        "update_elements" => with_scene(true, |scene| {
            let items = list(args, "elements")?;

            may_build(scene, caller_id().as_deref(), items)?;
            let updated = update_elements(scene, items)?;

            Ok(text(json!({ "updated": updated }).to_string()))
        }),
        "delete_elements" => with_scene(true, |scene| {
            let ids: Vec<&str> = list(args, "ids")?.iter().filter_map(Value::as_str).collect();
            let before = scene.elements.len();

            scene.elements.retain(|e| !ids.contains(&e.id.as_str()));
            Ok(text(format!("{} elemento(s) apagado(s)", before - scene.elements.len())))
        }),
        "clear_canvas" => with_scene(true, |scene| {
            scene.elements.clear();
            Ok(text("Tela limpa".into()))
        }),
        "view" => with_scene(false, |scene| view(scene, args)),
        "save_file" => with_scene(false, |scene| save_file(scene, args["path"].as_str().unwrap_or_default())),
        "open_file" => with_scene(true, |scene| {
            let path = args["path"].as_str().unwrap_or_default();

            *scene = fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|d| parse_scene(&d).map_err(|e| e.to_string()))?;
            Ok(text(format!("{} elemento(s) carregado(s) de {path}", scene.elements.len())))
        }),
        "set_background" => with_scene(true, |scene| {
            scene.background = parse_hex(&args["color"]).ok_or("cor inválida, use hex como #f8f9fa")?;
            Ok(text("Fundo alterado".into()))
        }),
        "show_app" => show_app(),
        "show_screen" => agent(json!({ "cmd": "show", "text": args["screen"] }), 15.0),
        "set_folder" => agent(json!({ "cmd": "set_folder", "text": args["path"] }), 15.0),
        action if super::app_tools::is_action(action) => agent(json!({ "cmd": "act", "action": action, "args": args }), 15.0),
        "focus_canvas" => agent(json!({ "cmd": "look", "text": args["at"].as_str().unwrap_or_default(), "zoom": args["zoom"] }), 15.0),
        "screenshot" => request(json!({ "cmd": "screenshot" }), std::time::Duration::from_secs(15)).map(|data| {
            json!([
                { "type": "image", "data": data, "mimeType": "image/png" },
                { "type": "text", "text": "A janela do MagoAgent agora." },
            ])
        }),
        "portal_screenshot" => request(json!({ "cmd": "portal_shot", "name": args["name"] }), std::time::Duration::from_secs(25)).map(|data| {
            json!([
                { "type": "image", "data": data, "mimeType": "image/png" },
                { "type": "text", "text": "A página do navegador agora." },
            ])
        }),
        "review" => agent(json!({ "cmd": "review", "text": args["path"] }), 15.0),
        "remember" => crate::app::chat::tools::remember(args["text"].as_str().unwrap_or_default())
            .map(|memory| text(format!("Guardado. O que você sabe agora:\n{memory}"))),
        "list_agents" => agent(json!({ "cmd": "list" }), 15.0),
        "ask_agent" => {
            let wait = args["timeout"].as_f64().unwrap_or(50.0);
            let ask = json!({ "cmd": "ask", "name": args["name"], "text": args["prompt"], "raw": args["raw"], "timeout": wait });

            agent(ask, wait)
        }
        "read_terminal" => agent(json!({ "cmd": "check", "name": args["name"] }), 15.0),
        "read_note" => agent(json!({ "cmd": "note_read", "name": args["name"] }), 15.0),
        "write_note" => agent(json!({ "cmd": "note_write", "name": args["name"], "text": args["text"] }), 15.0),
        "create_note" => agent(json!({ "cmd": "note_create", "text": args["text"] }), 15.0),
        "portal_navigate" => agent(json!({ "cmd": "portal_navigate", "name": args["name"], "text": args["url"] }), 15.0),
        "portal_read" => agent(json!({ "cmd": "portal_text", "name": args["name"] }), 30.0),
        "portal_console" => agent(json!({ "cmd": "portal_console", "name": args["name"], "level": args["level"], "clear": args["clear"] }), 30.0),
        "portal_eval" => agent(json!({ "cmd": "portal_eval", "name": args["name"], "text": args["script"] }), 30.0),
        "portal_click" => agent(json!({ "cmd": "portal_click", "name": args["name"], "selector": args["selector"] }), 30.0),
        "portal_fill" => agent(json!({ "cmd": "portal_fill", "name": args["name"], "selector": args["selector"], "text": args["text"] }), 30.0),
        "portal_wait" => agent(
            json!({ "cmd": "portal_wait", "name": args["name"], "selector": args["selector"], "timeout_ms": args.get("timeout_ms").and_then(Value::as_u64).unwrap_or(5000).min(30000) }),
            35.0,
        ),
        "portal_history" => agent(json!({ "cmd": "portal_history", "name": args["name"], "action": args["action"] }), 15.0),
        "portal_scroll" => agent(json!({ "cmd": "portal_scroll", "name": args["name"], "selector": args["selector"], "dy": args["dy"] }), 15.0),
        "recruit_agent" => agent(
            json!({ "cmd": "recruit", "name": args["name"], "text": args["command"], "worktree": args["worktree"], "mode": args["mode"], "model": args["model"], "effort": args["effort"] }),
            60.0,
        ),
        "create_portal" => agent(json!({ "cmd": "portal_create", "name": args["name"], "text": args["url"] }), 15.0),
        "connect" => agent(json!({ "cmd": "connect", "name": args["a"], "to": args["b"] }), 15.0),
        "notify" => agent(json!({ "cmd": "notify", "text": args["text"] }), 15.0),
        "ask_person" => Ok(text(
            request(json!({ "cmd": "ask_person", "payload": args }), std::time::Duration::from_secs(3600))
                .unwrap_or_else(|why| crate::app::chat::decide::deny(&format!("O app não pôde perguntar: {why}"))),
        )),
        "ide_open" => agent(json!({ "cmd": "ide_open", "name": args["tree"], "path": args["path"], "line": args["line"] }), 15.0),
        "ide_search" => agent(json!({ "cmd": "ide_search", "name": args["tree"], "text": args["query"] }), 60.0),
        "vault_list" => Ok(text(describe_accounts(&load_vault()))),
        "vault_accounts" => {
            let site = args["site"].as_str().unwrap_or_default();
            let entries = load_vault();
            let found: Vec<VaultEntry> = accounts(&entries, site).into_iter().cloned().collect();

            Ok(text(if found.is_empty() { format!("Nenhuma conta de {site} no cofre.") } else { describe_accounts(&found) }))
        }
        "vault_fill" => (|| {
            let site = args["site"].as_str().unwrap_or_default();
            let entries = load_vault();
            let entry = pick_account(&entries, site, args["user"].as_str())?;
            let (secret, reply) = vault_login(entry)?;

            // the secret crosses to the app over the bridge and is typed there; only `reply` comes back
            agent(json!({ "cmd": "vault_fill", "site": entry.site, "selector": args["field"], "text": secret }), 30.0)?;
            Ok(text(reply))
        })(),
        other => Err(format!("ferramenta desconhecida: {other}")),
    };

    match outcome {
        Ok(content) => json!({ "content": content }),
        Err(message) => json!({ "content": text(message), "isError": true }),
    }
}

/// The vault's entries for an agent: site, user, kind and note, never a secret.
pub(crate) fn describe_accounts(entries: &[VaultEntry]) -> String {
    if entries.is_empty() {
        return "O cofre está vazio: a pessoa cadastra contas em ☰ › Cofre….".into();
    }

    let items: Vec<Value> = entries.iter().map(|e| json!({ "site": e.site, "user": e.user, "kind": e.kind.name(), "note": e.note })).collect();

    Value::Array(items).to_string()
}

/// What `vault_fill` types and what the agent hears back: the password and "Preenchido…", or the
/// e-mail of a Google/Apple login and where to go on from there.
pub(crate) fn vault_login(entry: &VaultEntry) -> Result<(String, String), String> {
    match entry.kind.provider() {
        Some(provider) => Ok((entry.user.clone(), format!("Login via {provider}: e-mail preenchido em {}; continue pelo botão do provedor.", entry.site))),
        None => take_secret(&entry.id)
            .map(|secret| (secret, format!("Preenchido em {} para {}.", entry.site, entry.user)))
            .ok_or_else(|| format!("A senha de {} em {} não está no chaveiro: peça à pessoa para cadastrá-la de novo no Cofre.", entry.user, entry.site)),
    }
}

/// The canvas terminal or the chat this agent runs in, from the environment its shell (or its chat, `chat_env`) gave it.
// ponytail: only what the agent hands its MCP server down. Codex passes few variables to its MCP servers: a Codex
// chat's MCP may know no caller (nor its bridge token), and the windows it opens stay loose. Upgrade: the chat's id
// in `maestro_args`, as `-c mcp_servers.magoagent.env.MAGOAGENT_CHAT_ID=…`, once checked against a real Codex
fn caller_id() -> Option<String> {
    caller_from(|key| std::env::var(key).ok())
}

/// `caller_id` out of `env`: the terminal's id, else the chat's (a chat's agent has an empty terminal id).
pub(crate) fn caller_from(env: impl Fn(&str) -> Option<String>) -> Option<String> {
    let set = |key: &str| env(key).filter(|id| !id.trim().is_empty());

    set("MAGOAGENT_TERMINAL_ID").or_else(|| set("MAGOAGENT_CHAT_ID"))
}

/// Agent tools go to the running app through the bridge.
fn agent(command: Value, wait_secs: f64) -> Result<Value, String> {
    request(command, std::time::Duration::from_secs_f64(wait_secs.clamp(1.0, 3600.0))).map(text)
}

pub(crate) fn text(message: String) -> Value {
    json!([{ "type": "text", "text": message }])
}

pub(crate) fn list<'a>(args: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    args[key].as_array().ok_or_else(|| format!("`{key}` precisa ser uma lista"))
}

/// Loads the shared drawing, runs `f`, and saves it back when `write` is set.
/// A lock file beside the scene, so two `magoagent mcp` processes never read-modify-write it at once.
/// Held until dropped; one older than a few seconds (its process died) is taken over.
pub(crate) struct SceneLock(PathBuf);

impl Drop for SceneLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// The lock, or an error when another agent keeps it past `wait`: the other's lock is never taken or removed here
/// (only a stale one, left by a dead process).
pub(crate) fn scene_lock_within(scene: &std::path::Path, wait: std::time::Duration) -> Result<SceneLock, String> {
    let lock = scene.with_extension("lock");
    let deadline = std::time::Instant::now() + wait;

    while fs::File::create_new(&lock).is_err() {
        if std::time::Instant::now() >= deadline {
            return Err("a cena está ocupada por outro agente; tente de novo".into());
        }

        // one dated in the future (a clock set back since) is as dead as an old one
        let stale = modified(&lock).is_some_and(|time| time.elapsed().unwrap_or_else(|ahead| ahead.duration()) > std::time::Duration::from_secs(10));

        if stale {
            let _ = fs::remove_file(&lock);
        } else {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    Ok(SceneLock(lock))
}

pub(crate) fn scene_lock(scene: &std::path::Path) -> Result<SceneLock, String> {
    scene_lock_within(scene, std::time::Duration::from_secs(5))
}

/// An unreadable drawing is set aside, never drawn over, and the call fails saying so (`error` is why it did not
/// read); the next call reads what is there then. With no app open on it the last good version of its history goes
/// back to the disk; an open app writes its own drawing back, which is newer. The caller holds the scene's lock.
pub(crate) fn recover_scene(path: &std::path::Path, error: &str) -> String {
    let kept = match set_aside(path) {
        Ok(kept) => kept,
        Err(io) => return format!("o desenho está ilegível ({error}) e não pôde ser guardado: {io}"),
    };

    let open = crate::mcp::bridge::endpoint_path().is_some_and(|endpoint| crate::mcp::bridge::app_open(&endpoint));
    let recovered = if open { None } else { last_good(path).filter(|(_, scene)| write_scene_file(path, scene).is_ok()) };

    match recovered {
        Some((at, _)) => format!(
            "o desenho estava ilegível ({error}); recuperei a versão de {}; o ilegível ficou em {}; tente de novo",
            crate::app::system::files::version_label(at),
            kept.display()
        ),
        None => format!("o desenho estava ilegível ({error}) e foi guardado em {}; tente de novo", kept.display()),
    }
}

pub(crate) fn with_scene(write: bool, f: impl FnOnce(&mut Scene) -> Result<Value, String>) -> Result<Value, String> {
    let path = autosave_path().ok_or("pasta de dados do usuário não encontrada")?;
    // a terminal's MCP has its workspace's drawing in MAGOAGENT_SCENE; any other (the chat's) the one on screen
    let path = if std::env::var_os("MAGOAGENT_SCENE").is_some() { path } else { crate::app::workspaces::current_scene(&path) };
    let _lock = if write { Some(scene_lock(&path)?) } else { None };

    let mut scene = match read_scene_file(&path) {
        Ok((scene, _)) => scene,
        Err(SceneError::Missing) => Scene::default(),
        // a newer build's drawing can still be read
        Err(SceneError::Newer(Some(scene))) if !write => scene,
        // set aside, not drawn over; the next call starts fresh, or finds the drawing an open app
        // wrote back meanwhile
        Err(SceneError::Unreadable(error)) => {
            // a reader holds no lock yet; and under it the file is read again: another agent may have dealt with it
            // meanwhile, and the good drawing in its place is not to be set aside
            let _held = if write { None } else { Some(scene_lock(&path)?) };

            return Err(match read_scene_file(&path) {
                Err(SceneError::Unreadable(error)) => recover_scene(&path, &error),
                _ => format!("o desenho estava ilegível ({error}); tente de novo"),
            });
        }
        Err(error) => return Err(error.to_string()),
    };

    let result = f(&mut scene)?;

    if write {
        scene.agent = Some(AGENT.get().cloned().unwrap_or_else(|| "IA".into()));
        scene.agent_terminal = caller_id();
        resolve_bindings(&mut scene.elements);
        recenter_labels(&mut scene.elements);
        // whatever a tool put there: an infinity saved is a `null` no build reads back
        scene.elements.iter_mut().for_each(Element::keep_finite);
        write_scene_file(&path, &scene).map_err(|e| format!("não foi possível salvar: {e}"))?;

        if !scene.elements.is_empty() {
            keep_version(&path, HISTORY_EVERY);
        }
    }

    Ok(result)
}

/// Compact element JSON: only the fields an AI needs to reason about the drawing.
pub(crate) fn describe(scene: &Scene) -> String {
    const KEEP: [&str; 21] = [
        "id",
        "type",
        "x",
        "y",
        "width",
        "height",
        "angle",
        "strokeColor",
        "backgroundColor",
        "fillStyle",
        "strokeWidth",
        "strokeStyle",
        "text",
        "fontSize",
        "points",
        "startBinding",
        "endBinding",
        "startArrowhead",
        "endArrowhead",
        "groupIds",
        "link",
    ];

    let elements: Vec<Value> = interop_elements(&scene.elements)
        .into_iter()
        .map(|mut v| {
            if let Some(object) = v.as_object_mut() {
                object.retain(|k, value| {
                    KEEP.contains(&k.as_str())
                        && !value.is_null()
                        && *value != json!([])
                        && !(k == "angle" && *value == json!(0.0))
                        && !(k == "backgroundColor" && *value == "transparent")
                });
            }

            v
        })
        .collect();

    let bounds = scene.elements.iter().map(element_bounds).reduce(|a, b| a.union(b));

    json!({
        "background": hex(scene.background),
        "bounds": bounds.map(|b| json!({ "x": b.min.x, "y": b.min.y, "width": b.width(), "height": b.height() })),
        "elements": elements,
    })
    .to_string()
}

pub(crate) fn view(scene: &Scene, args: &Value) -> Result<Value, String> {
    let ids: Vec<&str> = args["ids"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let elements: Vec<Element> = scene.elements.iter().filter(|e| ids.is_empty() || ids.contains(&e.id.as_str())).cloned().collect();

    if elements.is_empty() {
        return Ok(text("O desenho está vazio.".into()));
    }

    let subset = Scene { elements, ..scene.clone() };
    let bounds = subset.elements.iter().map(element_bounds).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
    // keep the image under ~2000px on its longest side
    let scale = args["scale"].as_f64().unwrap_or(1.0).clamp(0.1, 3.0) as f32;
    let scale = scale.min(2000.0 / (bounds.width().max(bounds.height()) + 20.0));
    let png = render_svg_png(&scene_svg(&subset, Some(scene.background)), scale)?;

    Ok(json!([
        { "type": "image", "data": base64(&png), "mimeType": "image/png" },
        { "type": "text", "text": format!(
            "{} elemento(s); área x={:.0} y={:.0} largura={:.0} altura={:.0} ({mark}, escala {:.2})",
            subset.elements.len(), bounds.min.x, bounds.min.y, bounds.width(), bounds.height(), scale, mark = crate::transcript::VIEW_MARK
        ) },
    ]))
}

pub(crate) fn save_file(scene: &Scene, path: &str) -> Result<Value, String> {
    let lower = path.to_lowercase();

    let bytes = if lower.ends_with(".png") {
        render_svg_png(&scene_svg(scene, Some(scene.background)), 2.0)?
    } else if lower.ends_with(".svg") {
        scene_svg(scene, Some(scene.background)).into_bytes()
    } else if lower.ends_with(".mago") || lower.ends_with(".rea") {
        serde_json::to_vec_pretty(scene).map_err(|e| e.to_string())?
    } else {
        return Err("use uma extensão .mago, .png ou .svg".into());
    };

    write_atomic(std::path::Path::new(path), bytes).map_err(|e| e.to_string())?;
    Ok(text(format!("Salvo em {path}")))
}

/// Opens the app: on macOS the .app bundle this binary lives in (`open` brings an already
/// open window forward); elsewhere this same binary without the `mcp` argument, unless the app of
/// this scene already answers. It gets no stdin/stdout: those are this server's JSON-RPC pipes.
// ponytail: off macOS an open window is not brought forward; a `show` command over the bridge would
pub(crate) fn show_app() -> Result<Value, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;

    if cfg!(target_os = "macos") {
        let bundle = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"));
        let mut command = std::process::Command::new("open");

        match bundle {
            Some(bundle) => command.arg(bundle),
            None => command.args(["-a", "MagoAgent"]),
        };

        command.status().map_err(|e| e.to_string())?;
    } else if endpoint_path().is_some_and(|p| app_open(&p)) {
        return Ok(text("O MagoAgent já está aberto.".into()));
    } else {
        use std::process::Stdio;

        std::process::Command::new(exe).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    }

    Ok(text("MagoAgent aberto".into()))
}
