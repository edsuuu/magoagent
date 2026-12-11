//! Escolher versão (Ajustes › Sobre, MCP `choose_version`): as releases publicadas com o pacote deste sistema, mais
//! novas e mais antigas que esta, e a escolhida se instala pelo caminho do Atualizar (updates.rs). Uma mais nova é uma
//! atualização comum. Uma mais antiga leva antes uma cópia da pasta de dados, ao lado dela, e a versão de que a pessoa
//! saiu fica pulada (`Prefs.update_skipped`); no Windows o MSI antigo recusa instalar por cima do novo, então o
//! atualizador desinstala esta e instala a escolhida (updater.rs), com o MSI desta à mão para reinstalá-la se a
//! escolhida falhar.

use super::updates::{
    CLOSES_AND_REOPENS, Msg, Package, Release, UpdateState, download_installer, github_get, installer_path, installs_in_place, is_newer, release_of,
};
use crate::prelude::*;
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};

/// The latest 100 releases (GitHub's largest page): the list reaches no further back.
const RELEASES: &str = "https://api.github.com/repos/edsuuu/magoagent/releases?per_page=100";
/// The oldest version that keeps `Prefs.update_skipped` (0.0.29): an older one would offer again the version left.
const OLDEST: &str = "0.0.29";

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum VersionsState {
    #[default]
    Idle,
    Loading,
    /// The versions one can pick, the newest first, this one among them when it was published.
    Listed(Vec<Release>),
    Failed(String),
}

#[derive(Default)]
pub(crate) struct Versions {
    pub(crate) state: VersionsState,
    receiver: Option<Receiver<Result<Vec<Release>, String>>>,
    /// This version's release, read with the list: on Windows its MSI puts it back when an older one fails.
    current: Option<Release>,
    /// The version picked: the warning that the app closes and reopens is on screen.
    pub(crate) confirming: Option<String>,
}

/// GitHub's `releases` answer: the published ones (no drafts, no pre-releases), each with the installer `package` takes.
pub(super) fn parse_releases(json: &str, package: Package) -> Result<Vec<Release>, String> {
    let parsed: Value = serde_json::from_str(json).map_err(|_| "a resposta do GitHub não foi entendida".to_string())?;

    let Some(list) = parsed.as_array() else {
        return Err(match parsed["message"].as_str() {
            Some(other) => format!("o GitHub respondeu: {other}"),
            None => "a resposta do GitHub não traz releases".into(),
        });
    };

    let published = list.iter().filter(|release| release["draft"] != true && release["prerelease"] != true);

    Ok(published.filter_map(|release| Some(release_of(release, release["tag_name"].as_str()?, false, package))).collect())
}

/// The versions shown from `current`, the newest first: every one with an installer for this system (an older one only
/// from `OLDEST` on), and `current` itself, marked in the list.
pub(crate) fn version_choices(releases: &[Release], current: &str) -> Vec<Release> {
    let wanted = |release: &&Release| release.version == current || release.installer.is_some() && !is_newer(OLDEST, &release.version);
    let mut choices: Vec<Release> = releases.iter().filter(wanted).cloned().collect();

    choices.sort_by_key(|release| std::cmp::Reverse(crate::install::version_key(&release.version)));
    choices.dedup_by(|one, other| one.version == other.version);
    choices
}

/// Whether `version` is older than this program: going there copies the data and skips this one.
pub(crate) fn is_older(version: &str) -> bool {
    is_newer(env!("CARGO_PKG_VERSION"), version)
}

/// Where the copy of the data folder `data` goes before leaving `version`: beside it, a new folder each time.
pub(crate) fn backup_target(data: &Path, version: &str) -> PathBuf {
    let name = data.file_name().map_or_else(|| "dados".into(), |name| name.to_string_lossy().into_owned());

    (1..)
        .map(|count| data.with_file_name(if count == 1 { format!("{name}-copia-{version}") } else { format!("{name}-copia-{version}-{count}") }))
        .find(|path| !path.exists())
        .unwrap_or_default()
}

/// The data folder `from` copied into `to`, but the speech model (`voz`), which Ditar downloads again.
// ponytail: copies the files as they are while the app runs (eventos.db included), before the last save; a copy after
// `save_everything` if a version ever needs the very last minute
pub(crate) fn backup(from: &Path, to: &Path) -> std::io::Result<()> {
    copy_tree(from, to, true)
}

