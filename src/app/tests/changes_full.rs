//! Alterações over the whole canvas (panes/changes/full.rs): the title bar's button opens it there, the files beside the
//! diff, and Restaurar or Esc put it back in the panel; a project no tree shows compared with a branch, and the diff
//! validated to an agent, by the MCP's `changes_review` and `panel`.

use super::changes_pane::{chat, has_git, repo, until};
use super::filetree::{git, tree_on};
use super::panes::{SCREEN, find, pane_click, pane_frame, press_pane, settle};
use super::*;
use crate::app::filetree::diff::rev_text;
use crate::app::filetree::view::TreeGit;
use crate::app::panes::changes::{FILES_WIDTH, folder_name};
use crate::app::panes::{PANE_WIDTH, Pane};
use crate::editor::Status;
use egui::accesskit::Role;

#[test]
fn the_button_opens_the_review_over_the_canvas_and_restaurar_or_esc_put_it_back_in_the_panel() {
    if !has_git() {
        return;
    }

    let dir = repo("changes-full", &[("a.txt", "um\n")]);

    fs::write(dir.join("a.txt"), "um\ndois\n").unwrap();
    let (ctx, mut app) = (Context::default(), DrawingApp::default());
    let screen = Rect::from_min_size(Pos2::ZERO, SCREEN);

    settle(&mut app, &ctx);
    press_pane(&mut app, &ctx, 0);
    assert!(app.changes_is_full(), "the button opens it over the canvas");
    assert_eq!(app.pane_rect(screen).left(), app.sidebar_width(), "all that is beside the sidebar");
    let id = tree_on(&mut app, &dir);

    app.filetrees.views.get_mut(&id).unwrap().git = TreeGit::read(&dir);
    let file = dir.join("a.txt");
    let shown = until(&mut app, &ctx, |app| app.change_line_counts(&file).is_some());
    let row = find(&shown, Role::Button, "a.txt").expect("the file in the list");

    assert!(row.right() <= app.pane_rect(screen).left() + 12.0 + FILES_WIDTH + 1.0, "the files in their column: {row:?}");
    pane_click(&mut app, &ctx, row.center());
    let shown = pane_frame(&mut app, &ctx, vec![]);
    let diff = find(&shown, Role::Group, "Linhas do diff").expect("the diff");

    assert!(diff.left() > row.right() && diff.top() < row.bottom() + 60.0, "the diff beside the files, not under them: {diff:?} {row:?}");
    assert!(find(&shown, Role::Button, "Validar").is_some_and(|button| button.right() <= row.right() + 1.0), "the review under the files");
    // Restaurar: the panel on the right, kept
    pane_click(&mut app, &ctx, find(&shown, Role::Button, "Restaurar").expect("Restaurar").center());
    assert_eq!((app.changes_is_full(), app.prefs.changes_full, app.panes.open), (false, false, Some(Pane::Changes)));
    assert_eq!(app.pane_rect(screen).left(), SCREEN.x - PANE_WIDTH);
    let shown = pane_frame(&mut app, &ctx, vec![]);

    pane_click(&mut app, &ctx, find(&shown, Role::Button, "Tela cheia").expect("Tela cheia").center());
    assert!(app.changes_is_full() && app.prefs.changes_full);
    // Esc: to the panel first (the choice stays), then closed
    pane_frame(&mut app, &ctx, vec![key_press(Key::Escape)]);
    assert_eq!((app.changes_is_full(), app.prefs.changes_full, app.panes.open), (false, true, Some(Pane::Changes)));
    pane_frame(&mut app, &ctx, vec![key_press(Key::Escape)]);
    assert_eq!(app.panes.open, None);
    // over the canvas it has the keys: a terminal or a tree lets them go, and Delete takes nothing of the canvas
    (app.terminal_focus, app.card_focus) = (Some("t".into()), Some(id.clone()));
    press_pane(&mut app, &ctx, 0);
    assert!(app.changes_is_full(), "opened again, over the canvas again");
    assert_eq!((app.terminal_focus.clone(), app.card_focus.clone(), app.keyboard_taken(&ctx)), (None, None, true));
    let elements = app.scene.elements.len();

    app.selected = vec![0];
    pane_frame(&mut app, &ctx, vec![key_press(Key::Delete), key_press(Key::Backspace)]);
    assert_eq!((app.scene.elements.len(), app.selected.clone()), (elements, vec![0]));
    // Esc with a menu open closes the menu alone
    let shown = pane_frame(&mut app, &ctx, vec![]);
    let picker = shown.iter().find(|(_, text, _)| text.starts_with("Projeto: ")).map(|(.., rect)| *rect).expect("the project's picker");

    pane_click(&mut app, &ctx, picker.center());
    pane_frame(&mut app, &ctx, vec![]);
    assert!(egui::Popup::is_any_open(&ctx), "the picker's menu");
    pane_frame(&mut app, &ctx, vec![key_press(Key::Escape)]);
    pane_frame(&mut app, &ctx, vec![]);
    assert!(app.changes_is_full() && !egui::Popup::is_any_open(&ctx), "only the menu closed");
    let _ = fs::remove_dir_all(&dir);
}

