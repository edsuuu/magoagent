//! The editor pane of a file tree node, as the reference app's: opening a file grows the node to the
//! right by a 600 wide pane (a 1 wide seam between), with a strip of tabs over the text. Saving, pictures
//! and PDFs are in filetree/editor.rs, the code as the IDE draws it in filetree/code.rs, the tabs in
//! filetree/tabs.rs, the lists of a declaration's usages and history in filetree/vision.rs and "Localizar
//! nos Arquivos" in filetree/find.rs; the strip's buttons and the seam are drawn here. Nothing in it depends
//! on an IDE node.

use crate::app::filetree::code::{Click, Found, Project};
use crate::app::filetree::editor::{Body, BodyAct, body_ui, load};
use crate::app::filetree::find::{Ask, FindAct, FindFiles, Results, Texts, find_ui};
use crate::app::filetree::menu::{Lead, Row, menu_row};
use crate::app::filetree::problems::Problems;
use crate::app::filetree::tabs::{STRIP, tabs_ui};
use crate::app::filetree::ui::{Palette, area, cr, outline};
use crate::app::filetree::vision::{Commit, ListPopup, Picked, commit_diff, popup_ui};
use crate::app::filetree::*;
use crate::app::ui::menu_look::menu_frame;
use crate::prelude::*;
use std::path::Path;
mod draw;
pub(crate) use draw::*;

/// The pane's width when it opens, the seam, the tree's and the pane's narrowest and how narrow the
/// node gets when the pane closes (all in the node's own points).
pub(crate) const EDITOR_W: f32 = 600.0;
pub(crate) const SEAM: f32 = 1.0;
const TREE_MIN: f32 = 280.0;
const EDITOR_MIN: f32 = 240.0;
const CLOSE_MIN: f32 = 300.0;
/// The narrowest a node with the pane is resized to, and what a file opening in a narrower one widens it to.
pub(crate) const SPLIT_MIN: f32 = TREE_MIN + SEAM + EDITOR_MIN;

/// The tree's width in a node `node_w` wide: what was dragged, or all but the default pane, kept
/// between the narrowest the tree and the pane allow.
pub(crate) fn tree_width(spec: &FileTreeSpec, node_w: f32) -> f32 {
    let raw = spec.tree_width.unwrap_or(node_w - EDITOR_W - SEAM);

    raw.min((node_w - EDITOR_MIN - SEAM).max(TREE_MIN)).max(TREE_MIN)
}

/// The node's tree column and, with the editor shown, its pane (on screen, at zoom `z`). A frame that leaves the
/// pane under half its narrowest (a node saved or resized by a tool so, a docked or enlarged tree zoomed in) keeps the
/// tree alone: the pane would be a sliver with its buttons over the tree's.
pub(crate) fn parts(spec: &FileTreeSpec, frame: Rect, z: f32) -> (Rect, Option<Rect>) {
    if !spec.editor || frame.width() / z - TREE_MIN - SEAM < EDITOR_MIN / 2.0 {
        return (frame, None);
    }

    let tree = Rect::from_min_max(frame.min, Pos2::new(frame.left() + tree_width(spec, frame.width() / z) * z, frame.bottom()));
    let pane = Rect::from_min_max(Pos2::new(tree.right() + SEAM * z, frame.top()), frame.max);

    (tree, Some(pane))
}

/// A file the pane has a tab for, and what it shows of it.
pub(crate) struct PaneTab {
    pub(crate) path: PathBuf,
    pub(crate) body: Body,
}

impl PaneTab {
    pub(crate) fn dirty(&self) -> bool {
        matches!(&self.body, Body::Text(t) if t.dirty)
    }

    /// Writes its unsaved text. Back: whether a file was written (a text nobody changed is left as it is on disk).
    fn save(&mut self) -> Result<bool, String> {
        match &mut self.body {
            Body::Text(t) if t.dirty => t.save(&self.path).map(|()| true),
            _ => Ok(false),
        }
    }
}

