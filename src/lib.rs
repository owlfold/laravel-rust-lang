//! Laravel's translations for [Laravel Rust](https://laravel.com/rust/docs): the lines of
//! `lang/{locale}/*.php` and `lang/{locale}.json`, with `__()`, `trans_choice()` and `:replacements`
//! that give the same text as PHP Laravel.
//!
//! The translations are compiled into static tables when your application is built, so nothing is
//! parsed while it runs, and a lookup takes tens of nanoseconds:
//!
//! 1. `export/lang-export.php` (shipped with this crate) writes what PHP Laravel's translator
//!    loads — your files, package files and Laravel's own lines — as one JSON file per locale;
//! 2. your `build.rs` turns them into Rust with [`build::Builder`] (the `build` feature);
//! 3. [`include_translations!`] puts the tables into a `static`, and [`Translations`] answers
//!    lookups.
//!
//! ```ignore
//! // build.rs
//! fn main() {
//!     owlfold_laravel_lang::build::Builder::new("resources/lang-export")
//!         .fallback("en")
//!         .generate()
//!         .expect("translations");
//! }
//!
//! // src/i18n.rs
//! use owlfold_laravel_lang::Translations;
//!
//! pub static LANG: Translations = owlfold_laravel_lang::include_translations!();
//!
//! assert_eq!(LANG.trans("ru", "auth.failed", &[]), "Неверное имя пользователя или пароль.");
//! assert_eq!(LANG.choice("en", "messages.apples", 3, &[]), "3 apples");
//! ```
//!
//! What it does as Laravel does:
//!
//! - **Lookup order** (`Translator::get`): the JSON line of the locale; then the group line of the
//!   locale; then the group line of the fallback locale; then the key itself.
//! - **Plurals** (`trans_choice`, `MessageSelector`): `{n}` and `[from,to]` conditions, then the
//!   form by Laravel's plural rules for its locale codes (`en`, `pt_BR`, `uk`, `ar`, …), the rules
//!   of the locale the line really came from, and `:count` added unless given.
//! - **Replacements**: `:name`, `:Name`, `:NAME`, with `strtr()` semantics.
//! - **Lists and groups**: `__('validation.size')` is a group; [`Translations::get`] returns it
//!   as an [`Entry`], and the MiniJinja functions give a sequence or a map.
//!
//! Locales whose code differs from Laravel's plural rules (an app that uses `ua` for Ukrainian,
//! whose rules Laravel knows as `uk`) take a plural alias: [`build::Builder::plural_alias`].
//!
//! # Features
//!
//! | Feature | What it adds |
//! |---|---|
//! | `build` | [`build::Builder`]: code generation for `build.rs`, or loading an export at run time |
//! | `minijinja` | `__()` and `trans_choice()` for templates ([`Translations::register`]) |

use std::borrow::Cow;
use std::sync::OnceLock;

use rustc_hash::FxHashMap;

#[cfg(feature = "build")]
pub mod build;
pub mod plural;
pub mod replace;
#[cfg(feature = "minijinja")]
mod templates;

pub use replace::make_replacements;

/// One translation entry of a locale: a line, a list (`['a', 'b']`), a group
/// (`['key' => …]`, and every file), or nothing. Lists and groups refer to their children by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// No line, in the locale or the fallback locale.
    Missing,
    /// A line.
    Text(&'static str),
    /// A list, by the ids of its items.
    List(&'static [u32]),
    /// A group: (name, id) of each child, in the order of the PHP array.
    Map(&'static [(&'static str, u32)]),
}

impl Entry {
    fn is_empty(self) -> bool {
        match self {
            Entry::Missing => true,
            Entry::List(items) => items.is_empty(),
            Entry::Map(items) => items.is_empty(),
            Entry::Text(_) => false,
        }
    }
}

/// An application's translations, made by [`include_translations!`] or
/// [`build::Builder::load`].
pub struct Translations {
    locales: &'static [&'static str],
    fallback: usize,
    keys: &'static [&'static str],
    entries: &'static [&'static [Entry]],
    own: &'static [&'static [bool]],
    json: &'static [&'static [(&'static str, &'static str)]],
    plural_aliases: &'static [(&'static str, &'static str)],
    ids: OnceLock<FxHashMap<&'static str, u32>>,
    #[cfg(feature = "minijinja")]
    values: OnceLock<Box<[OnceLock<minijinja::Value>]>>,
}

