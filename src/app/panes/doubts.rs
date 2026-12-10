//! Dúvidas: first "Esperando você", a card per agent of any space that waits on the person (its name, its space, what
//! it asks and the buttons that answer it there, and Abrir); then a section per agent (its name, its space and its git
//! branch, folds), each of its questions a card that folds too: the question, the agent's recommendation apart
//! (information that folds, not a button), the answers it suggests as buttons and a box for the person's; then Enviar respondidas, Enviar todas and Descartar. On the canvas it is one of
//! the right panels; over the chat it opens on top of the conversation, the same panel.

use crate::app::chat::decide::CLICK_GUARD;
use crate::app::chat::list::Answer;
use crate::app::ui::agents::AgentRow;
use crate::prelude::*;
use std::sync::Arc;

/// An answer with more letters than this has its card's buttons one a line.
const LONG_ANSWER: usize = 40;

/// What the panel's buttons asked for: (agent, what).
enum DoubtAction {
    Send(String, bool),
    Discard(String),
}

/// An agent waiting on the person, as its card shows it.
pub(crate) struct Pending {
    pub(crate) id: String,
    pub(crate) name: String,
    /// Its space's name ("" none).
    pub(crate) space: String,
    pub(crate) line: String,
    /// The buttons that answer it there (label, the main one, the answer); none: only Abrir.
    pub(crate) answers: Vec<(String, bool, Answer)>,
    /// The ask just came: its buttons don't take clicks yet.
    pub(crate) guarded: bool,
}

/// `parts` (text, size, color) laid out to wrap at the width a folding header gives its text in `ui`: the header's own
/// text does not wrap.
fn header_text(ui: &egui::Ui, parts: &[(&str, f32, Color32)]) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();

    for (text, size, color) in parts {
        job.append(text, 0.0, egui::TextFormat::simple(FontId::proportional(*size), *color));
    }

    job.wrap.max_width = ui.available_width() - ui.spacing().indent;
    ui.ctx().fonts_mut(|fonts| fonts.layout_job(job))
}

impl Pending {
    /// Its answers as the MCP lists them: "Sim | Não".
    pub(crate) fn choices(&self) -> String {
        self.answers.iter().map(|(label, ..)| label.as_str()).collect::<Vec<_>>().join(" | ")
    }
}

impl DrawingApp {
    /// The badge of the panel's button: the doubts without an answer and the agents waiting on the person, in every space.
    pub(crate) fn pending_count(&self) -> usize {
        self.doubts.unanswered() + self.needing_you().len()
    }

    /// The name of the space agent `row` runs in ("" none).
    fn row_space_name(&self, row: &AgentRow) -> String {
        self.space_name(&self.row_space(row))
    }

    /// The agents of every space that wait on the person, each with what it asks and how to answer it from here:
    /// Permitir and Negar for a permission its hook holds (the newest thing it asks, over a menu still on its screen), else
    /// the answers of its ask or of the menu on its terminal's screen (`row_answers`). `time`: the panel's, drawing them
    /// (an ask's guard counts from it); none when they are only listed.
    pub(crate) fn pending(&self, time: Option<f64>) -> Vec<Pending> {
        let rows = self.agent_rows().into_iter().filter(|row| self.calls_you(row));

        rows.map(|row| {
            let held = self.hooks.pending.iter().find(|(event, _)| event.id == row.id).map(|(event, _)| event.what.clone());

            let (answers, guarded) = match held {
                Some(_) => (vec![("Permitir".into(), true, Answer::Allow(true)), ("Negar".into(), false, Answer::Allow(false))], false),
                None => self.row_answers(&row.id, time),
            };

            Pending {
                name: self.agent_label(&row.id),
                space: self.row_space_name(&row),
                line: held.or_else(|| self.waiting_line(&row.id)).unwrap_or_else(|| "Precisa de você".into()),
                id: row.id,
                answers,
                guarded,
            }
        })
        .collect()
    }

    /// An answer picked for agent `id`: to the hook that holds its permission, else as its row's (`answer_row`).
    pub(crate) fn answer_pending(&mut self, id: &str, answer: Answer) -> Result<String, String> {
        match answer {
            Answer::Allow(allow) if self.hooks.pending.iter().any(|(event, _)| event.id == id) => self.answer_permission(id, allow, ""),
            _ => {
                self.answer_row(id, answer);
                Ok(format!("{}: respondido.", self.agent_label(id)))
            }
        }
    }

