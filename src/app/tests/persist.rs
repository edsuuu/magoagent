//! The live drawing on disk: never written over when it can't be read, back when it goes away,
//! saved on close.

use super::*;

/// A drawing path of its own per test, with whatever it set aside cleaned up.
struct Drawing(PathBuf);

impl Drawing {
    fn new(name: &str) -> Self {
        let drawing = Drawing(std::env::temp_dir().join(format!("magoagent-persist-{name}-{}.mago", std::process::id())));

        drawing.clean();
        drawing
    }

    fn set_aside(&self) -> Vec<PathBuf> {
        let name = self.0.file_name().unwrap().to_string_lossy().to_string();

        fs::read_dir(self.0.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(&format!("{name}.bad-")))
            .collect()
    }

    fn clean(&self) {
        for path in self.set_aside().into_iter().chain([self.0.clone()]) {
            let _ = fs::remove_file(path);
        }

        let _ = fs::remove_dir_all(history_dir(&self.0));
    }

    /// Writes as another process would, stamped later than anything this test wrote before.
    fn write_outside(&self, data: &str) {
        fs::write(&self.0, data).unwrap();
        let later = SystemTime::now() + std::time::Duration::from_secs(5);

        fs::File::options().write(true).open(&self.0).unwrap().set_modified(later).unwrap();
    }

    fn app(&self) -> DrawingApp {
        let mut app = DrawingApp { autosave: Some(self.0.clone()), ..Default::default() };

        app.load_autosave();
        app
    }
}

impl Drop for Drawing {
    fn drop(&mut self) {
        self.clean();
    }
}

fn boxed(app: &DrawingApp, x: f32) -> Element {
    app.new_element(ElementKind::Rectangle { x, y: 0.0, width: 100.0, height: 50.0 })
}

#[test]
fn only_this_builds_drawings_parse() {
    let scene = Scene::default();
    let mut newer = serde_json::to_value(&scene).unwrap();

    newer["version"] = json!(SCENE_VERSION + 1);
    assert!(matches!(parse_scene(&newer.to_string()), Err(SceneError::Newer(Some(_)))));
    assert!(matches!(parse_scene("{\"version\":"), Err(SceneError::Unreadable(_))));
    assert!(matches!(parse_scene(&serde_json::to_string(&scene).unwrap()), Ok(s) if s.version == SCENE_VERSION));
}

#[test]
fn unreadable_preferences_are_set_aside_not_written_over() {
    mock_keyring();
    let file = Drawing::new("prefs");

    file.write_outside("{ quebrado");
    // where it went comes back, for the warning
    assert_eq!(read_prefs(&file.0), (None, file.set_aside().pop()));
    assert_eq!((file.set_aside().len(), file.0.exists()), (1, false));
    write_atomic(&file.0, serde_json::to_string(&Prefs { grid: true, ..Default::default() }).unwrap()).unwrap();
    assert!(read_prefs(&file.0).0.is_some_and(|p| p.grid));
    file.clean();
}

#[test]
fn unreadable_chats_are_set_aside_not_written_over() {
    let file = Drawing::new("chats");

    assert_eq!(read_chats(&file.0), (Vec::new(), None));
    file.write_outside("[{\"id\":");
    // where it went comes back, for the warning; the list starts empty
    assert_eq!(read_chats(&file.0), (Vec::new(), file.set_aside().pop()));
    let kept = file.set_aside();

    assert_eq!((kept.len(), file.0.exists()), (1, false));
    assert_eq!(fs::read_to_string(&kept[0]).unwrap(), "[{\"id\":");

    let chat = crate::app::chat::direct::Chat {
        id: "a".into(),
        agent: "claude".into(),
        name: "Claude · teste".into(),
        cwd: "C:/teste".into(),
        session: None,
        mode: 0,
        model: String::new(),
        effort: String::new(),
        recruit: false,
        named: false,
        space: String::new(),
        draft: false,
    };

    write_atomic(&file.0, serde_json::to_string(&vec![chat.clone()]).unwrap()).unwrap();
    assert_eq!(read_chats(&file.0), (vec![chat], None));
    file.clean();
}

