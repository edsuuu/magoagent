//! Ditar: the microphone of the chat's box. What is said is written down by the app's own model (voice/local.rs,
//! the default) or by the call's ears (the VoiceStudio server, or the OpenAI API with its key, as Ajustes › Voz
//! has it) and lands in the box, not sent; nothing is spoken back. One microphone at a time: the call stops it.

use crate::prelude::*;
use crate::voice::{VoiceEvent, VoiceShared};
use std::sync::atomic::Ordering;

/// Dictation on: its microphone thread and where it stands.
pub(crate) struct Dictation {
    /// The chat whose card on the canvas it writes into; None, the box the chat screen and the mini chat share.
    pub(crate) card: Option<String>,
    /// Its box was drawn since the last tick: a card's dictation ends with the card out of sight.
    pub(crate) seen: std::cell::Cell<bool>,
    shared: VoiceShared,
    events: std::sync::mpsc::Receiver<VoiceEvent>,
    pub(crate) ready: bool,
    pub(crate) hearing: bool,
    pub(crate) status: String,
    /// What is being said, as it stands at the end of the box until the stretch ends (`dictated_live`).
    shown: String,
    /// The tick heard when it starts listening, kept while it plays.
    tone: Option<cpal::Stream>,
}

impl Drop for Dictation {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

impl Dictation {
    /// Under the box: only what went wrong (the box and the button show it starting and listening).
    pub(crate) fn line(&self) -> Option<String> {
        Some(self.status.clone()).filter(|status| !status.is_empty() && status != HEARING_DONE)
    }

    /// What the empty box says while dictating, as Claude Code's /voice: getting the microphone, listening,
    /// writing down what was said.
    pub(crate) fn hint(&self) -> String {
        match (self.ready, self.status.as_str(), self.hearing) {
            (_, HEARING_DONE, _) => "Transcrevendo…".into(),
            (false, "", _) => "Preparando o microfone…".into(),
            (_, status, _) if !status.is_empty() => status.into(),
            (_, _, true) => "Ouvindo…".into(),
            _ => "Ouvindo… pode falar".into(),
        }
    }

    /// Dictation as it starts, with no microphone behind it: for the tests of what shows it.
    #[cfg(all(test, target_os = "macos"))]
    pub(crate) fn idle() -> Self {
        let events = std::sync::mpsc::channel().1;

        Self {
            shared: VoiceShared::default(),
            events,
            ready: false,
            hearing: false,
            status: String::new(),
            shown: String::new(),
            tone: None,
            card: None,
            seen: std::cell::Cell::new(true),
        }
    }

    /// The level the microphone thread would have measured.
    #[cfg(all(test, target_os = "macos"))]
    pub(crate) fn set_level(&self, level: f32) {
        self.shared.level.store(level.to_bits(), Ordering::Relaxed);
    }

    /// The id of the box it writes into: only that box shows it on (chat/composer.rs).
    pub(crate) fn box_id(&self) -> egui::Id {
        self.card.as_deref().map_or_else(|| egui::Id::unique("chat_draft"), crate::app::chat::node_ui::card_box_id)
    }

    /// The microphone's level now, 0 to 1.
    pub(crate) fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Ordering::Relaxed)).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
impl Dictation {
    /// What the microphone hears, said by the test.
    pub(crate) fn fed(&mut self) -> std::sync::mpsc::Sender<VoiceEvent> {
        let (say, events) = std::sync::mpsc::channel();

        self.events = events;
        say
    }
}

/// The status the ears send while they write down a stretch just said (voice/microphone.rs).
const HEARING_DONE: &str = "Entendendo…";

/// What hears the dictation: the API's key (Some) when it is the one chosen, else VoiceStudio (None). The API chosen
/// without a key has nothing to hear with: the way to set one up comes instead.
pub(crate) fn dictation_engine(api_chosen: bool, key: Option<String>) -> Result<Option<String>, &'static str> {
    match (api_chosen, key) {
        (true, Some(key)) => Ok(Some(key)),
        (true, None) => Err("Para ditar, ponha a chave da OpenAI, escolha o VoiceStudio ou volte o motor do ditado para Neste computador em Ajustes › Voz."),
        (false, _) => Ok(None),
    }
}

/// What was heard at the end of the box, a space after what was there.
pub(crate) fn dictated_into(draft: &mut String, text: &str) {
    let text = text.trim();

    if text.is_empty() {
        return;
    }

    if !draft.is_empty() && !draft.ends_with([' ', '\n']) {
        draft.push(' ');
    }

    draft.push_str(text);
}

/// `text` in place of `shown`, the earlier reading of the same stretch at the end of the box (left alone when the
/// person wrote after it); `shown` becomes what was put there now.
pub(crate) fn dictated_live(draft: &mut String, shown: &mut String, text: &str) {
    if !shown.is_empty() && draft.ends_with(shown.as_str()) {
        draft.truncate(draft.len() - shown.len());
    }

    let before = draft.len();

    dictated_into(draft, text);
    *shown = draft[before..].to_string();
}

