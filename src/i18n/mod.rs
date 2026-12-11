//! The interface's texts: Project Fluent files (`locales/<language>/main.ftl`) built into the executable. pt-BR is the
//! default and the fallback: a key another language lacks shows in pt-BR. `t("ajustes-tema")` is the text in the current
//! language and `t_args` one with variables; a new text goes into every `.ftl` (src/tests/i18n.rs checks).

use fluent_bundle::{FluentArgs, FluentResource, concurrent::FluentBundle};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Each language's code and file, the fallback first.
pub(crate) const LOCALES: [(&str, &str); 2] = [("pt-BR", include_str!("../../locales/pt-BR/main.ftl")), ("en", include_str!("../../locales/en/main.ftl"))];

/// One language: Fluent's bundle (variables, plurals) and its texts without variables already written out, so `t`
/// is one lookup with nothing allocated.
pub(crate) struct Locale {
    bundle: FluentBundle<FluentResource>,
    pub(crate) plain: HashMap<&'static str, &'static str>,
}

/// The languages in the order of `LOCALES`, read once. A file with a syntax error keeps the messages that parse (the
/// test refuses the error).
pub(crate) static TEXTS: LazyLock<[Locale; 2]> = LazyLock::new(|| {
    LOCALES.map(|(code, source)| {
        let resource = FluentResource::try_new(source.to_string()).unwrap_or_else(|(resource, _)| resource);
        let mut bundle = FluentBundle::new_concurrent(vec![code.parse().expect("a language code")]);

        // egui would paint the Unicode marks Fluent puts around a variable
        bundle.set_use_isolating(false);
        let _ = bundle.add_resource(resource);

        let plain = message_keys(source)
            .filter_map(|key| {
                let mut errors = vec![];
                let text = bundle.format_pattern(bundle.get_message(key)?.value()?, None, &mut errors);

                // kept for as long as the app runs, once per text
                errors.is_empty().then(|| (key, &*String::leak(text.into_owned())))
            })
            .collect();

        Locale { bundle, plain }
    })
});

/// The keys of a `.ftl`'s messages: a message starts its line with a letter (terms with `-`, comments with `#`, and
/// what continues a value is indented).
pub(crate) fn message_keys(source: &str) -> impl Iterator<Item = &str> {
    source.lines().filter(|line| line.starts_with(|c: char| c.is_ascii_alphabetic())).filter_map(|line| line.split_once('=')).map(|(key, _)| key.trim_end())
}

/// The current language, an index in `LOCALES`. The tests run side by side, each with its own.
#[cfg(not(test))]
static LANGUAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
thread_local!(static LANGUAGE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

/// The interface's language from `Prefs.language` (0 Automático, 1 Português, 2 English), set as each frame starts.
// ponytail: Automático is pt-BR while texts are still in the code (a half-translated app otherwise); the system's
// language (sys-locale) once every text is in the .ftl files
pub(crate) fn set_language(choice: usize) {
    let index = usize::from(choice == 2);

    #[cfg(not(test))]
    LANGUAGE.store(index, std::sync::atomic::Ordering::Relaxed);

    #[cfg(test)]
    LANGUAGE.with(|language| language.set(index));
}

fn language() -> usize {
    #[cfg(not(test))]
    return LANGUAGE.load(std::sync::atomic::Ordering::Relaxed);

    #[cfg(test)]
    return LANGUAGE.with(std::cell::Cell::get);
}

/// The text of `key` in the current language (pt-BR when it lacks the key; the key itself when no language has it).
/// For texts without variables.
pub(crate) fn t(key: &'static str) -> &'static str {
    let texts = &*TEXTS;

    texts[language()].plain.get(key).or_else(|| texts[0].plain.get(key)).copied().unwrap_or(key)
}

/// The text of `key` with its variables (`{ $name }` in the file) filled in.
pub(crate) fn t_args(key: &str, args: &[(&str, &str)]) -> String {
    let mut values = FluentArgs::new();

    for (name, value) in args {
        values.set(*name, *value);
    }

    let text = [language(), 0].into_iter().find_map(|index| {
        let bundle = &TEXTS[index].bundle;

        Some(bundle.format_pattern(bundle.get_message(key)?.value()?, Some(&values), &mut vec![]).into_owned())
    });

    text.unwrap_or_else(|| key.to_string())
}