#[test]
fn an_unreadable_drawing_is_set_aside_at_startup_not_written_over() {
    let drawing = Drawing::new("unreadable");

    drawing.write_outside("{\"version\":1,\"elements\":[");
    let mut app = drawing.app();
    let kept = drawing.set_aside();

    assert_eq!(kept.len(), 1);
    assert_eq!(fs::read_to_string(&kept[0]).unwrap(), "{\"version\":1,\"elements\":[");
    assert!(app.status.contains("ilegível"));
    // a fresh drawing starts in its place
    app.scene.elements.push(boxed(&app, 0.0));
    app.dirty = true;
    app.write_autosave();
    assert_eq!(read_scene_file(&drawing.0).unwrap().0.elements.len(), 1);
}

#[test]
fn a_drawing_from_a_newer_build_is_shown_but_never_written() {
    let drawing = Drawing::new("newer");
    let app = DrawingApp::default();
    let mut file = serde_json::to_value(Scene { elements: vec![boxed(&app, 0.0)], ..Default::default() }).unwrap();

    file["version"] = json!(SCENE_VERSION + 1);
    file["elements"][0]["fieldFromTheFuture"] = json!(true);
    drawing.write_outside(&file.to_string());
    let mut app = drawing.app();

    assert_eq!(app.scene.elements.len(), 1);
    assert!(app.autosave.is_some(), "the preferences still save");
    app.scene.elements.push(boxed(&app, 200.0));
    app.dirty = true;
    app.save_on_exit();
    assert_eq!(fs::read_to_string(&drawing.0).unwrap(), file.to_string());
}

#[test]
fn a_drawing_gone_while_open_is_written_back() {
    let drawing = Drawing::new("gone");
    let mut app = drawing.app();

    app.scene.elements.push(boxed(&app, 0.0));
    app.dirty = true;
    app.write_autosave();
    fs::remove_file(&drawing.0).unwrap();
    // the poll notices, and the next autosave writes it again
    app.sync_from_file();
    assert!(app.dirty);
    app.write_autosave();
    assert_eq!(read_scene_file(&drawing.0).unwrap().0.elements.len(), 1);
    // also when it goes between two polls, with an edit pending
    fs::remove_file(&drawing.0).unwrap();
    app.scene.elements.push(boxed(&app, 200.0));
    app.write_autosave();
    assert_eq!(read_scene_file(&drawing.0).unwrap().0.elements.len(), 2);
}

#[test]
fn a_drawing_gone_and_remade_by_an_ai_keeps_both() {
    let drawing = Drawing::new("remade");
    let mut app = drawing.app();

    app.scene.elements.push(boxed(&app, 0.0));
    app.dirty = true;
    app.write_autosave();
    fs::remove_file(&drawing.0).unwrap();
    app.sync_from_file();
    // the MCP starts a fresh file with its own box before this window writes again
    let theirs = Scene { elements: vec![boxed(&app, 300.0)], ..Default::default() };

    drawing.write_outside(&serde_json::to_string(&theirs).unwrap());
    app.save_on_exit();
    assert_eq!(read_scene_file(&drawing.0).unwrap().0.elements.len(), 2);
}

#[test]
fn a_drawing_spoiled_while_open_is_not_written_over() {
    let drawing = Drawing::new("spoiled");
    let mut app = drawing.app();

    app.scene.elements.push(boxed(&app, 0.0));
    app.dirty = true;
    app.write_autosave();
    drawing.write_outside("não é um desenho");
    app.scene.elements.push(boxed(&app, 200.0));
    app.dirty = true;
    app.sync_from_file();
    app.save_on_exit();
    assert_eq!(fs::read_to_string(&drawing.0).unwrap(), "não é um desenho");
    assert_eq!(app.scene.elements.len(), 2);
}

