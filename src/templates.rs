//! `__()` and `trans_choice()` for MiniJinja templates (the `minijinja` feature).

use minijinja::value::Value;
use minijinja::{Environment, State};

use crate::{Entry, Translations};

impl Translations {
    /// Add `__` and `trans_choice` to a MiniJinja environment, such as the one Laravel Rust's
    /// views use (`ViewConfig::minijinja`). The page's locale is the template variable
    /// `locale_variable` (e.g. `"locale"`); without it, the fallback locale.
    ///
    /// ```html
    /// {{ __("auth.failed") }}
    /// {{ __("Welcome, :name", {"name": user.name}) }}
    /// {{ trans_choice("messages.apples", count) }}
    /// {% for rule in __("passwords.rules") %}<li>{{ rule }}</li>{% endfor %}
    /// ```
    ///
    /// Without replacements, a line, list or group is converted once per (locale, key) and then
    /// cloned.
    pub fn register(
        &'static self,
        environment: &mut Environment<'_>,
        locale_variable: &'static str,
    ) {
        let locale = move |state: &State<'_, '_>| -> String {
            state
                .lookup(locale_variable)
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_else(|| self.fallback().to_owned())
        };
        environment.add_function(
            "__",
            move |state: &State<'_, '_>, key: &str, replace: Option<Value>| {
                let locale = locale(state);
                match replace.as_ref().map(pairs).filter(|p| !p.is_empty()) {
                    None => self.value(&locale, key),
                    Some(pairs) => {
                        Value::from(self.trans(&locale, key, &borrowed(&pairs)).into_owned())
                    }
                }
            },
        );
        environment.add_function(
            "trans_choice",
            move |state: &State<'_, '_>, key: &str, number: i64, replace: Option<Value>| {
                let locale = locale(state);
                let pairs = replace.as_ref().map_or_else(Vec::new, pairs);
                self.choice(&locale, key, number, &borrowed(&pairs))
            },
        );
    }

    /// The template value of a key: a line is a string, a list a sequence, a group a map (in the
    /// order of the PHP array); the key itself when there is none.
    pub fn value(&self, locale: &str, key: &str) -> Value {
        if self.json(locale, key).is_some() {
            return Value::from(self.trans(locale, key, &[]).into_owned());
        }
        match self.id(key) {
            Some(id) if !matches!(self.get(locale, key), Entry::Missing) => {
                let index = match self.entry(self.locale_index(locale), id) {
                    Entry::Missing | Entry::List([]) | Entry::Map([]) => self.fallback,
                    _ => self.locale_index(locale),
                };
                self.value_by_id(index, id)
            }
            _ => Value::from(key),
        }
    }

    fn value_by_id(&self, locale: usize, id: u32) -> Value {
        let cache = self.values.get_or_init(|| {
            (0..self.locales.len() * self.keys.len())
                .map(|_| std::sync::OnceLock::new())
                .collect()
        });
        cache[locale * self.keys.len() + id as usize]
            .get_or_init(|| match self.entry(locale, id) {
                Entry::Missing => Value::from(self.keys[id as usize]),
                Entry::Text(text) => Value::from(text),
                Entry::List(children) => children
                    .iter()
                    .map(|c| self.value_by_id(locale, *c))
                    .collect(),
                Entry::Map(children) => Value::from_iter(
                    children
                        .iter()
                        .map(|(name, c)| (*name, self.value_by_id(locale, *c))),
                ),
            })
            .clone()
    }
}

/// A `{"name": value}` map from the template as (name, text) pairs, in the map's order.
fn pairs(replace: &Value) -> Vec<(String, String)> {
    let Ok(keys) = replace.try_iter() else {
        return Vec::new();
    };
    keys.filter_map(|key| {
        let value = replace.get_item(&key).ok()?;
        let text = if value.is_none() || value.is_undefined() {
            String::new()
        } else {
            value.to_string()
        };
        Some((key.as_str()?.to_owned(), text))
    })
    .collect()
}

fn borrowed(pairs: &[(String, String)]) -> Vec<(&str, &str)> {
    pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect()
}
