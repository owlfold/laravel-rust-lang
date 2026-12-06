//! Against PHP Laravel's own Translator: tests/fixtures/laravel.json, made by dump.php from
//! tests/lang (which also wrote the export in tests/export).
#![cfg(feature = "build")]

use std::path::PathBuf;
use std::sync::LazyLock;

use owlfold_laravel_lang::build::Builder;
use owlfold_laravel_lang::{Entry, Translations, make_replacements};
use serde_json::{Map, Value};

static LANG: LazyLock<&'static Translations> = LazyLock::new(|| {
    Builder::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/export"))
        .fallback("en")
        .load()
        .expect("the export")
});

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/laravel.json")).expect("JSON")
}

fn pairs(replace: Option<&Value>) -> Vec<(String, String)> {
    replace
        .and_then(Value::as_object)
        .map_or_else(Vec::new, |m| {
            m.iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_owned()))
                .collect()
        })
}

fn borrowed(pairs: &[(String, String)]) -> Vec<(&str, &str)> {
    pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect()
}

/// What PHP's `Translator::get()` returns, from the Rust tables: a string, a list or a map, with
/// replacements in every line (as `getLine` applies them recursively).
fn get(locale: &str, key: &str, replace: &[(&str, &str)]) -> Value {
    fn tree(t: &Translations, locale: usize, entry: Entry, replace: &[(&str, &str)]) -> Value {
        match entry {
            Entry::Missing => Value::Null,
            Entry::Text(text) => Value::String(make_replacements(text, replace).into_owned()),
            Entry::List(ids) => Value::Array(
                ids.iter()
                    .map(|id| tree(t, locale, t.entry(locale, *id), replace))
                    .collect(),
            ),
            Entry::Map(children) => Value::Object(
                children
                    .iter()
                    .map(|(name, id)| {
                        (
                            (*name).to_owned(),
                            tree(t, locale, t.entry(locale, *id), replace),
                        )
                    })
                    .collect::<Map<_, _>>(),
            ),
        }
    }
    let t = *LANG;
    if t.json(locale, key).is_some() {
        return Value::String(t.trans(locale, key, replace).into_owned());
    }
    match t.get(locale, key) {
        Entry::Text(_) | Entry::Missing => {
            Value::String(t.trans(locale, key, replace).into_owned())
        }
        entry => {
            // The table of the locale that has the group, as PHP takes it from that locale.
            let own = t.locale_index(locale);
            let index = if t.entry(own, t.id(key).unwrap()) == entry {
                own
            } else {
                t.locale_index(t.fallback())
            };
            tree(t, index, entry, replace)
        }
    }
}

#[test]
fn lines_lists_and_groups_as_in_php() {
    let f = fixture();
    let mut failed = Vec::new();
    for case in f["lines"].as_array().unwrap() {
        let locale = case["locale"].as_str().unwrap();
        let key = case["key"].as_str().unwrap();
        if let Some(has) = case.get("has_for_locale") {
            let ours = LANG.has_for_locale(locale, key);
            if Some(ours) != has.as_bool() {
                failed.push(format!(
                    "has_for_locale({locale}, {key}): php {has}, rust {ours}"
                ));
            }
            continue;
        }
        let replace = pairs(case.get("replace"));
        let ours = get(locale, key, &borrowed(&replace));
        if ours != case["value"] {
            failed.push(format!(
                "__({key}, {replace:?}, {locale}): php {}, rust {ours}",
                case["value"]
            ));
        }
    }
    assert!(
        failed.is_empty(),
        "{} differences:\n{}",
        failed.len(),
        failed.join("\n")
    );
}

#[test]
fn choices_as_in_php() {
    let f = fixture();
    let mut failed = Vec::new();
    let cases = f["choices"].as_array().unwrap();
    for case in cases {
        let locale = case["locale"].as_str().unwrap();
        let key = case["key"].as_str().unwrap();
        let number = case["number"].as_i64().unwrap();
        let replace = pairs(case.get("replace"));
        let ours = LANG.choice(locale, key, number, &borrowed(&replace));
        if ours != case["value"].as_str().unwrap() {
            failed.push(format!(
                "trans_choice({key}, {number}, {locale}): php {}, rust {ours}",
                case["value"]
            ));
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {} differ:\n{}",
        failed.len(),
        cases.len(),
        failed.join("\n")
    );
}

/// The code generator's output, checked in and compiled here, gives the same answers.
mod generated {
    use super::*;

    static GENERATED: Translations = include!("generated/tables.rs");

    #[test]
    fn the_checked_in_code_is_what_the_generator_writes() {
        let code = Builder::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/export"))
            .fallback("en")
            .rust_code()
            .unwrap();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/generated/tables.rs");
        if std::env::var_os("OWLFOLD_LANG_BLESS").is_some() {
            std::fs::write(&path, &code).unwrap();
        }
        assert_eq!(
            code,
            std::fs::read_to_string(&path).unwrap(),
            "run with OWLFOLD_LANG_BLESS=1 to update"
        );
    }

    #[test]
    fn generated_tables_answer_like_loaded_ones() {
        for locale in ["en", "ru", "uk", "fr", "pl", "ar", "xx"] {
            for key in LANG.keys() {
                assert_eq!(
                    GENERATED.trans(locale, key, &[]),
                    LANG.trans(locale, key, &[]),
                    "{locale} {key}"
                );
            }
            assert_eq!(
                GENERATED.choice(locale, "messages.apples", 22, &[]),
                LANG.choice(locale, "messages.apples", 22, &[])
            );
            assert_eq!(
                GENERATED.trans(locale, "Save", &[]),
                LANG.trans(locale, "Save", &[])
            );
        }
    }
}
