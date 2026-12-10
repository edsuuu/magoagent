//! The drawing's history: copies of the scene file in a folder beside it (`<name>.historico/<ms>.mago`), the last
//! `HISTORY_KEEP` of them and at most one every `HISTORY_EVERY`, to go back to and to open when the scene is unreadable.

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

/// Keeps the scene file as it is on disk as a version, unless the newest one is younger than `every`; the ones past
/// `HISTORY_KEEP` go. The caller holds the scene's lock (or knows nobody is writing it).
pub(crate) fn keep_version(scene: &std::path::Path, every: Duration) {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let kept = versions(scene);

    if kept.first().is_some_and(|(at, _)| now.abs_diff(*at) < every.as_millis() as u64) {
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

/// The newest version that still reads as a drawing, and when it was kept.
pub(crate) fn last_good(scene: &std::path::Path) -> Option<(u64, Scene)> {
    versions(scene).into_iter().find_map(|(at, file)| Some((at, parse_scene(&fs::read_to_string(file).ok()?).ok()?)))
}
