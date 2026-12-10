//! The projects Alterações shows: the checkouts (`git worktree list`: the main one and the agents' own,
//! `.magoagent/worktrees/`, maestro/environments.rs) of the repositories of the canvas's trees, of the agents' folders
//! and of the recent and favorite folders. Picking one shows its changes alone, read by git on the panel's thread
//! whether or not a file tree on the canvas shows that folder; "Todos" is the trees' folders. A picked project can be
//! compared with a branch instead of its last commit: with where it left that branch, as a pull request is.

use super::{folder_name, key, merge_base};
use crate::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Worktree {
    pub(crate) path: PathBuf,
    /// Its branch, or the start of the commit it is on (detached).
    pub(crate) branch: String,
    /// The repository's own checkout (the first one git lists).
    pub(crate) main: bool,
}

impl Worktree {
    /// "pasta · ramo".
    pub(crate) fn label(&self) -> String {
        let name = folder_name(&self.path);

        if self.branch.is_empty() { name } else { format!("{name} · {}", self.branch) }
    }
}

/// `git worktree list --porcelain`: a record per worktree, apart by a blank line; a bare repository and a worktree whose
/// folder is gone (prunable) are left out. Git writes the paths with `/`, on Windows too: the system's own here.
pub(crate) fn parse_worktrees(out: &str) -> Vec<Worktree> {
    let mut list = Vec::new();
    let mut records = 0;
    let (mut path, mut branch, mut head, mut skip) = (None::<String>, String::new(), String::new(), false);

    let mut close = |path: &mut Option<String>, branch: &mut String, head: &mut String, skip: &mut bool| {
        if let Some(found) = path.take() {
            if !*skip {
                let branch = if branch.is_empty() { head.clone() } else { std::mem::take(branch) };

                list.push(Worktree { path: PathBuf::from(found.replace('/', std::path::MAIN_SEPARATOR_STR)), branch, main: records == 0 });
            }

            records += 1;
        }

        branch.clear();
        head.clear();
        *skip = false;
    };

    for line in out.lines() {
        if let Some(found) = line.strip_prefix("worktree ") {
            close(&mut path, &mut branch, &mut head, &mut skip);
            path = Some(found.to_string());
        } else if let Some(name) = line.strip_prefix("branch ") {
            branch = name.trim_start_matches("refs/heads/").to_string();
        } else if let Some(commit) = line.strip_prefix("HEAD ") {
            head = commit.chars().take(7).collect();
        } else if line == "bare" || line.starts_with("prunable") {
            skip = true;
        }
    }

    close(&mut path, &mut branch, &mut head, &mut skip);
    list
}

/// Every worktree of the repositories of `folders`, once each, in the order found.
pub(crate) fn read_worktrees(folders: &[PathBuf]) -> Vec<Worktree> {
    let mut list: Vec<Worktree> = Vec::new();

    for folder in folders {
        let Ok(out) = crate::editor::run_git(folder, &["worktree", "list", "--porcelain"]) else { continue };

        for worktree in parse_worktrees(&out) {
            if !list.iter().any(|known| key(&known.path) == key(&worktree.path)) {
                list.push(worktree);
            }
        }
    }

    list
}

/// The worktree `wanted` names, any case: its folder's name, its branch (with or without `mago/`), its label or its path.
pub(crate) fn find_worktree<'a>(list: &'a [Worktree], wanted: &str) -> Option<&'a Worktree> {
    let wanted = wanted.trim().to_lowercase();
    let wanted_path = key(std::path::Path::new(&wanted));

    let names = |w: &Worktree| {
        let branch = w.branch.to_lowercase();

        [folder_name(&w.path).to_lowercase(), branch.trim_start_matches("mago/").to_string(), branch, w.label().to_lowercase()]
    };

    list.iter().find(|w| key(&w.path).trim_end_matches('/') == wanted_path.trim_end_matches('/')).or_else(|| list.iter().find(|w| names(w).contains(&wanted)))
}

