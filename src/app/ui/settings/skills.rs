//! Ajustes › Skills: the style skill the flow's Padronização step reads (`~/.magoagent/Skills/estilo/SKILL.md` at
//! first) and the skills the app hands the Claude Code it starts (maestro/skills.rs), listed from their folder: each
//! one turned on or off and opened, and a new one made from the template.

use super::kit::*;
use crate::app::maestro::skills::{Skill, create, list, set_on, skills_path};
use crate::prelude::*;
use std::sync::{Arc, Mutex, MutexGuard};

/// The page's state, shared with the threads that read and change the folder (never on the frame).
#[derive(Default)]
struct Page {
    /// The skills of the folder, read each time the page opens and after each change; None while the first read runs.
    skills: Option<Vec<Skill>>,
    /// What a change has to tell the person, shown as a toast by the next frame.
    said: Option<String>,
    /// Why the last "Criar" failed, shown under the field (the toast is behind Ajustes in a small window).
    refused: Option<String>,
    /// A skill was made: the next frame empties the field. A refused name stays there to be fixed.
    made: bool,
    /// The count of changes started: only the last one's reading of the folder is kept.
    changes: u64,
}

type Listed = Arc<Mutex<Page>>;

/// What the person asked of the list this frame.
enum Ask {
    Turn(String, bool),
    Show(Skill),
    Create(String),
}

impl DrawingApp {
    pub(super) fn settings_skills(&mut self, ui: &mut egui::Ui, k: &K) {
        title(ui, k, "SKILL DE ESTILO");
        self.style_skill_row(ui, k);
        divider(ui, k);
        title(ui, k, "SKILLS DOS AGENTES DO APP");
        note(ui, k, "O Claude Code que o app inicia recebe estas skills de uma pasta só do app: o seu ~/.claude fica como está.");
        ui.add_space(3.25);
        let folder = skills_path();
        let page = listed(ui, folder.as_deref());
        let mut ask = None;

        let (skills, said, refused, made) = {
            let mut page = locked(&page);

            (page.skills.clone(), page.said.take(), page.refused.clone(), std::mem::take(&mut page.made))
        };

        if let Some(said) = said {
            self.toast(said);
        }

        match skills {
            None => note(ui, k, "Lendo a pasta…"),
            Some(skills) if skills.is_empty() => note(ui, k, "Nenhuma ainda: crie uma abaixo, ou ponha em skills/ uma pasta com um SKILL.md."),
            Some(skills) => {
                for skill in skills {
                    row(ui, k, &skill.name, &skill.description, |ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(38.0, 22.0), Sense::hover());
                        let mut on = skill.on;

                        if switch(ui, k, rect.min, &format!("Skill {}", skill.name), &mut on) {
                            ask = Some(Ask::Turn(skill.name.clone(), on));
                        }

                        if button(ui, k, "Abrir").clicked() {
                            ask = Some(Ask::Show(skill.clone()));
                        }
                    });
                }
            }
        }

        if let Some(folder) = folder {
            let id = egui::Id::unique("settings_skill_new");
            let mut name: String = ui.data(|data| data.get_temp(id)).filter(|_| !made).unwrap_or_default();
            let hint = refused.as_deref().unwrap_or("Feita de um modelo, já ligada. O nome leva só letras minúsculas, números e hífen.");

            row(ui, k, "Nova skill", hint, |ui| {
                let clicked = button(ui, k, "Criar").clicked();
                let typed = input(ui, k, id, "Nome da nova skill", &mut name, "nome-da-skill", 190.0, false);

                if clicked || (typed.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))) {
                    ask = Some(Ask::Create(name.trim().to_string()));
                }
            });

            ui.data_mut(|data| data.insert_temp(id, name));

            match ask {
                Some(Ask::Show(skill)) => {
                    if let Err(why) = self.show_in_tree(&skill.file(&folder).to_string_lossy()) {
                        self.toast(why);
                    }
                }
                // renamed here, not on the thread: an editor holding the file follows it before it can save it
                Some(Ask::Turn(name, on)) => {
                    match set_on(&folder, &name, on) {
                        Ok(()) => {
                            self.skill_turned(&folder, &name, on);

                            // the switch shows it from the next frame: a click before the folder is read again would
                            // ask for what is already so
                            for skill in locked(&page).skills.iter_mut().flatten().filter(|skill| skill.name == name) {
                                skill.on = on;
                            }
                        }
                        Err(why) => self.toast(why),
                    }

                    change(ui.ctx(), &page, &folder, false, |_| Ok(None));
                }
                Some(Ask::Create(name)) => {
                    change(ui.ctx(), &page, &folder, true, move |folder| create(folder, &name, "", true).map(|_| Some(format!("Skill {name} criada."))))
                }
                None => {}
            }

            let shown = folder.join("skills").display().to_string();

            if row(ui, k, "Pasta das skills", &shown, |ui| button(ui, k, "Abrir").clicked())
                && let Err(why) = crate::app::maestro::skills::open(&folder)
            {
                self.toast(why);
            }
        }
    }

    /// "Skill de estilo": the file the flow's Padronização step reads, and Abrir to show it in a file tree on the canvas.
    fn style_skill_row(&mut self, ui: &mut egui::Ui, k: &K) {
        let path = &mut self.prefs.style_skill;
        let hint = "O SKILL.md com o seu estilo de código: a etapa Padronização do fluxo da Luna manda o agente lê-lo e conferir o diff regra a regra.";
        let mut open = false;

        row(ui, k, "Skill de estilo", hint, |ui| {
            open = button(ui, k, "Abrir").clicked();
            input(ui, k, egui::Id::unique("settings_style_skill"), "Skill de estilo", path, "~/.magoagent/Skills/estilo/SKILL.md", 230.0, false);
        });

        if open && let Err(why) = self.show_in_tree(&self.prefs.style_skill.clone()) {
            self.toast(why);
        }
    }
}

