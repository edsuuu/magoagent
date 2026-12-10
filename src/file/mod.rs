//! Files: the element JSON shared by the clipboard and the MCP server, and the autosave,
//! preferences and merge on disk.

use crate::prelude::*;
mod history;
mod interop;
mod prefs;
pub(crate) use history::*;
pub(crate) use interop::*;
pub(crate) use prefs::{prefs_written, write_prefs};

/// Why a drawing file can't be used as is. No caller writes over the file on any of these.
#[derive(Debug)]
pub(crate) enum SceneError {
    Missing,
    /// It is there but couldn't be read (locked, no permission): left alone.
    Io(String),
    /// Not a drawing (cut short, edited by hand): set aside by `set_aside`, never written over.
    Unreadable(String),
    /// Saved by a newer MagoAgent: shown read-only (what this build understands of it), so the
    /// fields this build doesn't know survive.
    Newer(Option<Scene>),
}

impl std::fmt::Display for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Missing => f.write_str("arquivo não encontrado"),
            Self::Io(e) => write!(f, "não foi possível ler o arquivo: {e}"),
            Self::Unreadable(e) => write!(f, "o arquivo não é um desenho válido: {e}"),
            Self::Newer(_) => f.write_str("o arquivo foi salvo por uma versão mais nova do MagoAgent; atualize este para editá-lo"),
        }
    }
}

/// This app's own `.mago` format (`.rea` before). A file from a newer build is refused: rewriting
/// it here would drop the fields this build doesn't know.
pub(crate) fn parse_scene(data: &str) -> Result<Scene, SceneError> {
    #[derive(Deserialize)]
    struct Stamp {
        version: u32,
    }

    let newer = serde_json::from_str::<Stamp>(data).is_ok_and(|s| s.version > SCENE_VERSION);
    let parsed = serde_json::from_str::<Scene>(data);

    if newer {
        return Err(SceneError::Newer(parsed.ok()));
    }

    // what this build writes back is its own format
    parsed
        .map(|mut scene| {
            scene.elements.iter_mut().for_each(Element::take_legacy_ide);
            scene.elements.iter_mut().for_each(keep_app_buttons);
            Scene { version: SCENE_VERSION, ..scene }
        })
        .map_err(|e| SceneError::Unreadable(e.to_string()))
}

/// Where the app is installed (install.rs). Everything of the app lives in it: the program,
/// `data` (drawings, chats, preferences, the voice's models); the chats' own folder is `projects_dir`. The running program's own folder when `data` is beside it; else the folder the
/// installer recorded; else the default. A build run from the repo keeps its data apart (`data_dir`).
pub(crate) fn install_dir() -> Option<PathBuf> {
    if cfg!(test) {
        // no migration either: the tests move nothing of the person's
        return Some(test_dir().join("install"));
    }

    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();

    DIR.get_or_init(|| {
        let own = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).filter(|d| {
            migrate_data(d);
            d.join("data").is_dir()
        });

        let dir = own.or_else(recorded_install_dir).or_else(default_install_dir);

        if let Some(dir) = &dir {
            migrate_data(dir);
        }

        dir
    })
    .clone()
}

/// The data folder was called `dados` before it took an English name: renamed in place when only
/// the old one exists.
pub(crate) fn migrate_data(dir: &std::path::Path) {
    let (old, new) = (dir.join("dados"), dir.join("data"));

    if old.is_dir() && !new.exists() {
        let _ = fs::rename(old, new);
    }
}

const INSTALL_KEY: &str = r"HKCU\Software\MagoAgent";

/// The folder the installer recorded: in the registry on Windows (as Steam keeps its SteamPath).
// ponytail: the Mac and Linux record nothing; they find the app in its own folder or the default
pub(crate) fn recorded_install_dir() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }

    let out = crate::editor::command("reg").args(["query", INSTALL_KEY, "/v", "InstallDir"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.trim_start().starts_with("InstallDir"))?;
    let dir = line.split_once("REG_SZ")?.1.trim();

    (!dir.is_empty()).then(|| PathBuf::from(dir))
}