fn copy_tree(from: &Path, to: &Path, top: bool) -> std::io::Result<()> {
    fs::create_dir_all(to)?;

    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;

        if top && entry.file_name() == "voz" {
            continue;
        }

        if kind.is_dir() {
            copy_tree(&entry.path(), &to.join(entry.file_name()), false)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), to.join(entry.file_name()))?;
        }
    }

    Ok(())
}

/// What the person is told before installing `version`: a newer one as the Atualizar says it; an older one with the copy
/// of the data and the version skipped.
pub(crate) fn version_warning(version: &str) -> String {
    let current = env!("CARGO_PKG_VERSION");

    if !is_older(version) {
        return CLOSES_AND_REOPENS.replace("na versão nova", &format!("na versão {version}"));
    }

    let copy = crate::file::data_dir().map_or_else(|| "uma pasta ao lado da pasta de dados".into(), |data| backup_target(&data, current).display().to_string());

    let windows = if cfg!(windows) {
        format!(" No Windows, a {current} é desinstalada e a {version} instalada no lugar; a pasta data fica onde está.")
    } else {
        String::new()
    };

    format!(
        "O MagoAgent salva o seu trabalho, encerra os terminais e agentes abertos, fecha e reabre na versão {version}. Antes, uma cópia da pasta de dados vai para {copy}: a {version} pode não ler tudo o que a {current} gravou.{windows} A {current} fica pulada: o app só volta a oferecer atualização quando sair uma versão mais nova que ela."
    )
}

/// What the "Escolher versão" row says under its name.
pub(crate) fn versions_hint(state: &VersionsState) -> String {
    match state {
        VersionsState::Idle => "Instala qualquer versão publicada, mais nova ou mais antiga que esta.".into(),
        VersionsState::Loading => "Buscando as versões no GitHub…".into(),
        VersionsState::Listed(list) if list.iter().all(|release| release.version == env!("CARGO_PKG_VERSION")) => {
            "Nenhuma outra versão publicada com o pacote deste sistema.".into()
        }
        VersionsState::Listed(_) => "Escolha a versão; o app avisa o que vai acontecer antes de fechar.".into(),
        VersionsState::Failed(why) => format!("A lista não veio: {why}."),
    }
}

/// A version's line in the list: the one installed, or newer or older, with the size of its package.
pub(crate) fn version_hint(release: &Release) -> String {
    let size = release.size.map(|bytes| format!(" · pacote de {} MB", bytes.div_ceil(1_048_576))).unwrap_or_default();

    if release.version == env!("CARGO_PKG_VERSION") {
        "A instalada".into()
    } else if is_older(&release.version) {
        format!("Mais antiga{size}")
    } else {
        format!("Mais nova{size}")
    }
}

impl DrawingApp {
    /// Asks GitHub for the releases in the background (`poll_versions` reads the answer).
    pub(crate) fn versions_list(&mut self) {
        if self.updates.versions.state == VersionsState::Loading {
            return;
        }

        let (sender, receiver) = channel();

        self.updates.versions.receiver = Some(receiver);
        self.updates.versions.state = VersionsState::Loading;
        std::thread::spawn(move || _ = sender.send(github_get(RELEASES).and_then(|json| parse_releases(&json, Package::here()))));
    }

    /// Once per frame, from `poll_updates`: the list, when it came.
    pub(super) fn poll_versions(&mut self) {
        let Some(answer) = self.updates.versions.receiver.as_ref().and_then(|receiver| receiver.try_recv().ok()) else { return };
        let current = env!("CARGO_PKG_VERSION");

        self.updates.versions.receiver = None;

        self.updates.versions.state = match answer {
            Ok(releases) => {
                self.updates.versions.current = releases.iter().find(|release| release.version == current).cloned();
                VersionsState::Listed(version_choices(&releases, current))
            }
            Err(why) => VersionsState::Failed(why),
        };
    }

    fn listed_release(&self, version: &str) -> Option<Release> {
        match &self.updates.versions.state {
            VersionsState::Listed(list) => list.iter().find(|release| release.version == version).cloned(),
            _ => None,
        }
    }