fn locked(page: &Listed) -> MutexGuard<'_, Page> {
    page.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The page's state, with the skills of `folder` read again (on a thread) when the page has just opened.
fn listed(ui: &egui::Ui, folder: Option<&std::path::Path>) -> Listed {
    let (id, seen) = (egui::Id::unique("settings_skills_listed"), egui::Id::unique("settings_skills_seen"));
    let pass = ui.ctx().cumulative_pass_nr();
    let before = ui.ctx().data_mut(|data| std::mem::replace(data.get_temp_mut_or(seen, 0u64), pass));
    let page: Listed = ui.ctx().data_mut(|data| data.get_temp_mut_or_default::<Listed>(id).clone());

    // drawn the pass before: still open; a gap: it opened now, and the folder is read again
    if before == 0 || pass - before > 1 {
        let changes = locked(&page).changes;

        *locked(&page) = Page { changes, ..Default::default() };

        match folder {
            Some(folder) => change(ui.ctx(), &page, folder, false, |_| Ok(None)),
            None => locked(&page).skills = Some(Vec::new()),
        }
    }

    page
}

/// Runs `change` on the folder in a thread, then reads the skills again; what it says (or why it failed) is the
/// page's next toast. `making` is "Criar": its refusal also stays on the page, and its success empties the field.
fn change(
    ctx: &Context,
    page: &Listed,
    folder: &std::path::Path,
    making: bool,
    change: impl FnOnce(&std::path::Path) -> Result<Option<String>, String> + Send + 'static,
) {
    let (page, folder, ctx) = (page.clone(), folder.to_path_buf(), ctx.clone());

    let turn = {
        let mut page = locked(&page);

        page.changes += 1;
        page.changes
    };

    std::thread::spawn(move || {
        let done = change(&folder);
        let skills = list(&folder);
        let mut page = locked(&page);

        // a change started after this one reads the folder later: its list is the one to keep
        if page.changes == turn {
            page.skills = Some(skills);
        }

        if making {
            (page.refused, page.made) = (done.clone().err(), done.is_ok());
        }

        page.said = done.unwrap_or_else(Some).or(page.said.take());
        drop(page);
        ctx.request_repaint();
    });
}