pub(crate) fn record_install_dir(dir: &std::path::Path) {
    if cfg!(windows) {
        let _ = crate::editor::command("reg").args(["add", INSTALL_KEY, "/v", "InstallDir", "/t", "REG_SZ", "/d"]).arg(dir).arg("/f").output();
    }
}

/// Where the installer suggests the app: Program Files on Windows (as Steam), ~/Applications on
/// macOS, ~/.local/opt elsewhere.
pub(crate) fn default_install_dir() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);

    if cfg!(windows) {
        Some(var("ProgramFiles").unwrap_or_else(|| PathBuf::from(r"C:\Program Files")).join("MagoAgent"))
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Applications/MagoAgent"))
    } else {
        var("HOME").map(|home| home.join(".local/opt/MagoAgent"))
    }
}

/// A build run from the repo (`target/release/magoagent`, `target/debug/…`, a debug build): the app in development. It
/// has a window ("MagoAgent DEV", with the DEV icon) and a data folder of its own (`magoagent-dev`), so it runs beside the
/// installed app without the two writing the same drawing. `MAGOAGENT_DEV=1` or `=0` says so instead.
pub(crate) fn development() -> bool {
    static DEV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

    *DEV.get_or_init(|| match std::env::var("MAGOAGENT_DEV").as_deref() {
        Ok("1") => true,
        Ok("0") => false,
        _ => cfg!(debug_assertions) || std::env::current_exe().is_ok_and(|exe| built_in_repo(&exe)),
    })
}

/// Whether the program `exe` is cargo's output: under a `target` folder (`target/release`, `target/<triple>/release`,
/// `target/release/deps` for the tests, `target/release/build/<crate>/<hash>/out` where newer cargo puts them).
pub(crate) fn built_in_repo(exe: &std::path::Path) -> bool {
    exe.ancestors()
        .skip(1)
        .take(6)
        .any(|dir| dir.file_name().is_some_and(|name| name == "target") && dir.parent().is_some_and(|repo| repo.join("Cargo.toml").is_file()))
}

/// Where the app keeps its data: `data` in the install folder once installed; before that the system's own place,
/// `legacy_data_dir`. In development, always its own folder there (`development`).
pub(crate) fn data_dir() -> Option<PathBuf> {
    if development() || cfg!(test) {
        return legacy_data_dir();
    }

    match install_dir().map(|d| d.join("data")) {
        Some(dir) if dir.is_dir() => Some(dir),
        _ => legacy_data_dir(),
    }
}

/// The chats' folder when none was picked ("Nenhuma pasta"): `~/.magoagent`, outside the install folder. The chats
/// made in the old `data/projetos` keep it: their sessions live there.
pub(crate) fn projects_dir() -> Option<PathBuf> {
    if cfg!(test) {
        return Some(test_dir().join("home-magoagent"));
    }

    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).filter(|v| !v.is_empty())?;

    Some(PathBuf::from(home).join(".magoagent"))
}

/// The tests' own folder, one per run: they never read or write the person's data (a test once replaced the hooks'
/// relay the installed app had put in it, which `~/.claude/settings.json` runs), whatever the build thinks it is.
fn test_dir() -> PathBuf {
    std::env::temp_dir().join(format!("magoagent-tests-{}", std::process::id()))
}

/// Where the app kept its data before the installer: Application Support on macOS, %APPDATA% on
/// Windows, $XDG_DATA_HOME (or ~/.local/share) elsewhere. The installer moves it into `data`. In development the
/// folder's name ends in `-dev`.
pub(crate) fn legacy_data_dir() -> Option<PathBuf> {
    if cfg!(test) {
        return Some(test_dir().join("data"));
    }

    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dev = if development() { "-dev" } else { "" };

    if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join(format!("Library/Application Support/MagoAgent{dev}")))
    } else if cfg!(windows) {
        var("APPDATA").map(|appdata| appdata.join(format!("MagoAgent{dev}")))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|home| home.join(".local/share"))).map(|dir| dir.join(format!("magoagent{dev}")))
    }
}