    /// A version picked in the list: the warning first, when the app is going to close.
    pub(crate) fn version_pick(&mut self, version: &str) {
        let closes = self.listed_release(version).is_some_and(|release| installs_in_place(&release));

        if closes && version != env!("CARGO_PKG_VERSION") {
            self.updates.versions.confirming = Some(version.into());
        } else {
            let said = self.version_install(version);

            self.toast(said.unwrap_or_else(|why| why));
        }
    }

    /// Installs `version`: a newer one by the Atualizar (`update_install`); an older one after the copy of the data, its
    /// installer (and on Windows this version's, to undo) downloaded and checked, then the Atualizar's way
    /// (`poll_updates_at`). Where the app can't install itself, the release's page opens.
    pub(crate) fn version_install(&mut self, version: &str) -> Result<String, String> {
        let release = self.listed_release(version).ok_or_else(|| format!("a versão {version} não está na lista; peça a lista de novo"))?;
        let current = env!("CARGO_PKG_VERSION");

        self.updates.versions.confirming = None;

        if version == current {
            return Err(format!("a {version} já é a versão instalada"));
        }

        if !installs_in_place(&release) {
            crate::app::browser::open_external(&release.page);

            return Ok(format!("Neste sistema a versão {version} se instala pela página da release, que foi aberta."));
        }

        if matches!(self.updates.state, UpdateState::Checking | UpdateState::Downloading(_) | UpdateState::Started(_)) {
            return Err("há uma verificação ou atualização em andamento; espere ela terminar".into());
        }

        let reopens = format!("Baixando e conferindo a versão {version}; depois o app salva o trabalho, para os agentes, fecha e reabre nela.");

        // a newer one is an update like any other
        if !is_older(version) {
            self.updates.state = UpdateState::Available(release);
            self.update_install()?;

            return Ok(reopens);
        }

        let data = crate::file::data_dir().ok_or("não sei onde ficam os dados do app")?;
        let copy = backup_target(&data, current);

        // the MSI that puts this version back if the older one fails to install
        let fallback = if cfg!(windows) {
            let mine = self.updates.versions.current.clone().filter(|release| release.installer.is_some());

            Some(mine.ok_or_else(|| {
                format!("a versão {current} não está nas releases do GitHub: sem o instalador dela não há como desfazer se a {version} falhar; nada foi feito")
            })?)
        } else {
            None
        };

        self.updates.fallback = fallback.as_ref().and_then(installer_path);
        // saved with the work before the app closes: the version left is offered again only when a newer one comes out
        self.prefs.update_skipped = current.into();
        self.updates.confirming = false;
        let (sender, receiver) = channel();
        let target = copy.clone();

        self.updates.receiver = Some(receiver);
        self.updates.state = UpdateState::Downloading(release.clone());

        std::thread::spawn(move || {
            let ready = backup(&data, &target)
                .map_err(|error| format!("a cópia dos dados em {} falhou ({error}); nada foi feito", target.display()))
                .and_then(|()| fallback.as_ref().map_or(Ok(()), |mine| download_installer(mine).map(drop)))
                .and_then(|()| download_installer(&release));

            _ = sender.send(Msg::Downloaded(ready, release));
        });

        Ok(format!("Cópia dos dados em {}. {reopens}", copy.display()))
    }

