//! Dúvidas in SwiftUI (app/panes/doubts.rs): the agents' questions by agent, and what the panel's answers and buttons do
//! (`ui.panes.doubt`). What folds stays Swift's.

use crate::prelude::*;

#[derive(Serialize)]
pub(crate) struct DoubtAgent {
    id: String,
    name: String,
    /// The git branch it was on when it asked (empty: none known).
    branch: String,
    answered: usize,
    doubts: Vec<DoubtRow>,
}

#[derive(Serialize)]
struct DoubtRow {
    id: u64,
    /// The question and the agent's recommendation apart (`Doubt::parts`).
    question: String,
    recommendation: String,
    options: Vec<String>,
    answer: String,
}

impl DrawingApp {
    pub(super) fn doubts_model(&self) -> Vec<DoubtAgent> {
        self.doubts
            .agents()
            .into_iter()
            .map(|agent| {
                let doubts: Vec<DoubtRow> = self
                    .doubts
                    .of(&agent)
                    .map(|doubt| {
                        let (question, recommendation) = doubt.parts();

                        DoubtRow { id: doubt.id, question, recommendation, options: doubt.options.clone(), answer: doubt.answer.clone() }
                    })
                    .collect();

                DoubtAgent {
                    name: self.agent_label(&agent),
                    branch: self.doubts.branch(&agent).to_string(),
                    answered: self.doubts.of(&agent).filter(|doubt| doubt.answered()).count(),
                    doubts,
                    id: agent,
                }
            })
            .collect()
    }

    /// `answer` (a question's `id` and its `text`, written a second after the last key as egui's box does), `send` (an
    /// `agent`'s, `all` or only the answered) and `discard` (an `agent`'s, not sent).
    pub(super) fn native_doubt_act(&mut self, args: &Value) -> Result<(), String> {
        let agent = args["agent"].as_str().unwrap_or_default();

        match args["action"].as_str().unwrap_or_default() {
            "answer" => {
                let id = args["id"].as_u64();
                let doubt = self.doubts.list.iter_mut().find(|doubt| Some(doubt.id) == id).ok_or("Essa dúvida não está mais na tela.")?;

                doubt.answer = args["text"].as_str().unwrap_or_default().to_string();
                self.doubts.changed_at = Some(self.now);
            }
            "send" => {
                let said = self.doubts_send(agent, args["all"] == true)?;

                self.toast(said);
            }
            "discard" => self.doubts_discard(agent),
            other => return Err(format!("ação de Dúvidas desconhecida: {other}")),
        }

        Ok(())
    }
}