/// The live drawing shared by the app and the MCP server; MAGOAGENT_SCENE points elsewhere.
pub(crate) fn autosave_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("MAGOAGENT_SCENE") {
        // relative to where the app started, not to whatever folder a terminal is in later
        return Some(std::path::absolute(&path).unwrap_or_else(|_| PathBuf::from(path)));
    }

    let path = data_dir()?.join("autosave.mago");
    // drawings saved before the .mago extension
    let old = path.with_extension("rea");

    if !path.exists() && old.exists() {
        let _ = fs::rename(&old, &path);
    }

    Some(path)
}

pub(crate) fn prefs_path() -> Option<PathBuf> {
    autosave_path().map(|p| p.with_file_name("preferences.json"))
}

/// The direct chats (app/chat/direct.rs), beside the drawing.
pub(crate) fn chats_path() -> Option<PathBuf> {
    autosave_path().map(|p| p.with_file_name("chats.json"))
}

/// What was said in a chat whose agent keeps no file the app reads (Codex), beside chats.json.
pub(crate) fn chat_items_path(id: &str) -> Option<PathBuf> {
    autosave_path().map(|p| p.with_file_name("chats").join(format!("{id}.json")))
}

/// The password vault's entries (vault.rs), beside the drawing; the secrets are in the keychain.
pub(crate) fn vault_path() -> Option<PathBuf> {
    autosave_path().map(|p| p.with_file_name("vault.json"))
}

/// The API keys of the preferences: they live in the system keychain, not in preferences.json.
fn secrets(prefs: &mut Prefs) -> [(&'static str, &mut String); 2] {
    [("prefs-openai-key", &mut prefs.openai_key), ("prefs-voice-studio-key", &mut prefs.voice_studio_key)]
}

/// The preferences as the file gets them: each key that is in the keychain (put there now if it changed)
/// is left out. A keychain that refuses keeps its key in the file, so no one loses it. A key known to be there (put or
/// read back by this run) is not asked for again: each write would go to the keychain (D-Bus, Keychain) for nothing.
pub(crate) fn prefs_for_file(prefs: &Prefs, before: &Prefs) -> Prefs {
    static IN_KEYCHAIN: std::sync::Mutex<Vec<(&str, String)>> = std::sync::Mutex::new(Vec::new());
    let known = |id: &str, field: &str| IN_KEYCHAIN.lock().is_ok_and(|kept| kept.iter().any(|(at, key)| *at == id && key == field));

    let remember = |id: &'static str, field: Option<&str>| {
        if let Ok(mut kept) = IN_KEYCHAIN.lock() {
            kept.retain(|(at, _)| *at != id);
            kept.extend(field.map(|field| (id, field.to_string())));
        }
    };

    let (mut copy, mut old) = (prefs.clone(), before.clone());

    for ((id, field), (_, previous)) in secrets(&mut copy).into_iter().zip(secrets(&mut old)) {
        let changed = *field != *previous;

        if field.is_empty() {
            if changed {
                let _ = remove_secret(id);

                remember(id, None);
            }
        } else if (!changed && known(id, field)) || if changed { set_secret(id, field).is_ok() } else { take_secret(id).as_deref() == Some(field.as_str()) } {
            remember(id, Some(field));
            field.clear();
        }
    }

    copy
}