impl DrawingApp {
    /// The folders whose repositories' worktrees the picker lists: the trees', the agents', the recent and favorite
    /// ones and the picked worktree, once each.
    // ponytail: each folder is a `git worktree list` per read (on the panel's thread); with dozens of recent folders,
    // keep the answer by folder and ask again only for the trees' and the agents'.
    pub(crate) fn worktree_folders(&self) -> Vec<PathBuf> {
        let trees = self.change_groups().into_iter().map(|g| g.root);
        let agents = self.agent_rows().into_iter().map(|row| PathBuf::from(row.spec.cwd.trim()));
        let known = self.prefs.folders.choices().into_iter().map(|(folder, _)| PathBuf::from(folder.trim()));
        let mut folders: Vec<PathBuf> = Vec::new();

        for folder in trees.chain(agents).chain(known).chain(self.panes.changes.worktree.clone()) {
            if !folder.as_os_str().is_empty() && !folders.iter().any(|known| key(known) == key(&folder)) {
                folders.push(folder);
            }
        }

        folders
    }

    /// The picker over the list: "Todos" (the trees' folders) or a project, as "pasta · ramo".
    pub(super) fn worktree_switcher(&mut self, ui: &mut egui::Ui) {
        let list = self.panes.changes.worktrees.clone();
        let current = self.panes.changes.worktree.clone();

        if list.is_empty() && current.is_none() {
            return;
        }

        let shown = current
            .as_ref()
            .map_or("Todos".to_string(), |path| list.iter().find(|w| key(&w.path) == key(path)).map_or_else(|| folder_name(path), Worktree::label));

        let mut picked = None;
        let combo = egui::ComboBox::from_id_salt("changes_worktree").width(ui.available_width()).selected_text(format!("Projeto: {shown}")).truncate();

        combo.show_ui(ui, |ui| {
            if ui.selectable_label(current.is_none(), "Todos").on_hover_text("As alterações de todas as Árvores do canvas").clicked() {
                picked = Some(None);
            }

            for worktree in &list {
                let on = current.as_ref().is_some_and(|path| key(path) == key(&worktree.path));
                let text = if worktree.main { format!("{} (principal)", worktree.label()) } else { worktree.label() };

                if ui.selectable_label(on, text).on_hover_text(worktree.path.to_string_lossy()).clicked() {
                    picked = Some(Some(worktree.path.clone()));
                }
            }
        });

        if let Some(choice) = picked.filter(|_| super::live(ui)) {
            self.set_worktree(choice);
        }
    }

    /// Shows `path`'s changes (none: the trees'): read again at once, with nothing picked.
    pub(crate) fn set_worktree(&mut self, path: Option<PathBuf>) {
        let changes = &mut self.panes.changes;

        if changes.worktree.as_deref().map(key) == path.as_deref().map(key) {
            return;
        }

        (changes.worktree, changes.worktree_git, changes.read_at) = (path, None, None);
        (changes.selected, changes.diff, changes.review.picked) = (None, Vec::new(), None);
        // a branch is its project's
        (changes.base, changes.rev, changes.branches) = (None, None, Vec::new());
    }

