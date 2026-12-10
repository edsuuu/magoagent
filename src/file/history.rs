//! The drawing's history: copies of the scene file in a folder beside it (`<name>.historico/<ms>.mago`), the last
//! `HISTORY_KEEP` of them and at most one every `HISTORY_EVERY`, to go back to and to open when the scene is unreadable.
//! And the app's own write of the live drawing, which feeds it.

use crate::prelude::*;
use std::time::Duration;

pub(crate) const HISTORY_KEEP: usize = 20;
pub(crate) const HISTORY_EVERY: Duration = Duration::from_secs(300);

pub(crate) fn history_dir(scene: &std::path::Path) -> PathBuf {
    scene.with_extension("historico")
}

/// The versions kept of `scene`, the newest first: when each was kept (ms since 1970) and its file.
pub(crate) fn versions(scene: &std::path::Path) -> Vec<(u64, PathBuf)> {
    let mut kept: Vec<(u64, PathBuf)> = fs::read_dir(history_dir(scene))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "mago"))
        .filter_map(|path| Some((path.file_stem()?.to_str()?.parse().ok()?, path)))
        .collect();

    kept.sort_by_key(|version| std::cmp::Reverse(version.0));
    kept
}

/// Keeps the scene file as it is on disk as a version, unless the newest one is younger than `every` (one dated in
/// the future, a clock set back, does not count) or is the very same drawing; the ones past `HISTORY_KEEP` go. The
/// caller holds the scene's lock (or knows nobody is writing it).
pub(crate) fn keep_version(scene: &std::path::Path, every: Duration) {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let kept = versions(scene);
    let recent = kept.iter().find(|(at, _)| *at <= now).is_some_and(|(at, _)| now - at < every.as_millis() as u64);

    if recent || kept.first().is_some_and(|(_, newest)| fs::read(newest).ok() == fs::read(scene).ok()) {
        return;
    }

    let dir = history_dir(scene);
    // copied under another extension first: a copy cut short is never listed as a version
    let tmp = dir.join(format!("{now}.tmp"));
    let copied = fs::create_dir_all(&dir).and_then(|_| fs::copy(scene, &tmp)).and_then(|_| fs::rename(&tmp, dir.join(format!("{now}.mago"))));

    if copied.is_err() {
        let _ = fs::remove_file(tmp);

        return;
    }

    for (_, old) in kept.iter().skip(HISTORY_KEEP - 1) {
        let _ = fs::remove_file(old);
    }
}

/// The newest version that still reads as a drawing, and when it was kept. A note's `.md` written after that (the
/// notes outlive the scene file) wins over the version's text, as when the scene itself is read.
pub(crate) fn last_good(scene: &std::path::Path) -> Option<(u64, Scene)> {
    let (at, mut good) = versions(scene).into_iter().find_map(|(at, file)| Some((at, parse_scene(&fs::read_to_string(file).ok()?).ok()?)))?;

    super::adopt_note_files(scene, &mut good, SystemTime::UNIX_EPOCH.checked_add(Duration::from_millis(at)));
    Some((at, good))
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
