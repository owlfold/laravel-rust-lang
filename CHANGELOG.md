# Changelog

## 0.1.0 — unreleased

First release.

- `export/lang-export.php`: export a Laravel application's translations (groups and JSON lines) as its translator loads them, with `--check` for CI.
- `build::Builder`: code generation for `build.rs` (`include_translations!`), or loading an export at run time.
- `Translations::trans`, `choice`, `get`, `has_for_locale`, `json`: Laravel's lookup order, fallback locale and `hasForLocale`.
- Laravel's plural rules (`MessageSelector::getPluralIndex`) for all its locale codes, `{n}` / `[a,b]` conditions, plural aliases.
- `:name` / `:Name` / `:NAME` replacements with `strtr()` semantics.
- MiniJinja `__()` and `trans_choice()` (feature `minijinja`).