/// One node's editor: the tabs the strip shows, the one forward, and the preview among them.
pub(crate) struct Editor {
    pub(crate) ctx: Context,
    pub(crate) tabs: Vec<PaneTab>,
    pub(crate) active: Option<PathBuf>,
    /// The tab a single click made, in italics: the next click replaces it, an edit or a double-click keeps it.
    pub(crate) preview: Option<PathBuf>,
    last_check: f64,
    /// "Quebrar Linhas" of the editor's settings.
    pub(crate) wrap: bool,
    /// What the code knows of the tree's root: parameter names, usages, declarations (filetree/code.rs).
    pub(crate) code: Project,
    /// The list a declaration's label opened: its usages or its history (filetree/vision.rs).
    pub(crate) popup: Option<ListPopup>,
    /// Where the last Ctrl+click's name is: its usages hang there once the search says it is the declaration.
    pressed: Pos2,
    /// "Localizar nos Arquivos" while it is open, and the root's text it searches (filetree/find.rs).
    pub(crate) find: Option<FindFiles>,
    pub(crate) texts: Texts,
    /// The problems of the open texts: the servers' and the local syntax check's (filetree/problems.rs).
    pub(crate) problems: Problems,
}

impl Editor {
    pub(crate) fn new(ctx: Context) -> Self {
        Editor {
            ctx: ctx.clone(),
            tabs: vec![],
            active: None,
            preview: None,
            last_check: 0.0,
            wrap: false,
            code: Project::default(),
            popup: None,
            pressed: Pos2::ZERO,
            find: None,
            texts: Texts::default(),
            problems: Problems::new(ctx.clone()),
        }
    }

    /// Shows what commit `hash` changed in `file` (`text`, as git wrote it), in a tab of its own, read only.
    pub(crate) fn open_diff(&mut self, file: &Path, hash: &str, text: String) {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        // the commit before the name: the tab keeps the file's icon
        let path = file.with_file_name(format!("{} {name}", &hash[..hash.len().min(7)]));

        if !self.tabs.iter().any(|t| t.path == path) {
            self.tabs.push(PaneTab { path: path.clone(), body: Body::Diff(text) });
        }

        self.active = Some(path);
    }

    /// The usages of the name declared at `line` and `col` of `path` (an open text): the popup is hung at `anchor`.
    fn list_usages(&mut self, name: &str, path: &Path, line: usize, col: usize, anchor: Pos2, ctx: &Context) {
        let Some(Body::Text(t)) = self.tabs.iter().find(|t| t.path == path).map(|t| &t.body) else { return };
        let decl = t.text.lines().nth(line).unwrap_or_default();

        self.popup = Some(ListPopup::usages(&self.code, name, (path, line, col), decl, t.lang.id, anchor, ctx));
    }

    /// Opens `path` and brings it forward. `pinned` (a double-click, Enter, "Abrir") keeps the tab and
    /// takes the keyboard; a click only shows it, and the next click takes its place.
    pub(crate) fn open(&mut self, path: PathBuf, pinned: bool) {
        let new = !self.tabs.iter().any(|t| t.path == path);

        if new
            && !pinned
            && let Some(old) = self.preview.clone()
        {
            let _ = self.close(&old);
        }

        if new {
            let body = load(&path, &self.ctx);

            self.tabs.push(PaneTab { path: path.clone(), body });

            if !pinned {
                self.preview = Some(path.clone());
            }
        } else if pinned && self.preview.as_ref() == Some(&path) {
            self.preview = None;
        }

        if pinned && let Some(Body::Text(t)) = self.tabs.iter_mut().find(|t| t.path == path).map(|t| &mut t.body) {
            t.focus = true;
        }

        self.active = Some(path);
    }

    /// Opens `path` for good with the caret at `line` and `col` (where a Ctrl+click's name is declared).
    pub(crate) fn goto(&mut self, path: PathBuf, line: usize, col: usize) {
        self.goto_as(path, line, col, true);
    }