    /// The picker under the project's: what its files are compared with, the last commit (what is not committed yet)
    /// or a branch (all the project has since it left that branch). Off on "Todos": a branch is one project's.
    pub(super) fn base_switcher(&mut self, ui: &mut egui::Ui) {
        let changes = &self.panes.changes;

        if changes.worktrees.is_empty() && changes.worktree.is_none() {
            return;
        }

        let (project, current, branches) = (changes.worktree.is_some(), changes.base.clone(), changes.branches.clone());
        let shown = current.clone().unwrap_or_else(|| "último commit".into());
        let mut picked = None;
        let combo = egui::ComboBox::from_id_salt("changes_base").width(ui.available_width()).selected_text(format!("Comparar com: {shown}")).truncate();

        ui.add_enabled_ui(project, |ui| {
            let shown = combo.show_ui(ui, |ui| {
                if ui.selectable_label(current.is_none(), "último commit").on_hover_text("Só o que ainda não foi commitado").clicked() {
                    picked = Some(String::new());
                }

                for branch in &branches {
                    let hint = format!("Tudo o que mudou desde que o projeto saiu de {branch}");

                    if ui.selectable_label(current.as_ref() == Some(branch), branch).on_hover_text(hint).clicked() {
                        picked = Some(branch.clone());
                    }
                }
            });

            shown.response.on_disabled_hover_text("Escolha um projeto para comparar com um ramo");
        });

        if let Some(branch) = picked.filter(|_| super::live(ui))
            && let Err(why) = self.set_base(&branch)
        {
            self.toast(why);
        }
    }

    /// Compares the picked project with the branch `wanted` (empty or HEAD: with its last commit): read again at once,
    /// with nothing picked. Refused without a project, or when the project has no such branch.
    pub(crate) fn set_base(&mut self, wanted: &str) -> Result<String, String> {
        let wanted = wanted.trim();
        let changes = &mut self.panes.changes;

        let rev = if matches!(wanted.to_lowercase().as_str(), "" | "head" | "nenhuma" | "nenhum") {
            None
        } else {
            let path = changes.worktree.as_ref().ok_or("Escolha um projeto (project) antes do ramo de comparação.")?;

            Some(merge_base(path, wanted).ok_or_else(|| format!("Não achei o ramo, a tag ou o commit {wanted} em {}.", folder_name(path)))?)
        };

        let base = rev.is_some().then(|| wanted.to_string());

        if changes.base != base {
            (changes.worktree_git, changes.read_at) = (None, None);
            (changes.selected, changes.diff, changes.review.picked) = (None, Vec::new(), None);
        }

        (changes.base, changes.rev) = (base, rev);

        Ok(match &changes.base {
            Some(base) => format!("Comparando com o ramo {base}."),
            None => "Comparando com o último commit.".into(),
        })
    }

    /// The MCP's list of the picked project's local branches, the one compared with marked.
    pub(crate) fn describe_branches(&mut self) -> Result<String, String> {
        let changes = &mut self.panes.changes;
        let path = changes.worktree.clone().ok_or("Escolha um projeto (project) para ver os ramos dele.")?;

        changes.branches = crate::app::filetree::branch::local_branches(&path)?;
        let mark = |on: bool| if on { "*" } else { " " };
        let mut out = format!("Ramos de {} ({}), comparando com o marcado:", folder_name(&path), changes.branches.len());

        out += &format!("\n{} HEAD (o último commit: só o que não foi commitado)", mark(changes.base.is_none()));

        for branch in &changes.branches {
            out += &format!("\n{} {branch}", mark(changes.base.as_ref() == Some(branch)));
        }

        Ok(out)
    }

    /// The MCP's pick: the worktree `wanted` names ("todos": the trees' folders), read now so the answer can say which.
    pub(crate) fn choose_worktree(&mut self, wanted: &str) -> Result<String, String> {
        if matches!(wanted.trim().to_lowercase().as_str(), "todos" | "todas" | "all" | "tudo") {
            self.set_worktree(None);

            return Ok("Alterações de todas as Árvores.".into());
        }

        // the ones the panel already read; else a folder given by its path (on the canvas or not), read alone; else
        // every folder's, read now
        let given = Some(PathBuf::from(wanted.trim())).filter(|folder| folder.is_absolute() && folder.is_dir());

        let list = match (find_worktree(&self.panes.changes.worktrees, wanted), given) {
            (Some(_), _) => self.panes.changes.worktrees.clone(),
            (None, Some(folder)) => read_worktrees(&[folder]),
            (None, None) => read_worktrees(&self.worktree_folders()),
        };

        let Some(found) = find_worktree(&list, wanted).cloned() else {
            let names: Vec<String> = list.iter().map(Worktree::label).collect();

            return Err(if names.is_empty() {
                "Nenhum projeto: as pastas das Árvores e dos agentes não estão num repositório git.".into()
            } else {
                format!("Nenhum projeto {wanted}. Há: {}.", names.join("; "))
            });
        };

        let known = &mut self.panes.changes.worktrees;

        if !known.iter().any(|worktree| key(&worktree.path) == key(&found.path)) {
            known.push(found.clone());
        }

        self.set_worktree(Some(found.path.clone()));
        Ok(format!("Projeto {} ({}).", found.label(), found.path.display()))
    }