    /// The MCP's `demands` with `choice`: one of the answers agent `id`'s card offers, by its text, else by its number
    /// (from 1). Says what was picked and for what, and the question that comes next when the ask has more.
    pub(crate) fn answer_choice(&mut self, id: &str, choice: &str) -> Result<String, String> {
        let name = self.agent_label(id);
        let pending = self.pending(None).into_iter().find(|agent| agent.id == id).ok_or_else(|| format!("{name} não espera por você."))?;
        let wanted = choice.trim().to_lowercase();
        let by_text = pending.answers.iter().find(|(label, ..)| label.to_lowercase() == wanted);
        let by_number = || wanted.parse::<usize>().ok().and_then(|number| pending.answers.get(number.checked_sub(1)?));

        let Some((label, _, answer)) = by_text.or_else(by_number) else {
            return Err(match pending.answers.is_empty() {
                true => format!("{name} não tem opções para escolher daqui: abra a conversa dele."),
                false => format!("{name} não tem a opção {choice}. Opções: {}.", pending.choices()),
            });
        };

        let held = self.hooks.pending.iter().any(|(event, _)| event.id == id);
        let said = self.answer_pending(id, *answer)?;

        // the hook's answer already says what was allowed or denied
        if held {
            return Ok(said);
        }

        // an ask with more questions shows the next one
        let next = matches!(answer, Answer::Pick(_)).then(|| self.waiting_line(id)).flatten();
        let next = next.map(|question| format!(" Falta responder: {question}")).unwrap_or_default();

        Ok(format!("{name}: {label} ({}).{next}", pending.line))
    }

    /// "Esperando você": a card per agent of `pending`, each button under its agent's id. The buttons take no click for
    /// `CLICK_GUARD` after the cards change (one came, left or asks something else: what is under the pointer moved) and
    /// after an answer (a second click would land on the card that took its place, or on the next menu of the same
    /// terminal); an ask's own guard holds its answers too. True when there is any card.
    fn pending_cards(&mut self, ui: &mut egui::Ui) -> bool {
        let (colors, dark) = (self.colors(), self.dark());
        let time = ui.input(|input| input.time);
        let pending = self.pending(Some(time));
        let shown: Vec<(String, String)> = pending.iter().map(|agent| (agent.id.clone(), agent.line.clone())).collect();
        let guard = egui::Id::unique("pending_cards_guard");

        let since = ui.data_mut(|data| {
            let state = data.get_temp_mut_or_insert_with(guard, || (Vec::new(), time));

            if state.0 != shown {
                *state = (shown, time);
            }

            state.1
        });

        let held_back = time - since < CLICK_GUARD;
        let mut action: Option<(String, Option<Answer>)> = None;

        if pending.is_empty() {
            return false;
        }

        ui.label(egui::RichText::new("Esperando você").size(12.0).strong().color(colors.muted));

        for agent in &pending {
            ui.push_id(&agent.id, |ui| {
                super::card(ui, dark, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let space = if agent.space.is_empty() { String::new() } else { format!("   espaço {}", agent.space) };

                    ui.label(header_text(ui, &[(&agent.name, 13.5, colors.text), (&space, 12.0, colors.code)]));
                    ui.add(egui::Label::new(egui::RichText::new(&agent.line).size(13.0).color(colors.text)).wrap());

                    let buttons = |ui: &mut egui::Ui| {
                        for (label, main, answer) in &agent.answers {
                            let text = egui::RichText::new(label).size(12.5);
                            let button = egui::Button::new(if *main { text.strong() } else { text });

                            if ui.add_enabled(!held_back && !agent.guarded, button).clicked() {
                                action = Some((agent.id.clone(), Some(*answer)));
                            }
                        }

                        let open = egui::Button::new(egui::RichText::new("Abrir").size(12.5));

                        if ui.add_enabled(!held_back, open).on_hover_text("Vai até o agente, no espaço dele").clicked() {
                            action = Some((agent.id.clone(), None));
                        }
                    };

                    // a long answer wraps inside its button: one a line, a wrapped row would leave a gap under it
                    if agent.answers.iter().any(|(label, ..)| label.chars().count() > LONG_ANSWER) {
                        ui.vertical(buttons);
                    } else {
                        ui.horizontal_wrapped(buttons);
                    }
                });
            });

            ui.add_space(6.0);
        }

        // the buttons take clicks once the guards are over
        if held_back || pending.iter().any(|agent| agent.guarded) {
            ui.ctx().request_repaint();
        }

        match action.filter(|_| super::live(ui)) {
            Some((id, Some(answer))) => {
                ui.data_mut(|data| data.get_temp_mut_or_insert_with(guard, || (Vec::<(String, String)>::new(), time)).1 = time);

                if let Err(why) = self.answer_pending(&id, answer) {
                    self.toast(why);
                }
            }
            Some((id, None)) => self.open_agent(&id),
            None => {}
        }

