//! `__()` and `trans_choice()` in MiniJinja templates.
#![cfg(all(feature = "build", feature = "minijinja"))]

use std::path::PathBuf;

use minijinja::{Environment, context};
use owlfold_laravel_lang::build::Builder;

fn environment() -> Environment<'static> {
    let lang = Builder::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/export"))
        .load()
        .unwrap();
    let mut environment = Environment::new();
    lang.register(&mut environment, "locale");
    environment
}

#[test]
fn lines_replacements_plurals_lists_and_groups() {
    let env = environment();
    let render = |source: &str, locale: &str| env.render_str(source, context! { locale }).unwrap();
    assert_eq!(
        render(r#"{{ __("messages.welcome", {"name": "ada"}) }}"#, "ru"),
        "Добро пожаловать, ada!"
    );
    assert_eq!(render(r#"{{ __("Save") }}"#, "uk"), "Зберегти");
    assert_eq!(render(r#"{{ __("no.such.key") }}"#, "en"), "no.such.key");
    assert_eq!(
        render(r#"{{ trans_choice("messages.apples", 22) }}"#, "pl"),
        "22 jabłka"
    );
    assert_eq!(
        render(
            r#"{% for item in __("messages.list") %}{{ item }};{% endfor %}"#,
            "ru"
        ),
        "Первый;Второй;"
    );
    assert_eq!(
        render(r#"{{ __("messages.nested").title }}"#, "ru"),
        "Вложенный заголовок"
    );
    // An empty list in the locale reads the fallback's.
    assert_eq!(render(r#"{{ __("messages.list") | length }}"#, "uk"), "3");
}

#[test]
fn without_a_locale_variable_the_fallback() {
    let env = environment();
    assert_eq!(
        env.render_str(r#"{{ __("messages.only_en") }}"#, ())
            .unwrap(),
        "English only"
    );
}