    /// The MCP's list: each worktree with its folder, the picked one marked. The ones the panel read, when it did.
    pub(crate) fn describe_worktrees(&mut self) -> String {
        if self.panes.changes.worktrees.is_empty() {
            self.panes.changes.worktrees = read_worktrees(&self.worktree_folders());
        }

        let list = self.panes.changes.worktrees.clone();

        if list.is_empty() {
            return "Nenhum projeto: as pastas das Árvores e dos agentes não estão num repositório git.".into();
        }

        let current = self.panes.changes.worktree.as_deref().map(key);
        let mut out = format!("Projetos ({}):", list.len());

        out += &format!("\n{} Todos (as Árvores do canvas)", if current.is_none() { "*" } else { " " });

        for worktree in &list {
            let on = current.as_deref() == Some(key(&worktree.path).as_str());
            let main = if worktree.main { " (principal)" } else { "" };

            out += &format!("\n{} {}{main} — {}", if on { "*" } else { " " }, worktree.label(), worktree.path.display());
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worktree_list_has_the_main_checkout_first_and_leaves_bare_and_gone_ones_out() {
        let out = "worktree /repo\nHEAD 1234567890abcdef\nbranch refs/heads/main\n\n\
                   worktree /repo/.magoagent/worktrees/revisor-ab12cd\nHEAD abcdef1234567890\nbranch refs/heads/mago/revisor-ab12cd\n\n\
                   worktree /tmp/solto\nHEAD fedcba9876543210\ndetached\n\n\
                   worktree /tmp/sumiu\nHEAD 0000000000000000\nbranch refs/heads/velho\nprunable gitdir file points to non-existent location\n";

        let list = parse_worktrees(out);
        let sep = std::path::MAIN_SEPARATOR_STR;
        let path = |p: &str| PathBuf::from(p.replace('/', sep));

        assert_eq!(list.len(), 3, "{list:?}");
        assert_eq!(list[0], Worktree { path: path("/repo"), branch: "main".into(), main: true });
        assert_eq!(list[1].branch, "mago/revisor-ab12cd");
        assert!(!list[1].main);
        assert_eq!((list[2].branch.as_str(), list[2].label()), ("fedcba9", "solto · fedcba9".into()), "detached: the commit");
        // a bare repository's own record is not a checkout
        let bare = parse_worktrees("worktree /srv/repo.git\nbare\n\nworktree /srv/trabalho\nHEAD 1111111\nbranch refs/heads/main\n");

        assert_eq!(bare.len(), 1);
        assert!(!bare[0].main, "the first record was the bare one");
        // picked by name, branch (with or without mago/), path
        assert_eq!(find_worktree(&list, "Revisor-AB12CD").map(|w| w.branch.as_str()), Some("mago/revisor-ab12cd"));
        assert_eq!(find_worktree(&list, "mago/revisor-ab12cd").map(|w| w.main), Some(false));
        assert_eq!(find_worktree(&list, "main").map(|w| w.main), Some(true));
        assert_eq!(find_worktree(&list, &path("/tmp/solto").to_string_lossy()).map(|w| w.branch.as_str()), Some("fedcba9"));
        assert!(find_worktree(&list, "outro").is_none());
    }
}
