# owlfold-laravel-lang

Laravel's translations for **[Laravel Rust](https://laravel.com/rust/docs)**: the lines of `lang/{locale}/*.php` and `lang/{locale}.json`, with `__()`, `trans_choice()` and `:replacements` that give **the same text as PHP Laravel**, including Laravel's plural rules for every locale code it knows.

The translations are compiled into static tables when your application is built: nothing is parsed while it runs, and a lookup takes tens of nanoseconds.

This is a community package. It is not part of Laravel and is not maintained by the Laravel team.

## Why

Laravel Rust has no translations of its own yet. If your application, or the PHP Laravel application it grows out of, already has `lang/` files, this crate lets Rust use them as they are: one source of truth, written in PHP, read by both.

## How it works

1. **Export.** `export/lang-export.php` (shipped with this crate) boots your Laravel application and writes what its translator loads — your files, package files, Laravel's own lines and the JSON files — as one `{locale}.json` per locale.
2. **Build.** Your `build.rs` turns the export into Rust with `Builder` (the `build` feature).
3. **Run.** `include_translations!()` puts the tables in a `static`, and `Translations` answers lookups.

The export is a file in your repository, so a Rust build needs no PHP. Re-run the export whenever the `lang/` files change; `--check` tells CI when it is out of date.

## Installation

```toml
[dependencies]
owlfold-laravel-lang = { version = "0.1", features = ["minijinja"] }

[build-dependencies]
owlfold-laravel-lang = { version = "0.1", features = ["build"] }
```

| Feature | What it adds |
|---|---|
| `build` | `Builder`: code generation for `build.rs`, or loading an export at run time |
| `minijinja` | `__()` and `trans_choice()` in MiniJinja templates (Laravel Rust's views) |

Requires Rust 1.99, like Laravel Rust 0.2. Tested against PHP Laravel 13.45.

## 1. Export the translations

From your Laravel application (where `artisan` is), with the script from this crate's repository or its crate source:

```console
$ curl -sO https://raw.githubusercontent.com/owlfold/laravel-rust-lang/main/export/lang-export.php
$ php lang-export.php . resources/lang-export
Written: de, en, fr, ru, uk
$ php lang-export.php . resources/lang-export --check   # in CI: exits 1 when out of date
```

`--locales=en,ru` exports only those locales. The script only reads; it boots the application to use the application's own translation loader, so packages and Laravel's own lines (`validation`, `auth`, `passwords`, `pagination`) are included the way PHP sees them.

Each file looks like this:

```json
{
    "owlfold-laravel-lang": 1,
    "locale": "uk",
    "groups": { "messages": { "welcome": "Ласкаво просимо, :name!" } },
    "json": { "Save": "Зберегти" }
}
```

## 2. Build the tables

```rust
// build.rs
fn main() {
    owlfold_laravel_lang::build::Builder::new("../resources/lang-export") // relative to Cargo.toml
        .fallback("en")                 // config('app.fallback_locale')
        .plural_alias("ua", "uk")       // only if your locale codes differ from Laravel's
        .generate()
        .expect("translations");
}
```

`.locales(["en", "uk"])` limits the build to some locales; by default every `{locale}.json` in the folder is used.

## 3. Use them

```rust
use owlfold_laravel_lang::Translations;

pub static LANG: Translations = owlfold_laravel_lang::include_translations!();

LANG.trans("uk", "messages.welcome", &[("name", "Ада")]);  // "Ласкаво просимо, Ада!"
LANG.trans("uk", "Save", &[]);                               // "Зберегти" (lang/uk.json)
LANG.choice("pl", "messages.apples", 22, &[]);               // "22 jabłka"
LANG.trans("uk", "no.such.key", &[]);                        // "no.such.key"
```

In templates (Laravel Rust's views use MiniJinja), register the functions once; the page's locale is a template variable you name:

```rust
LANG.register(&mut environment, "locale");
```

```html
<h1>{{ __("messages.welcome", {"name": user.name}) }}</h1>
<p>{{ trans_choice("messages.apples", count) }}</p>
<ul>{% for rule in __("passwords.rules") %}<li>{{ rule }}</li>{% endfor %}</ul>
```

Without replacements, a line, list or group becomes a template value once per locale and key, and is cloned after that.

## What matches PHP Laravel

| Laravel | Here |
|---|---|
| `__($key, $replace, $locale)` | `trans()`: the JSON line of the locale, then the group line of the locale, then of the fallback locale, then the key |
| `__('group.list')` returning an array | `get()` returns `Entry::List` / `Entry::Map`; `__()` in templates gives a sequence or a map |
| `trans_choice($key, $number, $replace, $locale)` | `choice()`: the line of the locale that has it, the form by that locale's plural rule, `:count` added unless given |
| `{0}`, `[1,4]`, `[5,*]`, `[*,0]` conditions | `plural::choose()` |
| `MessageSelector::getPluralIndex()` | `plural::plural_index()`, the same rules for the same locale codes (`en`, `en_US`, `pt_BR`, `uk`, `pl`, `ar`, …) |
| `:name`, `:Name`, `:NAME` with `strtr()` | `make_replacements()` |
| `Translator::hasForLocale()` | `has_for_locale()` |
| an unknown locale | reads the fallback locale |

The tests compare every answer with PHP Laravel's own `Translator` on test translations in six languages with different plural rules (English, Russian, Ukrainian, French, Polish, Arabic): lines, lists, groups, JSON lines, replacements, fallbacks and 27 numbers per plural line.

## Not supported

- Namespaced package keys (`package::group.key`) — export them under a group name of your own.
- Replacement values given as closures, and `<tag>…</tag>` replacement callbacks.
- Changing translations at run time (`Translator::addLines`). For development, `Builder::load()` reads an export at run time without a rebuild.

## License

MIT. See [LICENSE.md](https://github.com/owlfold/laravel-rust-lang/blob/main/LICENSE.md).