    /// The same, `pinned` or as the preview tab a click shows (the next one replaces it).
    pub(crate) fn goto_as(&mut self, path: PathBuf, line: usize, col: usize, pinned: bool) {
        self.open(path.clone(), pinned);

        if let Some(Body::Text(t)) = self.tabs.iter_mut().find(|t| t.path == path).map(|t| &mut t.body) {
            t.jump = Some((line, col));
        }
    }

    /// A tab with what a search found, named by its question (one tab for each).
    pub(crate) fn open_results(&mut self, root: &Path, ask: Ask, hits: Vec<crate::editor::find::Hit>) {
        let results = Results { ask, hits, selected: 0 };
        let path = root.join(results.title());

        match self.tabs.iter_mut().find(|tab| tab.path == path) {
            Some(tab) => tab.body = Body::Results(Box::new(results)),
            None => self.tabs.push(PaneTab { path: path.clone(), body: Body::Results(Box::new(results)) }),
        }

        self.active = Some(path);
    }

    /// Writes a tab's unsaved text; the project reads the file's declarations again.
    fn save_tab(&mut self, path: &Path) -> Result<(), String> {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.path == path)
            && tab.save()?
        {
            self.code.saved(path);
            self.problems.saved(path);
        }

        Ok(())
    }

    /// Saves and closes a tab; Err when it stays (its text could not be written).
    pub(crate) fn close(&mut self, path: &Path) -> Result<(), String> {
        self.save_tab(path)?;
        self.tabs.retain(|t| t.path != path);

        if self.preview.as_deref() == Some(path) {
            self.preview = None;
        }

        if self.active.as_deref() == Some(path) {
            self.active = self.tabs.last().map(|t| t.path.clone());
        }

        Ok(())
    }

    /// Saves the tab forward (Ctrl+S: over a file that changed under it too).
    pub(crate) fn save(&mut self) -> Result<(), String> {
        let Some(active) = self.active.clone() else { return Ok(()) };

        // a compare tab saves the file it compares
        let file = self.tabs.iter().find_map(|t| match &t.body {
            Body::Compare(c) if t.path == active => Some(c.file.clone()),
            _ => None,
        });

        self.save_tab(file.as_deref().unwrap_or(&active))
    }

    /// Saves every tab with unsaved text (the app is closing, or the node is going).
    pub(crate) fn save_all(&mut self) {
        for path in self.tabs.iter().map(|t| t.path.clone()).collect::<Vec<_>>() {
            let _ = self.save_tab(&path);
        }
    }

    pub(crate) fn dirty(&self) -> bool {
        self.active.as_ref().is_some_and(|a| self.tabs.iter().any(|t| &t.path == a && t.dirty()))
    }

    /// Retargets tabs at `from` and every tab below it after a file or folder rename.
    pub(crate) fn rename_path(&mut self, from: &Path, to: &Path) {
        let retarget = |path: &Path| match path.strip_prefix(from) {
            // the renamed file itself: joining nothing would leave a separator after its name, and it could not be saved
            Ok(below) if below.as_os_str().is_empty() => to.to_path_buf(),
            Ok(below) => to.join(below),
            Err(_) => path.to_path_buf(),
        };

        for tab in &mut self.tabs {
            tab.path = retarget(&tab.path);

            if let Body::Compare(compare) = &mut tab.body {
                compare.file = retarget(&compare.file);
            }
        }

        self.active = self.active.as_deref().map(&retarget);
        self.preview = self.preview.as_deref().map(&retarget);
    }

    /// Drops tabs at `path` and below without saving files that have just been sent to the trash.
    pub(crate) fn discard_path(&mut self, path: &Path) {
        self.tabs.retain(|tab| !tab.path.starts_with(path));

        if self.active.as_deref().is_some_and(|active| active.starts_with(path)) {
            self.active = self.tabs.last().map(|tab| tab.path.clone());
        }

        if self.preview.as_deref().is_some_and(|preview| preview.starts_with(path)) {
            self.preview = None;
        }
    }
}