impl std::fmt::Debug for Translations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Translations")
            .field("locales", &self.locales)
            .field("fallback", &self.fallback())
            .field("keys", &self.keys.len())
            .finish_non_exhaustive()
    }
}

/// The static tables `build.rs` generated: `static LANG: Translations = include_translations!();`
#[macro_export]
macro_rules! include_translations {
    () => {
        include!(concat!(env!("OUT_DIR"), "/owlfold_laravel_lang.rs"))
    };
}

impl Translations {
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub const fn __from_tables(
        locales: &'static [&'static str],
        fallback: usize,
        keys: &'static [&'static str],
        entries: &'static [&'static [Entry]],
        own: &'static [&'static [bool]],
        json: &'static [&'static [(&'static str, &'static str)]],
        plural_aliases: &'static [(&'static str, &'static str)],
    ) -> Self {
        Self {
            locales,
            fallback,
            keys,
            entries,
            own,
            json,
            plural_aliases,
            ids: OnceLock::new(),
            #[cfg(feature = "minijinja")]
            values: OnceLock::new(),
        }
    }

    /// The locales, in the order of the tables.
    pub fn locales(&self) -> &'static [&'static str] {
        self.locales
    }

    /// The fallback locale: `config('app.fallback_locale')`.
    pub fn fallback(&self) -> &'static str {
        self.locales[self.fallback]
    }

    /// Every key of every group, in every locale: `auth`, `auth.failed`, `validation.size.string`.
    pub fn keys(&self) -> &'static [&'static str] {
        self.keys
    }

    /// The table of a locale. An unknown locale reads the fallback locale, as Laravel finds no
    /// files for it and falls back.
    pub fn locale_index(&self, locale: &str) -> usize {
        self.locales
            .iter()
            .position(|l| *l == locale)
            .unwrap_or(self.fallback)
    }

    /// The id of a group key, shared by all locales.
    ///
    /// # Panics
    ///
    /// Never in practice: the generator refuses more than `u32::MAX` keys.
    pub fn id(&self, key: &str) -> Option<u32> {
        self.ids
            .get_or_init(|| {
                let mut ids =
                    FxHashMap::with_capacity_and_hasher(self.keys.len(), rustc_hash::FxBuildHasher);
                for (i, key) in self.keys.iter().enumerate() {
                    ids.insert(*key, u32::try_from(i).expect("fewer than 2^32 keys"));
                }
                ids
            })
            .get(key)
            .copied()
    }

    /// The entry with this id in the locale with this index (from [`locale_index`](Self::locale_index)).
    /// Where the locale has no entry, the fallback locale's is filled in.
    pub fn entry(&self, locale_index: usize, id: u32) -> Entry {
        self.entries[locale_index][id as usize]
    }

    /// The group entry of `key`: the locale's, else the fallback locale's (`Translator::getLine`
    /// for each locale in turn; an empty list or group counts as none).
    pub fn get(&self, locale: &str, key: &str) -> Entry {
        let Some(id) = self.id(key) else {
            return Entry::Missing;
        };
        let found = self.entry(self.locale_index(locale), id);
        if !found.is_empty() {
            return found;
        }
        match self.entry(self.fallback, id) {
            fallback if !fallback.is_empty() => fallback,
            _ => Entry::Missing,
        }
    }

    /// The line of `lang/{locale}.json` for this key, if the locale has one. JSON lines have no
    /// fallback locale in Laravel.
    pub fn json(&self, locale: &str, key: &str) -> Option<&'static str> {
        let index = self.locales.iter().position(|l| *l == locale)?;
        let lines = self.json[index];
        lines
            .binary_search_by(|(k, _)| (*k).cmp(key))
            .ok()
            .map(|i| lines[i].1)
    }

    /// `Translator::hasForLocale()`: whether the locale itself has the line, not through the
    /// fallback. A JSON line counts even when it is empty, as in `Translator::has()`.
    pub fn has_for_locale(&self, locale: &str, key: &str) -> bool {
        if self.json(locale, key).is_some() {
            return true;
        }
        let Some(locale) = self.locales.iter().position(|l| *l == locale) else {
            return false;
        };
        self.id(key)
            .is_some_and(|id| self.own[locale][id as usize] && !self.entry(locale, id).is_empty())
    }

    /// Laravel's `__($key, $replace, $locale)` for a line: the JSON line of the locale, else the
    /// group line (with the fallback locale), with replacements; the key itself when there is
    /// none, or when the key is a list or group (PHP would return an array; see
    /// [`get`](Self::get)).
    pub fn trans<'a>(&self, locale: &str, key: &'a str, replace: &[(&str, &str)]) -> Cow<'a, str> {
        match self.line(locale, key) {
            Some(line) => Cow::Owned(make_replacements(line, replace).into_owned()),
            None => make_replacements(key, replace),
        }
    }

    /// The text `Translator::get()` would start from, before replacements; `None` for the key.
    fn line(&self, locale: &str, key: &str) -> Option<&'static str> {
        if let Some(line) = self.json(locale, key) {
            // `$line ?: $key`: an empty JSON line is the key.
            return (!line.is_empty()).then_some(line);
        }
        match self.get(locale, key) {
            Entry::Text(text) => Some(text),
            _ => None,
        }
    }

    /// Laravel's `trans_choice($key, $number, $replace, $locale)`: the line of the locale that has
    /// it (`localeForChoice`), the form for `number` by that locale's plural rule, and `:count`
    /// added unless `replace` has it.
    pub fn choice(&self, locale: &str, key: &str, number: i64, replace: &[(&str, &str)]) -> String {
        let locale = if self.has_for_locale(locale, key) {
            locale
        } else {
            self.fallback()
        };
        let line = self.line(locale, key).unwrap_or(key);
        let chosen = plural::choose(line, number, self.plural_locale(locale));
        let count = number.to_string();
        let mut all: Vec<(&str, &str)> = replace.to_vec();
        if !replace.iter().any(|(k, _)| *k == "count") {
            all.push(("count", &count));
        }
        make_replacements(&chosen, &all).into_owned()
    }

    /// The locale whose plural rule applies to `locale`: its alias, or itself.
    pub fn plural_locale<'a>(&self, locale: &'a str) -> &'a str {
        self.plural_aliases
            .iter()
            .find(|(from, _)| *from == locale)
            .map_or(locale, |(_, to)| to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static T: Translations = Translations::__from_tables(
        &["en", "ua"],
        0,
        &["m", "m.apples", "m.empty", "m.hi", "m.list", "m.only_en"],
        &[
            &[
                Entry::Map(&[
                    ("apples", 1),
                    ("empty", 2),
                    ("hi", 3),
                    ("list", 4),
                    ("only_en", 5),
                ]),
                Entry::Text(":count apple|:count apples"),
                Entry::Text(""),
                Entry::Text("Hi, :name"),
                Entry::List(&[]),
                Entry::Text("English only"),
            ],
            &[
                Entry::Map(&[("apples", 1), ("hi", 3), ("list", 4)]),
                Entry::Text(":count яблуко|:count яблука|:count яблук"),
                Entry::Text(""),
                Entry::Text("Привіт, :name"),
                Entry::List(&[]),
                Entry::Text("English only"),
            ],
        ],
        &[&[true; 6], &[true, true, false, true, true, false]],
        &[&[("Save", "Save")], &[("Empty", ""), ("Save", "Зберегти")]],
        &[("ua", "uk")],
    );

    #[test]
    fn lookups_as_in_laravel() {
        assert_eq!(T.trans("ua", "m.hi", &[("name", "Ада")]), "Привіт, Ада");
        assert_eq!(T.trans("ua", "m.only_en", &[]), "English only");
        assert_eq!(T.trans("ua", "Save", &[]), "Зберегти");
        assert_eq!(T.trans("ua", "Empty", &[]), "Empty");
        assert_eq!(T.trans("en", "no.such", &[]), "no.such");
        assert_eq!(T.trans("xx", "m.hi", &[("name", "a")]), "Hi, a");
        assert_eq!(T.trans("en", "m.list", &[]), "m.list");
        assert_eq!(T.trans("en", "m.empty", &[]), "");
        assert!(matches!(T.get("en", "m"), Entry::Map(_)));
    }

    #[test]
    fn choices_use_the_rules_of_the_locale_that_has_the_line() {
        assert_eq!(T.choice("ua", "m.apples", 22, &[]), "22 яблука");
        assert_eq!(T.choice("ua", "m.apples", 25, &[]), "25 яблук");
        assert_eq!(T.choice("en", "m.apples", 1, &[]), "1 apple");
        assert_eq!(
            T.choice("en", "m.apples", 3, &[("count", "three")]),
            "three apples"
        );
        assert!(!T.has_for_locale("ua", "m.only_en"));
        assert!(T.has_for_locale("ua", "m.hi"));
    }
}