/// A press and a release on `at`, in frames that draw what floats over the canvas and the panels.
fn floating_click(app: &mut DrawingApp, ctx: &Context, at: Pos2) {
    for events in [vec![], vec![egui::Event::PointerMoved(at), button(at, true)], vec![button(at, false)], vec![egui::Event::PointerGone]] {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), events, ..Default::default() };

        let mut output = ctx.run_ui(raw, |_| {
            app.floating_controls(ctx);
            app.panes_ui(ctx);
        });

        output.textures_delta.clear();
    }
}

#[test]
fn nothing_of_the_canvas_floats_over_the_review_that_covers_it() {
    let (ctx, mut app) = (Context::default(), DrawingApp::default());
    let id = tree_on(&mut app, &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs"));
    let bar = crate::app::ui::nodes::context_bar_id(app.scene.elements.iter().find(|element| element.id == id).unwrap());

    app.selected = vec![app.scene.elements.iter().position(|element| element.id == id).unwrap()];
    floating_click(&mut app, &ctx, Pos2::new(5.0, 400.0));
    // the selection's bar, whose last button is the bin
    let bin = ctx.memory(|memory| memory.area_rect(bar)).expect("the selection's bar").right_center() - Vec2::new(20.0, 0.0);

    let floating = |ctx: &Context| {
        ["footer", "history_pill"]
            .map(|name| ctx.memory(|memory| memory.areas().visible_last_frame(&egui::LayerId::new(egui::Order::Middle, egui::Id::unique(name)))))
    };

    assert_eq!(floating(&ctx), [true; 2], "the canvas's corners, uncovered");
    app.show_changes_full(true);
    assert!(app.changes_is_full());
    floating_click(&mut app, &ctx, bin);
    assert!(app.scene.elements.iter().any(|element| element.id == id), "a click where the bin was takes nothing");
    assert_eq!(floating(&ctx), [false; 2], "no zoom nor undo over the review");
    // back in the panel the bar is the canvas's again
    app.panes.changes.full = false;
    floating_click(&mut app, &ctx, bin);
    assert!(!app.scene.elements.iter().any(|element| element.id == id), "the bin, uncovered, takes the tree");
}

#[test]
fn a_project_no_tree_shows_is_compared_with_a_branch_and_validated_to_an_agent() {
    if !has_git() {
        return;
    }

    let dir = repo("changes-base", &[("a.txt", "um\n")]);
    let main = crate::app::filetree::branch::local_branches(&dir).unwrap().remove(0);

    git(&dir, &["checkout", "-qb", "feat"]);
    fs::write(dir.join("a.txt"), "um\ndois\n").unwrap();
    git(&dir, &["commit", "-qam", "second"]);
    fs::write(dir.join("b.txt"), "novo\n").unwrap();
    assert_eq!(rev_text(&dir.join("a.txt"), &main).as_deref(), Some("um\n"));
    assert_eq!(rev_text(&dir.join("a.txt"), "HEAD").as_deref(), Some("um\ndois\n"));
    // no tree on the canvas: the agent's folder is a project
    let mut app = DrawingApp { chats: vec![chat("rev", "Revisor", &dir)], ..Default::default() };
    let act = |app: &mut DrawingApp, args: Value| app.act("changes_review", &args);
    let name = folder_name(&dir);

    assert!(act(&mut app, json!({ "action": "projects" })).unwrap().contains(&format!("{name} · feat")));
    assert!(act(&mut app, json!({ "action": "list", "base": main })).unwrap_err().contains("Escolha um projeto"));
    let branches = act(&mut app, json!({ "action": "branches", "project": name })).unwrap();

    assert!(branches.contains("* HEAD") && branches.contains(&format!("\n  {main}")) && branches.contains("\n  feat"), "{branches}");
    let marks = |app: &mut DrawingApp| app.review_groups_now().remove(0).files.into_iter().map(|(path, mark)| (folder_name(&path), mark)).collect::<Vec<_>>();

    assert_eq!(marks(&mut app), [("b.txt".to_string(), Status::Untracked)], "against the last commit: only what is not committed");
    // against the branch it left: the committed file too, its diff from there
    let branches = act(&mut app, json!({ "action": "branches", "base": main })).unwrap();

    assert!(branches.starts_with(&format!("Comparando com o ramo {main}.")) && branches.contains(&format!("\n* {main}")), "{branches}");
    assert_eq!(marks(&mut app), [("a.txt".to_string(), Status::Modified), ("b.txt".to_string(), Status::Untracked)]);
    act(&mut app, json!({ "action": "comment", "path": "a.txt", "from": 2, "note": "por quê?" })).unwrap();
    assert_eq!(app.panes.changes.review.comments[0].excerpt, "+dois");
    assert!(act(&mut app, json!({ "action": "branches", "base": "nada" })).unwrap_err().contains("Não achei o ramo, a tag ou o commit nada"));
    assert!(act(&mut app, json!({ "action": "branches", "base": "--independent" })).unwrap_err().contains("Não achei"), "not an option of git's");
    assert_eq!(app.panes.changes.base.as_deref(), Some(main.as_str()), "a base refused changes nothing");
    // validated: refused with comments to send, then one message to the agent in the folder
    assert!(act(&mut app, json!({ "action": "validate" })).unwrap_err().contains("comentários"));
    act(&mut app, json!({ "action": "clear" })).unwrap();
    app.panes.changes.review.draft = "rascunho".into();
    assert_eq!(act(&mut app, json!({ "action": "validate" })).unwrap(), "Alterações validadas. Enviado a Revisor.");
    assert_eq!(app.panes.changes.review.draft, "rascunho", "a comment being written outlives the validation");
    let (to, message) = app.chat_outbox.last().cloned().unwrap();

    assert_eq!(to, "rev");
    assert!(message.ends_with(&format!("(ramo feat, contra {main}), 2 arquivos: validado, pode seguir.")), "{message}");
    assert_eq!(act(&mut app, json!({ "action": "list", "base": "HEAD" })).unwrap(), "A revisão não tem comentários.");
    assert_eq!((app.panes.changes.base.clone(), marks(&mut app).len()), (None, 1));
    // over the whole canvas or in the panel, by either tool
    assert_eq!(act(&mut app, json!({ "action": "fullscreen", "on": false })).unwrap(), "Alterações no painel lateral.");
    assert_eq!((app.panes.open, app.changes_is_full(), app.prefs.changes_full), (Some(Pane::Changes), false, false));
    assert_eq!(act(&mut app, json!({ "action": "fullscreen" })).unwrap(), "Alterações em tela cheia.", "no `on` toggles");
    assert!(app.changes_is_full() && app.prefs.changes_full);
    app.set_pane(None);
    assert_eq!(app.act("panel", &json!({ "fullscreen": false })).unwrap(), "Alterações no painel lateral.");
    assert_eq!((app.panes.open, app.changes_is_full()), (Some(Pane::Changes), false));
    assert_eq!(app.act("panel", &json!({ "name": "changes", "fullscreen": true })).unwrap(), "Alterações em tela cheia.");
    assert!(app.changes_is_full(), "open already, it stays open");
    // a project the panel already listed is picked without asking git for every folder again
    let listed = app.panes.changes.worktrees.clone();

    assert!(!listed.is_empty());
    act(&mut app, json!({ "action": "list", "project": "todos" })).unwrap();
    act(&mut app, json!({ "action": "list", "project": name })).unwrap();
    assert_eq!((app.panes.changes.worktrees.clone(), app.panes.changes.worktree.is_some()), (listed, true));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn going_to_the_canvas_or_to_a_tree_takes_the_review_off_the_whole_of_it() {
    let mut app = DrawingApp::default();
    let id = tree_on(&mut app, &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs"));
    let tree = app.scene.elements.iter().position(|element| element.id == id).unwrap();

    app.show_changes_full(true);
    app.show_canvas();
    // in the panel, and over the whole canvas again the next time it opens
    assert_eq!((app.changes_is_full(), app.prefs.changes_full, app.panes.open), (false, true, Some(Pane::Changes)));
    // from the chat, which was over it
    app.show_changes_full(true);
    app.show_chat();
    app.maestro_show("canvas");
    assert!(!app.chat_open && !app.changes_is_full());
    app.show_changes_full(true);
    app.show_tree(tree);
    assert!(!app.changes_is_full());
    assert_eq!(app.terminal_elevated, Some(id));
}