/// The saved preferences. An unreadable file is set aside, so the first change doesn't write over
/// it: where it went comes back instead. The keys come from the keychain; one still in the file (an
/// earlier build's) moves there, once.
pub(crate) fn read_prefs(path: &std::path::Path) -> (Option<Prefs>, Option<PathBuf>) {
    let Ok(data) = fs::read_to_string(path) else { return (None, None) };

    match serde_json::from_str::<Prefs>(&data) {
        Ok(mut prefs) => {
            let in_file = prefs.clone();

            prefs.move_old_defaults();

            for (id, field) in secrets(&mut prefs) {
                if field.is_empty() {
                    *field = take_secret(id).unwrap_or_default();
                }
            }

            let moved = prefs_for_file(&prefs, &Prefs::default());

            if moved != in_file
                && let Ok(json) = serde_json::to_string_pretty(&moved)
            {
                let _ = write_atomic(path, json);
            }

            (Some(prefs), None)
        }
        Err(_) => (None, set_aside(path).ok()),
    }
}

/// The direct chats (chat/direct.rs). Same as `read_prefs`: an unreadable file is set aside, so the
/// next save doesn't write an empty list over it.
pub(crate) fn read_chats(path: &std::path::Path) -> (Vec<crate::app::chat::direct::Chat>, Option<PathBuf>) {
    let Ok(data) = fs::read(path) else { return (Vec::new(), None) };

    match serde_json::from_slice(&data) {
        Ok(chats) => (chats, None),
        Err(_) => (Vec::new(), set_aside(path).ok()),
    }
}

pub(crate) fn portal_profile_path(id: &str) -> Option<PathBuf> {
    autosave_path().map(|p| p.with_file_name("perfis").join(portal_profile_name(id)))
}

pub(crate) fn portal_profile_name(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || "-_".contains(c) { c } else { '_' }).collect()
}

/// A JSON file read into `T`; None when it is missing or does not parse.
pub(crate) fn read_json<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Option<T> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

pub(crate) fn modified(path: &std::path::Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

pub(crate) fn read_scene_file(path: &std::path::Path) -> Result<(Scene, Option<SystemTime>), SceneError> {
    let stamp = modified(path);

    let bytes = fs::read(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => SceneError::Missing,
        _ => SceneError::Io(e.to_string()),
    })?;

    let data = String::from_utf8(bytes).map_err(|e| SceneError::Unreadable(e.to_string()))?;
    let mut scene = parse_scene(&data)?;

    adopt_note_files(path, &mut scene, stamp);
    Ok((scene, stamp))
}

/// A note's buttons that are not one of the app's actions came from outside (a drawing, the clipboard): they go.
pub(crate) fn keep_app_buttons(element: &mut Element) {
    element.note.buttons.retain(|button| crate::mcp::app_tools::is_action(&button.action));
}

/// Where the app records the `.md` paths it moved notes to (one per line), beside the scene.
fn moved_registry(path: &std::path::Path) -> PathBuf {
    path.with_file_name("notas").join("destinos.txt")
}

/// Records `file` as a place the app itself moved a note to.
pub(crate) fn register_moved_note_file(path: &std::path::Path, file: &std::path::Path) -> std::io::Result<()> {
    let registry = moved_registry(path);
    let mut known = fs::read_to_string(&registry).unwrap_or_default();
    let line = file.to_string_lossy();

    if !known.lines().any(|known_line| known_line == line) {
        known.push_str(&line);
        known.push('\n');
        fs::create_dir_all(registry.parent().unwrap_or(std::path::Path::new(".")))?;
        write_atomic(&registry, known)?;
    }

    Ok(())
}

/// Each note's text lives in `notas/<id>.md` beside the scene, written with it (or in the folder it was moved to,
/// which only counts when the app recorded that move: a drawing from outside can't point a note at another file).
pub(crate) fn note_file(path: &std::path::Path, note: &Element) -> PathBuf {
    if let Some(moved) = note.note.file.as_deref().map(PathBuf::from)
        && moved.is_absolute()
        && moved.extension().is_some_and(|extension| extension == "md")
        && fs::read_to_string(moved_registry(path)).is_ok_and(|known| known.lines().any(|line| std::path::Path::new(line) == moved))
    {
        return moved;
    }

    path.with_file_name("notas").join(format!("{}.md", note.id))
}