    /// The `choose_version` action of the MCP: without `version`, the list (asked again to GitHub); with it, the install,
    /// which closes and reopens the app: without `confirmed` it only says so.
    pub(crate) fn act_choose_version(&mut self, version: Option<&str>, confirmed: bool) -> Result<String, String> {
        let Some(version) = version.filter(|version| !version.is_empty()) else {
            let said = match &self.updates.versions.state {
                VersionsState::Listed(list) => {
                    let current = env!("CARGO_PKG_VERSION");

                    let names: Vec<String> = list
                        .iter()
                        .map(|release| if release.version == current { format!("{current} (a instalada)") } else { release.version.clone() })
                        .collect();

                    format!(
                        "Versão {current}. Publicadas com o pacote deste sistema (mais novas primeiro): {}. Chame `choose_version` com `version`.",
                        names.join(", ")
                    )
                }
                VersionsState::Loading => return Ok("Buscando as versões no GitHub; pergunte de novo em instantes.".into()),
                VersionsState::Failed(why) => format!("A lista não veio: {why}."),
                VersionsState::Idle => String::new(),
            };

            if matches!(self.updates.versions.state, VersionsState::Idle | VersionsState::Failed(_)) {
                self.versions_list();

                return Ok(format!("{said} A lista foi pedida ao GitHub; pergunte de novo em instantes.").trim().to_string());
            }

            return Ok(said);
        };

        let release =
            self.listed_release(version).ok_or_else(|| format!("a versão {version} não está na lista; chame `choose_version` sem version para vê-la"))?;

        if installs_in_place(&release) && !confirmed && version != env!("CARGO_PKG_VERSION") {
            return Ok(format!(
                "{} Nada foi feito ainda: avise a pessoa e, com o aval dela, chame `choose_version` de novo com version e confirmed true.",
                version_warning(version)
            ));
        }

        self.version_install(version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str, installer: bool) -> Release {
        Release {
            version: version.into(),
            notes: String::new(),
            page: String::new(),
            installer: installer.then(|| format!("https://github.com/edsuuu/magoagent/releases/download/v{version}/x")),
            digest: None,
            size: None,
        }
    }

    fn versions(list: &[Release]) -> Vec<&str> {
        list.iter().map(|release| release.version.as_str()).collect()
    }

    #[test]
    fn the_list_has_the_published_versions_with_a_package_for_this_system() {
        let asset = |version: &str, name: &str| {
            format!(
                r#"{{"name":"{name}","browser_download_url":"https://github.com/edsuuu/magoagent/releases/download/v{version}/{name}","digest":"sha256:00","size":3145728}}"#
            )
        };

        let entry = |version: &str, extra: &str, assets: &[String]| format!(r#"{{"tag_name":"v{version}"{extra},"assets":[{}]}}"#, assets.join(","));

        let answer = format!(
            "[{}]",
            [
                entry("0.0.45", r#","draft":true"#, &[asset("0.0.45", "MagoAgent-0.0.45-macos-arm64.zip")]),
                entry("0.0.44", "", &[asset("0.0.44", "MagoAgent-0.0.44-macos-arm64.zip"), asset("0.0.44", "MagoAgent-0.0.44.msi")]),
                entry("0.0.43", "", &[asset("0.0.43", "MagoAgent-0.0.43-macos-arm64.zip"), asset("0.0.43", "MagoAgent-0.0.43.msi")]),
                entry("0.0.42", "", &[asset("0.0.42", "MagoAgent-0.0.42-macos-arm64.zip"), asset("0.0.42", "MagoAgent-0.0.42.msi")]),
                entry("0.0.41", r#","prerelease":true"#, &[asset("0.0.41", "MagoAgent-0.0.41.msi")]),
                entry("0.0.40", "", &[asset("0.0.40", "MagoAgent-0.0.40.msi")]),
            ]
            .join(",")
        );

        let mac = parse_releases(&answer, Package::MacZip).unwrap();

        assert_eq!(versions(&mac), ["0.0.44", "0.0.43", "0.0.42", "0.0.40"], "no drafts nor pre-releases");
        assert_eq!(mac[1].size, Some(3_145_728));
        assert_eq!(versions(&version_choices(&mac, "0.0.43")), ["0.0.44", "0.0.43", "0.0.42"], "the 0.0.40 has no zip for a Mac");
        let windows = parse_releases(&answer, Package::Msi).unwrap();

        assert_eq!(versions(&version_choices(&windows, "0.0.43")), ["0.0.44", "0.0.43", "0.0.42", "0.0.40"]);
        assert_eq!(version_choices(&windows, "0.0.43")[2].digest.as_deref(), Some("sha256:00"));
        assert!(parse_releases(&answer, Package::Deb).unwrap().iter().all(|release| release.installer.is_none()), "no .deb in these");
        assert!(parse_releases(r#"{"message":"rate limit"}"#, Package::Msi).unwrap_err().contains("rate limit"));
        assert!(parse_releases("<html>", Package::Msi).is_err());
    }

    #[test]
    fn newer_and_older_versions_newest_first_the_current_one_marked_and_none_older_than_0_0_29() {
        let numbers = ["0.0.30", "0.0.44", "0.0.36", "0.0.43", "0.0.39", "0.0.37", "0.0.42", "0.0.38", "0.0.28", "0.1.0"];
        let all: Vec<Release> = numbers.iter().map(|version| release(version, true)).collect();

        assert_eq!(
            versions(&version_choices(&all, "0.0.43")),
            ["0.1.0", "0.0.44", "0.0.43", "0.0.42", "0.0.39", "0.0.38", "0.0.37", "0.0.36", "0.0.30"],
            "no cut: every newer and older one; not 0.0.28, which forgets the skipped version"
        );

        let bare = [release("0.0.44", false), release("0.0.43", false), release("0.0.41", true)];

        assert_eq!(versions(&version_choices(&bare, "0.0.43")), ["0.0.43", "0.0.41"], "the current one shows even without a package; others need one");
        assert!(is_older("0.0.1") && !is_older("99.0.0") && !is_older(env!("CARGO_PKG_VERSION")));
        assert_eq!(version_hint(&Release { size: Some(1), ..release("0.0.1", true) }), "Mais antiga · pacote de 1 MB");
        assert_eq!(version_hint(&release("99.0.0", true)), "Mais nova");
        assert_eq!(version_hint(&release(env!("CARGO_PKG_VERSION"), true)), "A instalada");
    }

    #[test]
    fn the_copy_of_the_data_goes_beside_it_without_the_speech_model() {
        let folder = std::env::temp_dir().join(format!("magoagent-volta-{}", std::process::id()));
        let data = folder.join("MagoAgent");

        let _ = fs::remove_dir_all(&folder);

        fs::create_dir_all(data.join("voz/modelo")).unwrap();
        fs::create_dir_all(data.join("fichario")).unwrap();
        fs::write(data.join("autosave.mago"), "desenho").unwrap();
        fs::write(data.join("fichario/a.json"), "nota").unwrap();
        fs::write(data.join("voz/modelo/grande.onnx"), "modelo").unwrap();
        let target = backup_target(&data, "0.0.43");

        assert_eq!(target, folder.join("MagoAgent-copia-0.0.43"));
        backup(&data, &target).unwrap();
        assert_eq!(fs::read_to_string(target.join("autosave.mago")).unwrap(), "desenho");
        assert_eq!(fs::read_to_string(target.join("fichario/a.json")).unwrap(), "nota");
        assert!(!target.join("voz").exists(), "the speech model is downloaded again");
        assert_eq!(backup_target(&data, "0.0.43"), folder.join("MagoAgent-copia-0.0.43-2"), "an earlier copy is never written over");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_version_left_is_offered_again_only_when_a_newer_one_comes_out() {
        let mut app = DrawingApp::default();

        // the version left, skipped: what `version_install` keeps in the preferences going to an older one
        app.prefs.update_skipped = "99.0.0".into();
        app.updates.answer_for_test(Ok(Some(release("99.0.0", true))), true);
        app.poll_updates_at(now_ms());
        assert_eq!(app.updates.offer, None, "the version left is not offered");
        assert!(matches!(app.updates.state, UpdateState::Available(_)), "it stays in Ajustes › Sobre");
        app.updates.answer_for_test(Ok(Some(release("99.0.1", true))), true);
        app.poll_updates_at(now_ms());
        assert_eq!(app.updates.offer.map(|release| release.version), Some("99.0.1".into()), "a newer one is");
    }

    #[test]
    fn a_version_comes_from_the_list_and_the_warning_says_what_happens() {
        let mut app = DrawingApp::default();
        let current = env!("CARGO_PKG_VERSION");

        assert!(app.act_choose_version(Some("0.0.1"), true).is_err(), "no list yet");
        app.updates.versions.state = VersionsState::Listed(vec![release("99.0.0", true), release(current, true), release("0.0.30", true)]);
        let said = app.act_choose_version(None, false).unwrap();

        assert!(said.contains("99.0.0") && said.contains(&format!("{current} (a instalada)")) && said.contains("0.0.30"), "{said}");
        assert!(app.version_install("0.0.2").is_err(), "not in the list");
        assert!(app.version_install(current).unwrap_err().contains("já é a versão instalada"));
        let older = version_warning("0.0.30");

        assert!(older.contains("reabre na versão 0.0.30") && older.contains("-copia-") && older.contains("fica pulada"), "{older}");
        let newer = version_warning("99.0.0");

        assert!(newer.contains("reabre já na versão 99.0.0") && !newer.contains("cópia") && !newer.contains("pulada"), "{newer}");
    }
}