impl DrawingApp {
    /// Ditar / Parar de ditar, in the box of chat `card`'s card (None: the chat screen's and the mini chat's). The
    /// microphone of another box takes the dictation over.
    pub(crate) fn dictate_toggle(&mut self, card: Option<&str>) {
        if self.dictation.take().is_some_and(|on| on.card.as_deref() == card) {
            // off: a lower tick, as the call's mute
            self.dictation_tone = if cfg!(test) { None } else { crate::voice::chime(crate::voice::CALL_MUTE) };

            return;
        }

        if !super::DICTATION_ON {
            return;
        }

        if self.voice.on {
            self.voice_toggle();
        }

        // the app's own model unless Ajustes › Voz says the call's engine
        let local = self.prefs.dictation_local.then(|| crate::voice::local::Model::for_language(self.voice_language())).flatten();

        // Codex's voice has no dictation: with it chosen the API hears, as it does when chosen itself
        let openai = match dictation_engine(self.prefs.voice_openai || self.prefs.voice_codex, crate::voice::openai::key(&self.prefs)) {
            _ if local.is_some() => None,
            Ok(openai) => openai,
            Err(why) => return self.toast(why),
        };

        let setup = VoiceSetup {
            language: self.voice_language().into(),
            pause: self.prefs.voice_pause,
            studio: (local.is_none() && openai.is_none()).then(|| crate::voice::studio::StudioServer::from_prefs(&self.prefs)),
            openai,
            local,
            dictionary: self.prefs.dictionary.clone(),
            mic: self.prefs.voice_mic.clone(),
        };

        let shared = VoiceShared::default();
        // a test feeds what is heard itself (`Dictation::fed`): no microphone is opened
        let events = if cfg!(test) { std::sync::mpsc::channel().1 } else { crate::voice::start(shared.clone(), setup) };

        let (card, seen) = (card.map(str::to_string), std::cell::Cell::new(true));

        self.dictation = Some(Dictation { card, seen, shared, events, ready: false, hearing: false, status: String::new(), shown: String::new(), tone: None });
    }

    /// Every frame while dictating: what was heard goes into the box; an error ends it, said in a toast.
    pub(crate) fn dictation_tick(&mut self, ctx: &Context) {
        let Some(dictation) = self.dictation.as_mut() else { return };

        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        let (mut heard, mut failed) = (Vec::new(), None);

        for event in dictation.events.try_iter() {
            match event {
                VoiceEvent::Ready => {
                    (dictation.ready, dictation.status) = (true, String::new());
                    // listening now: a tick, as the call's unmute
                    dictation.tone = if cfg!(test) { None } else { crate::voice::chime(crate::voice::CALL_UNMUTE) };
                }
                VoiceEvent::Status(text) => dictation.status = text,
                VoiceEvent::Hearing(on) => dictation.hearing = on,
                VoiceEvent::Heard(text) => heard.push((text, true)),
                VoiceEvent::Partial(text) => heard.push((text, false)),
                VoiceEvent::Failed(why) => failed = Some(why),
                VoiceEvent::Interrupt => {}
            }
        }

        let mut shown = std::mem::take(&mut dictation.shown);
        let card = dictation.card.clone();
        // no microphone stays on with nothing on screen saying so
        let hidden = !dictation.seen.replace(false) && card.is_some();

        let mut write = |app: &mut Self| {
            for (text, done) in &heard {
                dictated_live(&mut app.chat_draft, &mut shown, text);

                if *done {
                    shown.clear();
                }
            }
        };

        match &card {
            // its chat was removed: nowhere left to write
            Some(id) if !self.is_chat(id) => return self.dictation = None,
            Some(id) => self.with_card_box(ctx, id, write),
            None => write(self),
        }

        if let Some(dictation) = self.dictation.as_mut() {
            dictation.shown = shown;
        }

        if let Some(why) = failed {
            self.dictation = None;
            self.toast(format!("Ditado parado: {why}"));
        }

        if hidden {
            self.dictate_toggle(card.as_deref());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{dictated_into, dictated_live, dictation_engine};

    #[test]
    fn dictating_without_an_engine_says_how_to_set_one_up_and_starts_nothing() {
        assert!(dictation_engine(true, None).unwrap_err().contains("VoiceStudio"));
        assert_eq!(dictation_engine(true, Some("sk-1".into())), Ok(Some("sk-1".into())));
        assert_eq!(dictation_engine(false, Some("sk-1".into())), Ok(None), "VoiceStudio chosen: the key isn't used");
    }

    #[test]
    fn what_is_being_said_is_rewritten_in_the_box_until_the_stretch_ends() {
        let (mut draft, mut shown) = ("Oi.".to_string(), String::new());

        dictated_live(&mut draft, &mut shown, "abre o");
        assert_eq!(draft, "Oi. abre o");
        dictated_live(&mut draft, &mut shown, "Abre o arquivo");
        assert_eq!(draft, "Oi. Abre o arquivo");
        // the stretch ended: the next one starts after it
        shown.clear();
        dictated_live(&mut draft, &mut shown, "e roda");
        assert_eq!(draft, "Oi. Abre o arquivo e roda");
        // written after it by hand: what is there stays, the new reading goes at the end
        draft.push('!');
        dictated_live(&mut draft, &mut shown, "e roda os testes");
        assert_eq!(draft, "Oi. Abre o arquivo e roda! e roda os testes");
    }

    #[test]
    fn what_is_dictated_goes_at_the_end_of_the_box() {
        let mut draft = String::new();

        dictated_into(&mut draft, " rode os testes ");
        assert_eq!(draft, "rode os testes");
        dictated_into(&mut draft, "e me diga");
        assert_eq!(draft, "rode os testes e me diga");
        dictated_into(&mut draft, "   ");
        draft.push('\n');
        dictated_into(&mut draft, "depois");
        assert_eq!(draft, "rode os testes e me diga\ndepois");
    }
}