#[test]
fn closing_mid_edit_keeps_the_text_and_what_an_ai_drew_meanwhile() {
    let drawing = Drawing::new("exit");
    let mut app = drawing.app();

    app.scene.elements.push(boxed(&app, 0.0));
    app.dirty = true;
    app.write_autosave();
    // an AI adds a box, and the user is still typing when the window closes
    let mut external = app.scene.clone();

    external.elements.push(boxed(&app, 200.0));
    drawing.write_outside(&serde_json::to_string(&external).unwrap());
    app.scene.elements.push(app.new_element(ElementKind::Text { x: 0.0, y: 100.0, value: "quase".into() }));
    app.editing = Some(1);
    app.save_on_exit();
    assert_eq!(app.editing, None);
    let saved = read_scene_file(&drawing.0).unwrap().0;

    assert_eq!(saved.elements.len(), 3);
    assert!(saved.elements.iter().any(|e| matches!(&e.kind, ElementKind::Text { value, .. } if value == "quase")));
}

#[test]
fn api_keys_move_to_the_keychain_and_stay_out_of_the_preferences_file() {
    mock_keyring();
    let file = Drawing::new("prefs-keys");

    // an earlier build's file, the key in plain text
    file.write_outside(r#"{"openai_key":"sk-antiga"}"#);
    assert_eq!(read_prefs(&file.0).0.unwrap().openai_key, "sk-antiga");
    assert!(!fs::read_to_string(&file.0).unwrap().contains("sk-antiga"));
    // the next start finds it in the keychain
    assert_eq!(read_prefs(&file.0).0.unwrap().openai_key, "sk-antiga");
    // a new key never reaches the file
    let (before, now) = (Prefs::default(), Prefs { voice_studio_key: "chave-nova".into(), ..Default::default() });

    assert!(prefs_for_file(&now, &before).voice_studio_key.is_empty());
    assert_eq!(crate::app::browser::vault::take_secret("prefs-voice-studio-key").as_deref(), Some("chave-nova"));
    // emptied, it leaves the keychain
    assert!(prefs_for_file(&before, &now).voice_studio_key.is_empty());
    assert_eq!(crate::app::browser::vault::take_secret("prefs-voice-studio-key"), None);
    file.clean();
}

#[test]
fn the_background_autosave_goes_in_order_and_the_last_one_is_on_disk_after_exit() {
    let dir = std::env::temp_dir().join(format!("mago-fundo-{}", uuid::Uuid::new_v4().simple()));

    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("cena.mago");
    let mut app = DrawingApp { autosave: Some(path.clone()), ..Default::default() };

    for index in 0..5 {
        app.scene.elements.push(app.new_element(ElementKind::Rectangle { x: index as f32, y: 0.0, width: 1.0, height: 1.0 }));
        app.dirty = true;
        app.write_autosave_in_background();
    }

    assert!(!app.dirty || app.autosave_busy() || app.scene.elements.len() == 5);
    app.save_on_exit();
    assert!(!app.autosave_busy());
    assert_eq!(read_scene_file(&path).unwrap().0.elements.len(), 5, "nothing lost on exit");
    assert_eq!(app.synced.elements.len(), 5);
    let _ = fs::remove_dir_all(dir);
}

/// Dragging a window or a slider changes the preferences every frame: they reach the disk once they stop changing
/// (0.5 s after the first change; 2 s while the pointer is held), on the writer's thread, and closing writes what is left.
#[test]
fn preferences_reach_the_disk_once_they_stop_changing_not_every_frame() {
    let (mut app, dir) = app_in_folder("prefs-later");
    let ctx = Context::default();

    let at = |app: &mut DrawingApp, time: f64, events: Vec<egui::Event>| {
        let _ = ctx.run_ui(egui::RawInput { time: Some(time), events, ..Default::default() }, |ui| app.save_prefs_when_due(ui.ctx()));

        prefs_written();
    };

    let ligatures =
        || fs::read_to_string(dir.join("preferences.json")).ok().and_then(|json| serde_json::from_str::<Prefs>(&json).ok()).map(|prefs| prefs.ligatures);

    app.prefs.ligatures = false;
    at(&mut app, 1.0, vec![]);
    at(&mut app, 1.3, vec![]);
    assert_eq!(ligatures(), None, "not on the frame it changed");
    at(&mut app, 1.6, vec![]);
    assert_eq!(ligatures(), Some(false), "0.5 s after");
    // a drag: the pointer held
    let press = egui::Event::PointerButton { pos: Pos2::new(10.0, 10.0), button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE };

    app.prefs.ligatures = true;
    at(&mut app, 2.0, vec![egui::Event::PointerMoved(Pos2::new(10.0, 10.0)), press]);
    at(&mut app, 2.8, vec![]);
    assert_eq!(ligatures(), Some(false), "held, it waits");
    at(&mut app, 4.1, vec![]);
    assert_eq!(ligatures(), Some(true));
    // closing writes what is left
    app.prefs.ligatures = false;
    app.save_on_exit();
    assert_eq!(ligatures(), Some(false));
    let _ = fs::remove_dir_all(&dir);
}

/// An agent's MCP appends to the drawing (lock, read, add, write) 50 times while the person adds 50 elements of their
/// own and the app saves and syncs: the app writes under the same lock and checks the file again inside it, so every
/// element of both is there at the end, on disk and on screen.
#[test]
fn an_ai_writing_while_the_person_edits_loses_no_element() {
    let dir = std::env::temp_dir().join(format!("mago-estresse-{}", uuid::Uuid::new_v4().simple()));

    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("cena.mago");
    let mut app = DrawingApp { autosave: Some(path.clone()), ..Default::default() };

    let outside = {
        let path = path.clone();

        std::thread::spawn(move || {
            for index in 0..50 {
                let _lock = crate::mcp::calls::scene_lock(&path).unwrap();
                let mut scene = read_scene_file(&path).map(|(scene, _)| scene).unwrap_or_default();

                scene.elements.extend(from_interop_elements(&json!([{ "type": "rectangle", "id": format!("ia-{index}"), "x": index, "y": 0 }])));
                write_scene_file(&path, &scene).unwrap();
            }
        })
    };

    let mut mine = Vec::new();

    while !outside.is_finished() || mine.len() < 50 {
        if mine.len() < 50 {
            let element = boxed(&app, mine.len() as f32);

            mine.push(element.id.clone());
            app.scene.elements.push(element);
            app.dirty = true;
        }

        // as the app does: only what is not on disk yet is written (the writer thread and the write in place, in turns)
        if !app.dirty {
            std::thread::sleep(std::time::Duration::from_millis(1));
        } else if mine.len() % 2 == 0 {
            app.write_autosave_in_background();
            app.finish_autosave(true);
        } else {
            app.write_autosave();
        }

        app.sync_from_file();
    }

    outside.join().unwrap();

    for _ in 0..10 {
        app.sync_from_file();

        if app.dirty {
            app.write_autosave();
        }
    }

    assert!(!app.dirty, "everything reached the disk");
    let on_disk = read_scene_file(&path).unwrap().0;

    for id in (0..50).map(|index| format!("ia-{index}")).chain(mine) {
        assert!(on_disk.elements.iter().any(|element| element.id == id), "{id} is not on disk");
        assert!(app.scene.elements.iter().any(|element| element.id == id), "{id} is not on screen");
    }

    assert_eq!((on_disk.elements.len(), app.scene.elements.len()), (100, 100));
    assert!(!path.with_extension("lock").exists(), "no lock left behind");
    let _ = fs::remove_dir_all(dir);
}

/// A drawing cut short or left empty, with a history: it is set aside as before, and the newest version that still
/// reads opens in its place (one that does not is passed over), with a warning, and goes back to the disk.
#[test]
fn an_unreadable_drawing_opens_the_last_good_version_of_its_history() {
    for spoiled in ["{\"version\":1,\"elements\":[", ""] {
        let drawing = Drawing::new("historico");
        let mut app = drawing.app();
        let [note, label] = app.new_note(Rect::from_min_size(Pos2::ZERO, NOTE_SIZE), "antes".into());
        let md = note_file(&drawing.0, &note);

        app.scene.elements.extend([note, label]);
        app.dirty = true;
        app.write_autosave();
        assert_eq!(versions(&drawing.0).len(), 1, "the first write is the first version");
        // the note written after the version was kept: its file is newer than the version
        fs::write(&md, "depois").unwrap();
        fs::File::options().write(true).open(&md).unwrap().set_modified(SystemTime::now() + std::time::Duration::from_secs(5)).unwrap();
        fs::write(history_dir(&drawing.0).join(format!("{}.mago", u64::MAX)), "{").unwrap();
        drawing.write_outside(spoiled);
        let mut app = drawing.app();
        let kept = drawing.set_aside();

        assert_eq!(app.scene.elements.len(), 2, "the version, not an empty canvas");
        assert!(matches!(&app.scene.elements[1].kind, ElementKind::Text { value, .. } if value == "depois"), "the note's newer file wins");
        assert!(app.status.contains("última versão boa") && app.status.contains(".bad-"), "{}", app.status);
        assert_eq!((kept.len(), fs::read_to_string(&kept[0]).unwrap().as_str()), (1, spoiled));
        app.write_autosave();
        assert_eq!(read_scene_file(&drawing.0).unwrap().0.elements.len(), 2);
        assert_eq!(fs::read_to_string(&md).unwrap(), "depois", "and is not written over with the old text");
        let _ = fs::remove_file(md);
    }
}

#[test]
fn the_history_keeps_one_version_per_interval_and_only_the_last_ones() {
    let drawing = Drawing::new("poda");

    fs::write(&drawing.0, "{}").unwrap();
    keep_version(&drawing.0, HISTORY_EVERY);
    keep_version(&drawing.0, HISTORY_EVERY);
    assert_eq!(versions(&drawing.0).len(), 1, "the second one came inside the interval");

    keep_version(&drawing.0, std::time::Duration::ZERO);
    assert_eq!(versions(&drawing.0).len(), 1, "the very same drawing is not kept twice");

    for index in 0..HISTORY_KEEP + 5 {
        std::thread::sleep(std::time::Duration::from_millis(2));
        fs::write(&drawing.0, format!("{{}}{index}")).unwrap();
        keep_version(&drawing.0, std::time::Duration::ZERO);
    }

    let kept = versions(&drawing.0);

    assert_eq!(kept.len(), HISTORY_KEEP);
    assert!(kept.windows(2).all(|pair| pair[0].0 > pair[1].0), "the newest first");
    assert_eq!(fs::read_dir(history_dir(&drawing.0)).unwrap().count(), HISTORY_KEEP, "nothing else left in the folder");
    // a version dated in the future (the clock was set back) does not hold the next one off
    fs::rename(&kept[0].1, history_dir(&drawing.0).join(format!("{}.mago", u64::MAX))).unwrap();
    fs::write(&drawing.0, "{}novo").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    keep_version(&drawing.0, std::time::Duration::from_millis(1));
    assert_eq!(fs::read_to_string(&versions(&drawing.0)[1].1).unwrap(), "{}novo");
}

/// A lock left behind with a date in the future (the clock was set back) is taken over like an old one, and a write
/// refused for long is said to the person.
#[test]
fn a_lock_dated_in_the_future_is_stale_and_a_refused_autosave_is_said() {
    let drawing = Drawing::new("trava");
    let lock = drawing.0.with_extension("lock");
    let mut app = drawing.app();

    fs::write(&lock, "").unwrap();
    fs::File::options().write(true).open(&lock).unwrap().set_modified(SystemTime::now() + std::time::Duration::from_secs(3600)).unwrap();
    app.scene.elements.push(boxed(&app, 0.0));
    app.dirty = true;
    app.write_autosave_in_background();
    app.finish_autosave(true);
    assert_eq!((app.dirty, read_scene_file(&drawing.0).unwrap().0.elements.len(), lock.exists()), (false, 1, false));

    // a drawing that can't be written (its folder is a file): dirty still, and after 15 s of it a warning
    let blocked = DrawingApp { autosave: Some(drawing.0.join("dentro").join("cena.mago")), ..Default::default() };
    let mut app = DrawingApp { scene: app.scene.clone(), ..blocked };

    for now in [0.0, 20.0] {
        app.now = now;
        app.dirty = true;
        app.write_autosave_in_background();
        app.finish_autosave(true);
        assert_eq!((app.dirty, app.status.contains("não está sendo salvo")), (true, now > 15.0), "{}", app.status);
    }
}

/// Restaurar esta versão (and the MCP's `history restore`): the version becomes the drawing, what was there goes to
/// the history first and stays one undo away.
#[test]
fn restoring_a_version_brings_it_back_and_undo_returns() {
    let drawing = Drawing::new("restaurar");
    let mut app = drawing.app();

    app.scene.elements.push(boxed(&app, 0.0));
    app.dirty = true;
    app.write_autosave();
    app.scene.elements.push(boxed(&app, 200.0));
    app.dirty = true;
    app.write_autosave();
    let listed = app.act("history", &json!({ "action": "versions" })).unwrap();
    let at = versions(&drawing.0)[0].0;

    assert_eq!((listed.lines().count(), listed.starts_with(&format!("{at}: "))), (1, true), "{listed}");
    std::thread::sleep(std::time::Duration::from_millis(2));
    let said = app.act("history", &json!({ "action": "restore", "version": at })).unwrap();

    assert!(said.contains("restaurada"), "{said}");
    assert_eq!((app.scene.elements.len(), app.dirty), (1, true));
    assert_eq!(versions(&drawing.0).len(), 2, "the drawing of before the restore is a version too");
    assert_eq!(parse_scene(&fs::read_to_string(&versions(&drawing.0)[0].1).unwrap()).unwrap().elements.len(), 2);
    app.undo();
    assert_eq!(app.scene.elements.len(), 2);
    assert!(app.act("history", &json!({ "action": "restore", "version": 1 })).unwrap_err().contains("histórico"));
    assert!(app.act("history", &json!({ "action": "restore" })).is_err());
    app.act("history", &json!({ "action": "restore", "version": at })).unwrap();
    assert_eq!(versions(&drawing.0).len(), 2, "restoring again keeps no second copy of the same drawing");
}

/// How long a large drawing takes to reach the disk (5 thousand elements), for the record:
/// `cargo test --release writing_a_large_drawing -- --ignored --nocapture`.
#[test]
#[ignore]
fn writing_a_large_drawing_is_timed() {
    let drawing = Drawing::new("grande");
    let mut app = drawing.app();

    app.scene.elements = (0..5000).map(|index| boxed(&app, index as f32)).collect();
    let started = std::time::Instant::now();

    for _ in 0..10 {
        write_scene_if_unchanged(&drawing.0, &app.scene, modified(&drawing.0)).unwrap();
    }

    println!("5000 elementos: {:?} por gravação ({} KB)", started.elapsed() / 10, fs::metadata(&drawing.0).unwrap().len() / 1024);
}

/// The MCP finding the drawing unreadable, no app open on it: it is set aside, the history's last good version goes
/// back to the disk, and the call's error says both.
#[test]
fn the_mcp_puts_the_last_good_version_back_when_the_drawing_is_unreadable() {
    let drawing = Drawing::new("mcp-ilegivel");
    let mut app = drawing.app();

    app.scene.elements.push(boxed(&app, 0.0));
    app.dirty = true;
    app.write_autosave();
    drawing.write_outside("{\"version\":1,\"elements\":[");
    let said = crate::mcp::calls::recover_scene(&drawing.0, "cortado");
    let kept = drawing.set_aside();

    assert!(said.contains("recuperei a versão de") && said.contains(&kept[0].display().to_string()) && said.contains("tente de novo"), "{said}");
    assert_eq!(fs::read_to_string(&kept[0]).unwrap(), "{\"version\":1,\"elements\":[");
    assert_eq!(read_scene_file(&drawing.0).unwrap().0.elements.len(), 1, "the good version is the drawing again");
    // with no history the file is only set aside
    let _ = fs::remove_dir_all(history_dir(&drawing.0));

    drawing.write_outside("{");
    assert!(crate::mcp::calls::recover_scene(&drawing.0, "cortado").contains("foi guardado em"));
    assert!(!drawing.0.exists());
}