        true
    }

    /// The panel's body.
    pub(crate) fn doubts_pane(&mut self, ui: &mut egui::Ui) {
        let waiting = self.pending_cards(ui);
        let (colors, dark) = (self.colors(), self.dark());
        let agents = self.doubts.agents();

        if agents.is_empty() {
            if waiting {
                return;
            }

            ui.add(
                egui::Label::new(
                    egui::RichText::new(
                        "Nada esperando por você agora. Quando um agente de qualquer espaço fizer uma pergunta, pedir uma permissão ou deixar \
                         dúvidas, aparece aqui para responder sem trocar de espaço.",
                    )
                    .size(13.0)
                    .color(colors.muted),
                )
                .wrap(),
            );

            return;
        }

        if waiting {
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Dúvidas").size(12.0).strong().color(colors.muted));
        }

        let rows = self.agent_rows();
        let names: Vec<String> = agents.iter().map(|agent| self.agent_label(agent)).collect();
        let mut action = None;
        let mut changed = false;

        for (agent, name) in agents.iter().zip(&names) {
            let (answered, total) = (self.doubts.of(agent).filter(|doubt| doubt.answered()).count(), self.doubts.of(agent).count());
            let branch = self.doubts.branch(agent);
            let branch = if branch.is_empty() { String::new() } else { format!("   ramo {branch}") };
            // the space the agent runs in: its doubts are answered from any other
            let space = rows.iter().find(|row| &row.id == agent).map(|row| self.row_space_name(row)).filter(|space| !space.is_empty());
            let space = space.map(|space| format!("   espaço {space}")).unwrap_or_default();
            let count = format!("   {answered} de {total} respondidas");

            let title = header_text(ui, &[(name, 13.5, colors.text), (&space, 12.0, colors.code), (&branch, 12.0, colors.code), (&count, 12.0, colors.muted)]);

            egui::CollapsingHeader::new(title).id_salt(("doubts_agent", agent)).default_open(true).show(ui, |ui| {
                for doubt in self.doubts.list.iter_mut().filter(|doubt| &doubt.agent == agent) {
                    super::card(ui, dark, |ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        let (question, recommendation) = doubt.parts();
                        let answer = if doubt.answered() { format!("\n→ {}", doubt.answer.trim()) } else { String::new() };
                        let header = header_text(ui, &[(&question, 13.0, colors.text), (&answer, 12.0, colors.muted)]);

                        egui::CollapsingHeader::new(header).id_salt(("doubt", doubt.id)).default_open(!doubt.answered()).show(ui, |ui| {
                            // what the agent would pick: to read, so it folds and has no button look
                            if !recommendation.is_empty() {
                                let label = egui::RichText::new("Recomendação do agente").size(12.0).italics().color(colors.muted);

                                egui::CollapsingHeader::new(label).id_salt(("doubt_recommendation", doubt.id)).show(ui, |ui| {
                                    egui::Frame::new().fill(colors.surface_low).corner_radius(6).inner_margin(6).show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        let said = egui::RichText::new(&recommendation).size(12.5).italics().color(colors.muted);

                                        ui.add(egui::Label::new(said).wrap());
                                    });
                                });
                            }

                            if !doubt.options.is_empty() {
                                ui.label(egui::RichText::new("Escolha uma resposta").size(11.5).color(colors.muted));

                                ui.horizontal_wrapped(|ui| {
                                    for option in &doubt.options {
                                        let button = egui::Button::new(egui::RichText::new(option).size(12.5)).selected(doubt.answer.trim() == option);

                                        if ui.add(button).clicked() {
                                            doubt.answer = option.clone();
                                            changed = true;
                                        }
                                    }
                                });
                            }

                            let hint = if doubt.options.is_empty() { "Sua resposta…" } else { "Ou escreva a sua resposta…" };

                            let edit = egui::TextEdit::multiline(&mut doubt.answer)
                                .id(egui::Id::unique(("doubt_answer", doubt.id)))
                                .hint_text(hint)
                                .desired_rows(1)
                                .desired_width(f32::INFINITY);

                            changed |= ui.add(edit).changed();
                        });
                    });
                }

                ui.horizontal_wrapped(|ui| {
                    let send_answered = ui
                        .add_enabled(answered > 0, egui::Button::new(format!("Enviar respondidas ({answered})")))
                        .on_hover_text("Manda ao agente só as que têm resposta; as outras continuam aqui");

                    if send_answered.clicked() {
                        action = Some(DoubtAction::Send(agent.clone(), false));
                    }

                    if ui.button("Enviar todas").on_hover_text("Manda todas de uma vez; as sem resposta vão como decisão do agente").clicked() {
                        action = Some(DoubtAction::Send(agent.clone(), true));
                    }

                    if ui.button("Descartar").on_hover_text("Tira estas dúvidas da tela sem mandar nada").clicked() {
                        action = Some(DoubtAction::Discard(agent.clone()));
                    }
                });
            });

            ui.add_space(8.0);
        }

        if changed {
            self.doubts.changed_at = Some(ui.input(|input| input.time));
        }

        match action.filter(|_| super::live(ui)) {
            Some(DoubtAction::Send(agent, all)) => match self.doubts_send(&agent, all) {
                Ok(said) => self.toast(said),
                Err(why) => self.toast(why),
            },
            Some(DoubtAction::Discard(agent)) => self.doubts_discard(&agent),
            None => {}
        }
    }
}
