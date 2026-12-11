//! Voltar para uma versão anterior (Ajustes › Sobre, MCP `downgrade`): as últimas releases publicadas, mais velhas que
//! esta e com o pacote deste sistema; a escolhida se instala pelo caminho do Atualizar (updates.rs), depois de uma cópia
//! da pasta de dados ao lado dela, e a versão de que a pessoa saiu fica pulada (`Prefs.update_skipped`). No Windows o MSI
//! antigo recusa instalar por cima do novo: o atualizador desinstala esta e instala a escolhida (updater.rs), com o MSI
//! desta à mão para reinstalá-la se a escolhida falhar.

use super::updates::{Msg, Package, Release, UpdateState, download_installer, github_get, installer_path, installs_in_place, is_newer, release_of};
use crate::prelude::*;
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};

const RELEASES: &str = "https://api.github.com/repos/edsuuu/magoagent/releases?per_page=30";
/// How many older versions the list shows.
const SHOWN: usize = 5;
/// The oldest version that keeps `Prefs.update_skipped` (0.0.29): an older one would offer again the version left.
const OLDEST: &str = "0.0.29";

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum OlderState {
    #[default]
    Idle,
    Loading,
    /// The versions one can go back to, the newest first.
    Listed(Vec<Release>),
    Failed(String),
}