/// The label index (the text) of every note in the scene.
fn note_labels(scene: &Scene) -> Vec<(usize, usize)> {
    (0..scene.elements.len()).filter(|i| scene.elements[*i].created.is_some()).filter_map(|i| note_label(&scene.elements, i).map(|l| (i, l))).collect()
}

/// What each note's file held when the app last wrote or read it.
static WRITTEN_NOTES: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<PathBuf, String>>> = std::sync::LazyLock::new(Default::default);

fn write_note_files(path: &std::path::Path, scene: &Scene) {
    for (note, label) in note_labels(scene) {
        let ElementKind::Text { value, .. } = &scene.elements[label].kind else { continue };
        let file = note_file(path, &scene.elements[note]);
        // the text last written there is remembered: an unchanged note costs no read of its file at every autosave
        let mut written = WRITTEN_NOTES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);

        if written.get(&file) == Some(value) && file.exists() {
            continue;
        }

        if fs::read_to_string(&file).unwrap_or_default() == *value || {
            let _ = file.parent().map(fs::create_dir_all);

            write_atomic(&file, value).is_ok()
        } {
            written.insert(file, value.clone());
        }
    }
}

/// A note's `.md` edited after the scene was written (outside the app) wins over the scene's text.
fn adopt_note_files(path: &std::path::Path, scene: &mut Scene, scene_stamp: Option<SystemTime>) {
    for (note, label) in note_labels(scene) {
        let file = note_file(path, &scene.elements[note]);
        let (Some(newer), Ok(text)) = (modified(&file).zip(scene_stamp).map(|(m, s)| m > s), fs::read_to_string(&file)) else { continue };

        if let (true, ElementKind::Text { value, .. }) = (newer, &mut scene.elements[label].kind) {
            *value = text;
        }
    }
}

/// The name a set-aside file goes by in a message (the folder is the one it was in).
pub(crate) fn kept_name(kept: &std::path::Path) -> String {
    kept.file_name().map_or_else(|| kept.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// Moves an unreadable drawing out of the way as `<name>.bad-<ms>`, so a fresh one can start
/// without losing it.
pub(crate) fn set_aside(path: &std::path::Path) -> std::io::Result<PathBuf> {
    let ms = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis();
    let mut kept = path.as_os_str().to_owned();

    kept.push(format!(".bad-{ms}"));
    let kept = PathBuf::from(kept);

    fs::rename(path, &kept)?;
    Ok(kept)
}

/// Write-then-rename, so another process (or the next start, after a crash) never reads half a file.
pub(crate) fn write_atomic(path: &std::path::Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));

    let written = (|| {
        let mut file = fs::File::create(&tmp)?;

        std::io::Write::write_all(&mut file, bytes.as_ref())?;
        // without it a power cut can leave the renamed file empty
        file.sync_all()?;
        rename_over(&tmp, path)
    })();

    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }

    // the rename itself lives in the folder: without this a power cut can bring the old file back
    if cfg!(unix)
        && written.is_ok()
        && let Some(dir) = path.parent()
    {
        let _ = fs::File::open(dir).and_then(|dir| dir.sync_all());
    }

    written
}

/// The rename of `write_atomic`. On Windows an antivirus or the indexer holding the target open refuses it for a
/// moment: tried again a few times (about half a second in all) before giving up.
fn rename_over(tmp: &std::path::Path, path: &std::path::Path) -> std::io::Result<()> {
    if cfg!(windows) {
        for wait in [10, 30, 100, 300] {
            match fs::rename(tmp, path) {
                Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => std::thread::sleep(std::time::Duration::from_millis(wait)),
                done => return done,
            }
        }
    }

    fs::rename(tmp, path)
}

