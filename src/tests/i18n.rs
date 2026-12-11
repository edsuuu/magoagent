//! The interface's languages (src/i18n, locales/): the files parse, every language has the same keys, every key the
//! code asks for exists, and a file whose texts moved to the `.ftl` keeps none in its code.

use super::*;
use crate::i18n::{LOCALES, TEXTS, message_keys};
use std::collections::BTreeSet;
use std::path::Path;

/// The files whose texts are all in the `.ftl` files. It grows with each part of the app that moves.
const MIGRATED: [&str; 1] = ["src/app/ui/settings/general.rs"];

#[test]
fn every_language_file_parses_and_has_the_same_keys() {
    let default: BTreeSet<&str> = message_keys(LOCALES[0].1).collect();

    for (code, source) in LOCALES {
        if let Err((_, errors)) = fluent_bundle::FluentResource::try_new(source.to_string()) {
            panic!("locales/{code}/main.ftl: {errors:?}");
        }

        let keys: Vec<&str> = message_keys(source).collect();
        let unique: BTreeSet<&str> = keys.iter().copied().collect();

        assert_eq!(keys.len(), unique.len(), "{code} repeats a key");
        assert_eq!(unique, default, "{code} against {}", LOCALES[0].0);
    }
}

#[test]
fn every_key_the_code_asks_for_is_in_the_files() {
    let asked = regex::Regex::new(r#"\b(t|t_args)\(\s*"([^"]+)""#).unwrap();
    let keys: BTreeSet<&str> = message_keys(LOCALES[0].1).collect();
    let mut files = vec![];

    spacing::sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let mut found = 0;

    for file in files {
        let code = fs::read_to_string(&file).unwrap();

        for call in asked.captures_iter(&code) {
            let key = &call[2];

            found += 1;
            assert!(keys.contains(key), "{}: no {key} in locales/pt-BR/main.ftl", file.display());

            for ((code, source), locale) in LOCALES.iter().zip(TEXTS.iter()) {
                assert!(message_keys(source).any(|known| known == key), "{}: no {key} in locales/{code}/main.ftl", file.display());

                // `t` hands out the text as written: one with a variable goes through `t_args`
                if &call[1] == "t" {
                    assert!(locale.plain.contains_key(key), "{}: {key} has a variable in {code}, use t_args", file.display());
                }
            }
        }
    }

    assert!(found > 20, "the search no longer finds the calls: {found}");
}

#[test]
fn a_migrated_file_keeps_no_text_of_its_own() {
    // ponytail: only a text with a non-ASCII character is caught ("Tema" passes, a symbol like "›" is refused), and
    // `split("//")` also cuts a line at a URL; walk the string literals with syn, as spacing.rs does, when the list is long
    let accented = regex::Regex::new(r#""[^"]*[^\x00-\x7F][^"]*""#).unwrap();

    for file in MIGRATED {
        let code = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();

        for (index, line) in code.lines().enumerate() {
            let line = line.split("//").next().unwrap_or_default();

            assert!(!accented.is_match(line), "{file}:{}: this text goes into locales/*/main.ftl: {line}", index + 1);
        }
    }
}

#[test]
fn the_text_follows_the_language_and_falls_back_to_the_default() {
    assert_eq!(t("ajustes-tema"), "Tema");
    set_language(2);
    assert_eq!(t("ajustes-tema"), "Theme");
    assert_eq!(t_args("ajustes-iniciar-com", &[("system", "macOS")]), "Start with macOS", "no marks around the variable");
    set_language(1);
    assert_eq!(t_args("ajustes-iniciar-com", &[("system", "macOS")]), "Iniciar com o macOS");
    // Automático is pt-BR until the whole interface has moved
    set_language(2);
    set_language(0);
    assert_eq!(t("ajustes-tema"), "Tema");
    let missing = "sem-chave";

    assert_eq!((t(missing), t_args(missing, &[])), ("sem-chave", "sem-chave".to_string()));
}
