//! Laravel's `:placeholder` replacements (`Translator::makeReplacements`).

use std::borrow::Cow;

/// `Translator::makeReplacements()`: every `:key` becomes its value, `:Key` the value with its
/// first letter upper-cased, `:KEY` the value upper-cased. All at once with `strtr()` semantics:
/// the longest placeholder at each position wins, and replaced text is not scanned again. Later
/// pairs with the same key override earlier ones, as keys of a PHP array do.
///
/// ```
/// use owlfold_laravel_lang::replace::make_replacements;
///
/// let line = "Hello, :Name! (:name, :NAME)";
/// assert_eq!(make_replacements(line, &[("name", "ada")]), "Hello, Ada! (ada, ADA)");
/// ```
pub fn make_replacements<'a>(line: &'a str, replace: &[(&str, &str)]) -> Cow<'a, str> {
    if replace.is_empty() || !line.contains(':') {
        return Cow::Borrowed(line);
    }
    let mut pairs: Vec<(String, String)> = Vec::with_capacity(replace.len() * 3);
    let mut put = |from: String, to: String| {
        if let Some(slot) = pairs.iter_mut().find(|(f, _)| *f == from) {
            slot.1 = to;
        } else {
            pairs.push((from, to));
        }
    };
    for (key, value) in replace {
        put(format!(":{}", ucfirst(key)), ucfirst(value));
        put(format!(":{}", key.to_uppercase()), value.to_uppercase());
        put(format!(":{key}"), (*value).to_owned());
    }
    pairs.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));

    let mut out = String::with_capacity(line.len() + 16);
    let mut rest = line;
    while let Some(at) = rest.find(':') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some((from, to)) = pairs
            .iter()
            .find(|(from, _)| tail.starts_with(from.as_str()))
        {
            out.push_str(to);
            rest = &tail[from.len()..];
        } else {
            out.push(':');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// `Str::ucfirst()`: the first character upper-cased (multibyte-aware), the rest as is.
fn ucfirst(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_strtr() {
        assert_eq!(
            make_replacements("Code: :lang", &[("lang", "php")]),
            "Code: php"
        );
        assert_eq!(
            make_replacements(":Lang / :LANG / :lang", &[("lang", "php")]),
            "Php / PHP / php"
        );
        assert_eq!(
            make_replacements(
                ":name and :name_full",
                &[("name", ":name_full"), ("name_full", "X")]
            ),
            ":name_full and X"
        );
        assert_eq!(
            make_replacements("10:30 :count", &[("count", "5")]),
            "10:30 5"
        );
        assert_eq!(make_replacements(":Имя", &[("имя", "ада")]), "Ада");
        assert_eq!(make_replacements(":a", &[("a", "1"), ("a", "2")]), "2");
    }
}
