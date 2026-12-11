//! Ajustes › Geral: Aparência and Início. The island, the canvas and the navigation have pages of their own.

use super::kit::*;
use crate::prelude::*;

impl DrawingApp {
    pub(super) fn settings_general(&mut self, ui: &mut egui::Ui, k: &K) {
        title(ui, k, t("ajustes-aparencia"));

        let now = match self.prefs.theme {
            Theme::System => 0,
            Theme::Light => 1,
            Theme::Dark => 2,
        };

        let (name, themes) = (t("ajustes-tema"), [t("ajustes-tema-sistema"), t("ajustes-tema-claro"), t("ajustes-tema-escuro")]);

        if let Some(i) = row(ui, k, name, t("ajustes-tema-dica"), |ui| choice(ui, k, name, &themes, now)) {
            self.prefs.theme = [Theme::System, Theme::Light, Theme::Dark][i];
        }

        // in the order of `Prefs.language`
        let (name, languages) = (t("ajustes-idioma"), [t("idioma-automatico"), t("idioma-portugues"), t("idioma-ingles")]);

        if let Some(i) = row(ui, k, name, t("ajustes-idioma-dica"), |ui| select(ui, k, name, &languages, self.prefs.language)) {
            self.prefs.language = i;
        }

        let now = FRAME_RATES.iter().position(|rate| *rate == self.prefs.frame_rate).unwrap_or(1);
        let rates = FRAME_RATES.map(|rate| rate.to_string());
        let rates: Vec<&str> = rates.iter().map(String::as_str).collect();

        let name = t("ajustes-quadros");

        if let Some(i) = row(ui, k, name, t("ajustes-quadros-dica"), |ui| choice(ui, k, name, &rates, now)) {
            self.prefs.frame_rate = FRAME_RATES[i];
        }

        title(ui, k, t("ajustes-inicio"));
        let now = usize::from(self.prefs.start_in_chat);
        let (name, places) = (t("ajustes-abrir-em"), [t("ajustes-abrir-em-canvas"), t("ajustes-abrir-em-chat")]);

        if let Some(i) = row(ui, k, name, "", |ui| choice(ui, k, name, &places, now)) {
            self.prefs.start_in_chat = i == 1;
        }

        let was_enabled = self.prefs.run_at_login;
        let system = [("system", crate::app::system::run_at_login::system_name())];
        let (label, hint) = (t_args("ajustes-iniciar-com", &system), t_args("ajustes-iniciar-com-dica", &system));

        toggle(ui, k, &label, &hint, &mut self.prefs.run_at_login);

        if self.prefs.run_at_login != was_enabled
            && let Err(error) = crate::app::system::run_at_login::set_run_at_login(self.prefs.run_at_login)
        {
            self.prefs.run_at_login = was_enabled;
            self.toast(error);
        }

        toggle(ui, k, t("ajustes-segundo-plano"), t("ajustes-segundo-plano-dica"), &mut self.prefs.close_to_background);

        if row(ui, k, t("ajustes-apresentacao"), t("ajustes-apresentacao-dica"), |ui| button(ui, k, t("ajustes-apresentacao-ver"))).clicked() {
            self.start_tour();
        }
    }
}