impl Drop for Editor {
    /// The node was removed: what was typed is saved.
    fn drop(&mut self) {
        self.save_all();
    }
}

/// Something a press on the pane asks of the node.
pub(crate) enum PaneAct {
    Select(PathBuf),
    Close(PathBuf),
    Save,
    Hide,
    /// The tree's new width, in the node's own points.
    Seam(f32),
    Reveal(PathBuf),
    OpenDefault(PathBuf),
    Retry(PathBuf),
    Pin(PathBuf),
    CloseOthers(PathBuf),
    CloseAll,
    CopyPath(PathBuf),
    RevealInTree(PathBuf),
    Wrap,
    /// A Ctrl+click's declaration, a usage or a match picked: the file, the line and the column.
    Goto(PathBuf, usize, usize),
    /// A match of "Localizar nos Arquivos" opened as the preview tab (the next one replaces it).
    Look(PathBuf, usize, usize),
    /// "Abrir na janela de busca": the question and what it found, in a tab.
    Results(Ask, Vec<crate::editor::find::Hit>),
    /// The name a Ctrl+click found no declaration of.
    Missing(String),
    /// What a commit of a declaration's history changed in the file.
    Diff(PathBuf, Commit),
    /// Ctrl+Shift+F in the code, with the text selected.
    Find(String),
    /// "Comentar para o Maestro" on a selection.
    Comment(crate::app::chat::code_comment::NoteReq),
    /// Ctrl+D or a marker's "Mostrar Diff": the file against the last commit.
    Compare(PathBuf),
    /// The » of a compare tab: change `k` (from 0) of the file goes back to the HEAD's lines.
    Revert(PathBuf, usize),
    /// The text typed in a compare tab's right column: it becomes the file's text (its tab, unsaved).
    Typed(PathBuf, String),
    /// The author over a declaration was pressed: the annotation column of this file turns on, or off.
    Annotate(PathBuf),
    /// A double click on the strip while the node is enlarged: back to the canvas.
    Leave,
    /// One on the canvas: the node is picked, as a click on its title picks it.
    Focus,
    /// A double click there: the node goes to the full screen (enlarged: back to the canvas), as a double click on a title.
    Lift,
    /// The strip dragged on the canvas by this many screen points (true on the drag's first frame): the node moves.
    Drag(bool, Vec2),
}

impl DrawingApp {
    /// Shows or hides the editor pane of tree `id`: the node grows by the pane to its right, or shrinks back.
    pub(crate) fn ft_show_editor(&mut self, id: &str, show: bool) {
        let lifted = self.terminal_elevated.as_deref() == Some(id);
        let Some(element) = self.scene.elements.iter_mut().find(|e| e.id == id) else { return };
        let (Some(spec), ElementKind::Rectangle { width, .. }) = (element.filetree.as_mut(), &mut element.kind) else { return };

        if show && !spec.editor {
            spec.tree_width = Some(*width);
            *width += EDITOR_W + SEAM;
            spec.editor = true;
        } else if show && !lifted {
            // shown already, in a node too narrow to draw it (`parts`): what opens has to be seen. Docked or enlarged,
            // the width is the screen's
            *width = width.max(SPLIT_MIN);
        } else if !show && spec.editor {
            *width = tree_width(spec, *width).max(CLOSE_MIN);
            spec.editor = false;
        }
        // ponytail: no undo step for the node's width, as the IDE card's panel
    }