#[derive(Default)]
pub(crate) struct Older {
    pub(crate) state: OlderState,
    receiver: Option<Receiver<Result<Vec<Release>, String>>>,
    /// This version's release, read with the list: on Windows its MSI puts it back when the older one fails.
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

/// The versions one can go back to from `current`: older ones with an installer for this system, the newest first.
pub(crate) fn older_choices(releases: &[Release], current: &str) -> Vec<Release> {
    let mut choices: Vec<Release> = releases
        .iter()
        .filter(|release| release.installer.is_some() && is_newer(current, &release.version) && !is_newer(OLDEST, &release.version))
        .cloned()
        .collect();

    choices.sort_by_key(|release| std::cmp::Reverse(crate::install::version_key(&release.version)));
    choices.truncate(SHOWN);
    choices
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

/// What the person is told before going back to `version`.
pub(crate) fn downgrade_warning(version: &str) -> String {
    let current = env!("CARGO_PKG_VERSION");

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

/// What the "Voltar para uma versão anterior" row says under its name.
pub(crate) fn older_hint(state: &OlderState) -> String {
    match state {
        OlderState::Idle => "Instala de novo uma das últimas versões publicadas, para quando esta der problema.".into(),
        OlderState::Loading => "Buscando as versões no GitHub…".into(),
        OlderState::Listed(list) if list.is_empty() => "Nenhuma versão anterior publicada com o pacote deste sistema.".into(),
        OlderState::Listed(_) => "Escolha a versão; o app avisa o que vai acontecer antes de fechar.".into(),
        OlderState::Failed(why) => format!("A lista não veio: {why}."),
    }
}

/// A version's line in the list: the size of its package, when GitHub says it.
pub(crate) fn size_hint(release: &Release) -> String {
    release.size.map(|bytes| format!("Pacote de {} MB", bytes.div_ceil(1_048_576))).unwrap_or_default()
}

impl DrawingApp {
    /// Asks GitHub for the releases in the background (`poll_downgrade` reads the answer).
    pub(crate) fn downgrade_list(&mut self) {
        if self.updates.older.state == OlderState::Loading {
            return;
        }

        let (sender, receiver) = channel();

        self.updates.older.receiver = Some(receiver);
        self.updates.older.state = OlderState::Loading;
        std::thread::spawn(move || _ = sender.send(github_get(RELEASES).and_then(|json| parse_releases(&json, Package::here()))));
    }

    /// Once per frame, from `poll_updates`: the list, when it came.
    pub(super) fn poll_downgrade(&mut self) {
        let Some(answer) = self.updates.older.receiver.as_ref().and_then(|receiver| receiver.try_recv().ok()) else { return };
        let current = env!("CARGO_PKG_VERSION");

        self.updates.older.receiver = None;

        self.updates.older.state = match answer {
            Ok(releases) => {
                self.updates.older.current = releases.iter().find(|release| release.version == current).cloned();
                OlderState::Listed(older_choices(&releases, current))
            }
            Err(why) => OlderState::Failed(why),
        };
    }

    fn older_release(&self, version: &str) -> Option<Release> {
        match &self.updates.older.state {
            OlderState::Listed(list) => list.iter().find(|release| release.version == version).cloned(),
            _ => None,
        }
    }

    /// A version picked in the list: the warning first, when the app is going to close.
    pub(crate) fn downgrade_pick(&mut self, version: &str) {
        if self.older_release(version).is_some_and(|release| installs_in_place(&release)) {
            self.updates.older.confirming = Some(version.into());
        } else {
            let said = self.downgrade_start(version);

            self.toast(said.unwrap_or_else(|why| why));
        }
    }

    /// Goes back to `version`: the copy of the data, the installers downloaded and checked, then the Atualizar's way
    /// (`poll_updates_at`). Where the app can't install itself, the release's page opens.
    pub(crate) fn downgrade_start(&mut self, version: &str) -> Result<String, String> {
        let release = self.older_release(version).ok_or_else(|| format!("a versão {version} não está na lista; peça a lista de novo"))?;
        let current = env!("CARGO_PKG_VERSION");

        self.updates.older.confirming = None;

        if !installs_in_place(&release) {
            crate::app::browser::open_external(&release.page);

            return Ok(format!("Neste sistema a versão {version} se instala pela página da release, que foi aberta."));
        }

        if matches!(self.updates.state, UpdateState::Checking | UpdateState::Downloading(_) | UpdateState::Started(_)) {
            return Err("há uma verificação ou atualização em andamento; espere ela terminar".into());
        }

        let data = crate::file::data_dir().ok_or("não sei onde ficam os dados do app")?;
        let copy = backup_target(&data, current);

        // the MSI that puts this version back if the older one fails to install
        let fallback = if cfg!(windows) {
            let mine = self.updates.older.current.clone().filter(|release| release.installer.is_some());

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

        Ok(format!(
            "Cópia dos dados em {}. Baixando e conferindo a versão {version}; depois o app salva o trabalho, para os agentes, fecha e reabre nela.",
            copy.display()
        ))
    }

    /// The `downgrade` action of the MCP: without `version`, the list (asked again to GitHub); with it, going back, which
    /// closes and reopens the app: without `confirmed` it only says so.
    pub(crate) fn act_downgrade(&mut self, version: Option<&str>, confirmed: bool) -> Result<String, String> {
        let Some(version) = version.filter(|version| !version.is_empty()) else {
            let said = match &self.updates.older.state {
                OlderState::Listed(list) if list.is_empty() => "Nenhuma versão anterior publicada com o pacote deste sistema.".to_string(),
                OlderState::Listed(list) => {
                    let versions: Vec<&str> = list.iter().map(|release| release.version.as_str()).collect();

                    format!(
                        "Versão {}; dá para voltar para (mais novas primeiro): {}. Chame `downgrade` com `version`.",
                        env!("CARGO_PKG_VERSION"),
                        versions.join(", ")
                    )
                }
                OlderState::Loading => return Ok("Buscando as versões no GitHub; pergunte de novo em instantes.".into()),
                OlderState::Failed(why) => format!("A lista não veio: {why}."),
                OlderState::Idle => String::new(),
            };

            if matches!(self.updates.older.state, OlderState::Idle | OlderState::Failed(_)) {
                self.downgrade_list();

                return Ok(format!("{said} A lista foi pedida ao GitHub; pergunte de novo em instantes.").trim().to_string());
            }

            return Ok(said);
        };

        let release = self.older_release(version).ok_or_else(|| format!("a versão {version} não está na lista; chame `downgrade` sem version para vê-la"))?;

        if installs_in_place(&release) && !confirmed {
            return Ok(format!(
                "{} Nada foi feito ainda: avise a pessoa e, com o aval dela, chame `downgrade` de novo com version e confirmed true.",
                downgrade_warning(version)
            ));
        }

        self.downgrade_start(version)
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
    fn the_list_has_the_published_older_versions_with_a_package_for_this_system() {
        let asset = |version: &str, name: &str| {
            format!(
                r#"{{"name":"{name}","browser_download_url":"https://github.com/edsuuu/magoagent/releases/download/v{version}/{name}","digest":"sha256:00","size":3145728}}"#
            )
        };

        let entry = |version: &str, extra: &str, assets: &[String]| format!(r#"{{"tag_name":"v{version}"{extra},"assets":[{}]}}"#, assets.join(","));

        let answer = format!(
            "[{}]",
            [
                entry("0.0.44", r#","draft":true"#, &[asset("0.0.44", "MagoAgent-0.0.44-macos-arm64.zip")]),
                entry("0.0.43", "", &[asset("0.0.43", "MagoAgent-0.0.43-macos-arm64.zip"), asset("0.0.43", "MagoAgent-0.0.43.msi")]),
                entry("0.0.42", "", &[asset("0.0.42", "MagoAgent-0.0.42-macos-arm64.zip"), asset("0.0.42", "MagoAgent-0.0.42.msi")]),
                entry("0.0.41", r#","prerelease":true"#, &[asset("0.0.41", "MagoAgent-0.0.41.msi")]),
                entry("0.0.40", "", &[asset("0.0.40", "MagoAgent-0.0.40.msi")]),
            ]
            .join(",")
        );

        let mac = parse_releases(&answer, Package::MacZip).unwrap();

        assert_eq!(versions(&mac), ["0.0.43", "0.0.42", "0.0.40"], "no drafts nor pre-releases");
        assert_eq!(mac[1].size, Some(3_145_728));
        assert_eq!(size_hint(&mac[1]), "Pacote de 3 MB");
        assert_eq!(versions(&older_choices(&mac, "0.0.43")), ["0.0.42"], "the 0.0.40 has no zip for a Mac");
        let windows = parse_releases(&answer, Package::Msi).unwrap();

        assert_eq!(versions(&older_choices(&windows, "0.0.43")), ["0.0.42", "0.0.40"]);
        assert_eq!(older_choices(&windows, "0.0.43")[0].digest.as_deref(), Some("sha256:00"));
        assert!(parse_releases(&answer, Package::Deb).unwrap().iter().all(|release| release.installer.is_none()), "no .deb in these");
        assert!(parse_releases(r#"{"message":"rate limit"}"#, Package::Msi).unwrap_err().contains("rate limit"));
        assert!(parse_releases("<html>", Package::Msi).is_err());
    }

    #[test]
    fn only_older_versions_with_an_installer_newest_first_and_five_at_most() {
        let all: Vec<Release> =
            ["0.0.30", "0.0.44", "0.0.36", "0.0.43", "0.0.39", "0.0.37", "0.0.42", "0.0.38", "0.0.28"].iter().map(|version| release(version, true)).collect();

        assert_eq!(versions(&older_choices(&all, "0.0.43")), ["0.0.42", "0.0.39", "0.0.38", "0.0.37", "0.0.36"], "not the current, not a newer one");
        assert_eq!(versions(&older_choices(&all, "0.0.31")), ["0.0.30"], "not one older than 0.0.29, which forgets the skipped version");
        let bare = [release("0.0.42", false), release("0.0.41", true)];

        assert_eq!(versions(&older_choices(&bare, "0.0.43")), ["0.0.41"], "a release with no package for this system is left out");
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

        // the version left, skipped: what `downgrade_start` keeps in the preferences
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
    fn going_back_needs_a_version_of_the_list_and_warns_before_the_app_closes() {
        let mut app = DrawingApp::default();

        assert!(app.act_downgrade(Some("0.0.1"), true).is_err(), "no list yet");
        app.updates.older.state = OlderState::Listed(vec![release("0.0.30", true)]);
        assert!(app.act_downgrade(None, false).unwrap().contains("0.0.30"));
        assert!(app.downgrade_start("0.0.2").is_err(), "not in the list");
        let warning = downgrade_warning("0.0.30");

        assert!(warning.contains("reabre na versão 0.0.30") && warning.contains("-copia-") && warning.contains("fica pulada"), "{warning}");
    }
}