pub(crate) fn write_scene_file(path: &std::path::Path, scene: &Scene) -> std::io::Result<Option<SystemTime>> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }

    let before = modified(path);

    // the notes' files first: the scene is then never older than them, so a newer one was edited outside
    write_note_files(path, scene);
    write_atomic(path, serde_json::to_string(scene).map_err(std::io::Error::other)?)?;

    // two writes inside one tick of the file system's clock would carry the same stamp, and whoever knows the first
    // would take the second for it: the stamp always moves forward (a millisecond; two seconds where it is that coarse)
    if let Some(before) = before {
        for step in [1, 2000] {
            if modified(path).is_none_or(|stamp| stamp > before) {
                break;
            }

            let _ = fs::File::options().write(true).open(path).and_then(|file| file.set_modified(before + std::time::Duration::from_millis(step)));
        }
    }

    Ok(modified(path))
}

/// The app's write of the live drawing: under the lock the MCP takes, and only while the file is still the one this
/// window last read (`known`), so neither side writes over what the other just wrote. A file that is gone is written
/// again. A version goes to the history.
pub(crate) fn write_scene_if_unchanged(path: &std::path::Path, scene: &Scene, known: Option<SystemTime>) -> std::io::Result<Option<SystemTime>> {
    // the lock's file needs the folder, which a first run does not have yet
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }

    let _lock = crate::mcp::calls::scene_lock(path).map_err(std::io::Error::other)?;

    if modified(path).is_some_and(|stamp| Some(stamp) != known) {
        return Err(std::io::Error::other("o desenho mudou no disco"));
    }

    let stamp = write_scene_file(path, scene)?;

    if !scene.elements.is_empty() {
        keep_version(path, HISTORY_EVERY);
    }

    Ok(stamp)
}

/// Three-way merge by element id: whatever changed in `external` since `base` wins,
/// local edits to untouched elements and locally new elements survive.
pub(crate) fn merge_scenes(base: &Scene, local: &Scene, external: &Scene) -> Scene {
    // by id, the first one winning as a search would
    fn index(scene: &Scene) -> std::collections::HashMap<&str, &Element> {
        scene.elements.iter().rev().map(|e| (e.id.as_str(), e)).collect()
    }

    let (base_ids, local_ids, external_ids) = (index(base), index(local), index(external));

    let mut elements: Vec<Element> = external
        .elements
        .iter()
        .filter_map(|ext| match base_ids.get(ext.id.as_str()) {
            // untouched outside: keep the local version (or the local deletion)
            Some(old) if *old == ext => local_ids.get(ext.id.as_str()).map(|e| (*e).clone()),
            _ => Some(ext.clone()),
        })
        .collect();

    elements.extend(local.elements.iter().filter(|e| !base_ids.contains_key(e.id.as_str()) && !external_ids.contains_key(e.id.as_str())).cloned());
    let background = if external.background != base.background { external.background } else { local.background };

    // the groups the same way: an untouched outside keeps the local version
    let mut groups: Vec<FrameGroup> = external
        .groups
        .iter()
        .filter_map(|ext| match base.groups.iter().find(|g| g.id == ext.id) {
            Some(old) if old == ext => local.groups.iter().find(|g| g.id == ext.id).cloned(),
            _ => Some(ext.clone()),
        })
        .collect();

    groups.extend(local.groups.iter().filter(|g| !base.groups.iter().chain(&external.groups).any(|o| o.id == g.id)).cloned());
    Scene { version: external.version, elements, background, agent: None, agent_terminal: None, groups }
}

#[cfg(test)]
mod portal_profile_tests {
    #[test]
    fn profile_names_are_filesystem_safe() {
        assert_eq!(super::portal_profile_name("abc-123_X"), "abc-123_X");
        assert_eq!(super::portal_profile_name("../a:b"), "___a_b");
    }
}