    /// "Localizar nos Arquivos" (Ctrl+Shift+F) over the root of tree `id`, with `query` typed in; its "Diretório" scope
    /// is the folder selected in the tree (or the selected file's), else the one shown. The pane shows, for the matches.
    pub(crate) fn ft_find_open(&mut self, id: &str, query: String) {
        let Some(spec) = self.ft_spec(id).cloned() else { return };

        self.ft_show_editor(id, true);
        let ctx = self.filetrees.ctx.clone().unwrap_or_default();
        let selected = self.filetrees.views.get(id).and_then(|v| v.selected.clone());

        let folder = match selected {
            Some(path) if path.is_dir() => path,
            Some(path) => path.parent().map_or_else(|| spec.shown(), Path::to_path_buf),
            None => spec.shown(),
        };

        let ed = self.ft_editor(id);

        ed.texts.refresh(&spec.root_path(), &ctx);
        ed.popup = None;

        // pressed again with the popup open: it keeps what was asked, takes the selected text and the keys
        match ed.find.as_mut() {
            Some(find) => {
                if !query.is_empty() {
                    find.query = query;
                }

                find.focus = true;
            }
            None => ed.find = Some(FindFiles::new(query, folder)),
        }
    }

    /// The editor of tree `id` (made now if it never opened), its code read against the tree's root: its project.
    pub(crate) fn ft_editor(&mut self, id: &str) -> &mut Editor {
        let ctx = self.filetrees.ctx.clone().unwrap_or_default();
        let root = self.ft_spec(id).map(FileTreeSpec::root_path).unwrap_or_default();
        let ed = self.filetrees.editors.entry(id.to_string()).or_insert_with(|| Editor::new(ctx.clone()));

        ed.code.open(root, &ctx);
        ed
    }

    /// Opens `path` in the pane of tree `id` (showing the pane first).
    pub(crate) fn ft_open(&mut self, id: &str, path: PathBuf, pinned: bool) {
        self.ft_show_editor(id, true);
        self.ft_editor(id).open(path, pinned);
    }

    pub(crate) fn ft_pane_apply(&mut self, id: &str, act: PaneAct) {
        match act {
            PaneAct::Select(path) => {
                if let Some(ed) = self.filetrees.editors.get_mut(id) {
                    ed.active = Some(path);
                }
            }
            PaneAct::Close(path) => {
                if let Some(ed) = self.filetrees.editors.get_mut(id)
                    && let Err(why) = ed.close(&path)
                {
                    self.toast(why);
                }
            }
            PaneAct::Save => {
                if let Some(Err(why)) = self.filetrees.editors.get_mut(id).map(Editor::save) {
                    self.toast(why);
                }
            }
            PaneAct::Comment(req) => {
                let root = self.scene.elements.iter().find(|e| e.id == id).and_then(|e| e.filetree.as_ref()).map(|f| f.root.clone()).unwrap_or_default();

                self.open_maestro_note(id, &root, true, req);
            }
            PaneAct::Revert(file, k) => {
                if let Err(why) = self.ft_revert_change(id, &file, k) {
                    self.toast(why);
                }
            }
            PaneAct::Typed(file, text) => self.ft_editor(id).type_into(&file, text),
            PaneAct::Hide => self.ft_show_editor(id, false),
            PaneAct::OpenDefault(path) => crate::app::browser::open_external(&path.to_string_lossy()),
            PaneAct::Retry(path) => {
                let ctx = self.filetrees.ctx.clone().unwrap_or_default();

                if let Some(tab) = self.filetrees.editors.get_mut(id).and_then(|ed| ed.tabs.iter_mut().find(|t| t.path == path)) {
                    tab.body = load(&path, &ctx);
                }
            }
            PaneAct::Pin(path) => {
                if let Some(ed) = self.filetrees.editors.get_mut(id).filter(|ed| ed.preview.as_ref() == Some(&path)) {
                    ed.preview = None;
                }
            }
            PaneAct::CloseOthers(path) => {
                let others: Vec<PathBuf> =
                    self.filetrees.editors.get(id).map(|ed| ed.tabs.iter().map(|t| t.path.clone()).filter(|p| *p != path).collect()).unwrap_or_default();

                for other in others {
                    self.ft_pane_apply(id, PaneAct::Close(other));
                }
            }
            PaneAct::CloseAll => {
                let all: Vec<PathBuf> = self.filetrees.editors.get(id).map(|ed| ed.tabs.iter().map(|t| t.path.clone()).collect()).unwrap_or_default();

                for path in all {
                    self.ft_pane_apply(id, PaneAct::Close(path));
                }
            }
            PaneAct::CopyPath(path) => {
                if let Some(ctx) = self.filetrees.ctx.clone() {
                    ctx.copy_text(path.display().to_string());
                }

                self.toast("Caminho copiado.");
            }
            PaneAct::RevealInTree(path) => self.ft_reveal(id, &path),
            PaneAct::Wrap => {
                if let Some(ed) = self.filetrees.editors.get_mut(id) {
                    ed.wrap = !ed.wrap;
                }
            }
            PaneAct::Goto(path, line, col) => {
                self.ft_show_editor(id, true);
                self.ft_editor(id).goto(path, line, col);
            }
            PaneAct::Look(path, line, col) => {
                self.ft_show_editor(id, true);
                self.ft_editor(id).goto_as(path, line, col, false);
            }
            PaneAct::Results(ask, hits) => {
                self.ft_show_editor(id, true);
                let root = self.ft_spec(id).map(FileTreeSpec::root_path).unwrap_or_default();

                self.ft_editor(id).open_results(&root, ask, hits);
            }
            PaneAct::Missing(word) => self.toast(format!("Declaração de '{word}' não encontrada")),
            PaneAct::Diff(file, commit) => match commit_diff(&file, &commit.hash) {
                Ok(text) => {
                    if let Some(ed) = self.filetrees.editors.get_mut(id) {
                        ed.open_diff(&file, &commit.hash, text);
                    }
                }
                Err(why) => self.toast(why),
            },
            PaneAct::Find(query) => self.ft_find_open(id, query),
            PaneAct::Compare(path) => {
                if let Err(why) = self.ft_show_diff(id, &path) {
                    self.toast(why);
                }
            }
            PaneAct::Annotate(path) => {
                self.ft_annotate(id, &path, None);
            }
            PaneAct::Leave => self.set_elevated(None),
            PaneAct::Focus => {
                if let Some(index) = self.scene.elements.iter().position(|e| e.id == id) {
                    (self.selected, self.card_focus, self.terminal_focus) = (vec![index], Some(id.to_string()), None);
                }
            }
            // the canvas may have put an enlarged node back this very frame (a double click on its title): not up again
            PaneAct::Lift => {
                if let Some(index) = self.scene.elements.iter().position(|e| e.id == id).filter(|_| !self.elevate_animating()) {
                    self.toggle_lift(index);
                }
            }
            PaneAct::Drag(started, delta) => {
                let Some(index) = self.scene.elements.iter().position(|e| e.id == id) else { return };

                if started {
                    self.snapshot();
                    (self.selected, self.card_focus, self.terminal_focus) = (vec![index], Some(id.to_string()), None);
                }

                let zoom = self.terminal_frame(&self.scene.elements[index]).1;

                self.scene.elements[index].move_by(delta / zoom);
                self.dirty = true;
            }
            PaneAct::Seam(width) => {
                if let Some(spec) = self.ft_spec_mut(id) {
                    spec.tree_width = Some(width);
                }
            }
            PaneAct::Reveal(path) => {
                let dir = path.parent().map(Path::to_path_buf).unwrap_or(path);

                crate::app::browser::open_external(&dir.to_string_lossy());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_and_discard_update_open_tab_paths() {
        let mut editor = Editor::new(Context::default());
        let directory = PathBuf::from("/project/src");
        let old = directory.join("main.rs");
        let moved = directory.join("app.rs");

        editor.tabs.push(PaneTab { path: old.clone(), body: Body::Refused(String::new()) });
        editor.active = Some(old.clone());
        editor.preview = Some(old.clone());
        editor.rename_path(&old, &moved);
        assert_eq!(editor.tabs[0].path, moved);
        assert_eq!(editor.active, Some(moved.clone()));
        assert_eq!(editor.preview, Some(moved.clone()));
        editor.discard_path(&moved);
        assert!(editor.tabs.is_empty());
        assert_eq!(editor.active, None);
        assert_eq!(editor.preview, None);
    }
}
