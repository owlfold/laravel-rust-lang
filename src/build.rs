//! Turning an export of PHP Laravel's translations into [`Translations`]:
//! Rust code for `build.rs` ([`Builder::generate`]), or tables made at run time
//! ([`Builder::load`]).
//!
//! The export is one `{locale}.json` per locale, written by `export/lang-export.php`:
//!
//! ```json
//! {
//!     "owlfold-laravel-lang": 1,
//!     "groups": { "auth": { "failed": "These credentials do not match our records." } },
//!     "json": { "Save": "Save" }
//! }
//! ```
//!
//! A file without the `owlfold-laravel-lang` marker is read as groups only, so a plain
//! `{"auth": {…}}` per locale works too.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{Entry, Translations};

/// Why an export could not be read.
#[derive(Debug)]
pub struct BuildError(String);

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BuildError {}

/// Reads an export folder and makes the tables.
///
/// ```no_run
/// // build.rs
/// owlfold_laravel_lang::build::Builder::new("resources/lang-export")
///     .fallback("en")
///     .plural_alias("ua", "uk")
///     .generate()
///     .expect("translations");
/// ```
#[derive(Debug, Clone)]
pub struct Builder {
    source: PathBuf,
    fallback: String,
    locales: Option<Vec<String>>,
    plural_aliases: Vec<(String, String)>,
}

impl Builder {
    /// The folder with one `{locale}.json` per locale, relative to the crate being built
    /// (`CARGO_MANIFEST_DIR`) or absolute.
    pub fn new(source: impl Into<PathBuf>) -> Self {
        Self {
            source: source.into(),
            fallback: "en".into(),
            locales: None,
            plural_aliases: Vec::new(),
        }
    }

    /// `config('app.fallback_locale')`: `en` by default. Its file must be in the export.
    #[must_use]
    pub fn fallback(mut self, locale: impl Into<String>) -> Self {
        self.fallback = locale.into();
        self
    }

    /// Only these locales, in this order. By default every `{locale}.json` of the folder.
    #[must_use]
    pub fn locales<I, S>(mut self, locales: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.locales = Some(locales.into_iter().map(Into::into).collect());
        self
    }

    /// Choose plural forms of `locale` by the rule of `rule_locale`: an application that names
    /// Ukrainian `ua` takes Laravel's `uk` rule with `plural_alias("ua", "uk")`.
    #[must_use]
    pub fn plural_alias(
        mut self,
        locale: impl Into<String>,
        rule_locale: impl Into<String>,
    ) -> Self {
        self.plural_aliases
            .push((locale.into(), rule_locale.into()));
        self
    }

    /// Write the tables as Rust to `$OUT_DIR/owlfold_laravel_lang.rs`, for
    /// [`include_translations!`](crate::include_translations), and tell Cargo to rebuild when the
    /// export changes. Call it from `build.rs`.
    ///
    /// # Errors
    ///
    /// Fails when the export cannot be read, or `OUT_DIR` is not set (outside `build.rs`).
    pub fn generate(&self) -> Result<(), BuildError> {
        let source = self.source_path();
        println!("cargo::rerun-if-changed={}", source.display());
        let tables = self.read()?;
        for locale in &tables.locales {
            println!(
                "cargo::rerun-if-changed={}",
                source.join(format!("{locale}.json")).display()
            );
        }
        let out = std::env::var_os("OUT_DIR")
            .map(PathBuf::from)
            .ok_or_else(|| {
                BuildError("OUT_DIR is not set: call generate() from build.rs".into())
            })?;
        std::fs::write(out.join("owlfold_laravel_lang.rs"), tables.to_rust())
            .map_err(|e| BuildError(format!("writing the tables: {e}")))
    }

    /// The Rust code [`generate`](Self::generate) writes: an expression of type
    /// [`Translations`]. For checking a checked-in copy, or writing it
    /// elsewhere.
    ///
    /// # Errors
    ///
    /// Fails when the export cannot be read.
    pub fn rust_code(&self) -> Result<String, BuildError> {
        Ok(self.read()?.to_rust())
    }

    /// Make the tables now, at run time: for tests, tools, or development without a rebuild.
    /// The tables are leaked (they live as long as the program), so call it once.
    ///
    /// # Errors
    ///
    /// Fails when the export cannot be read.
    pub fn load(&self) -> Result<&'static Translations, BuildError> {
        Ok(self.read()?.leak())
    }

    fn source_path(&self) -> PathBuf {
        if self.source.is_absolute() {
            return self.source.clone();
        }
        std::env::var_os("CARGO_MANIFEST_DIR").map_or_else(
            || self.source.clone(),
            |dir| PathBuf::from(dir).join(&self.source),
        )
    }

    fn read(&self) -> Result<Tables, BuildError> {
        let source = self.source_path();
        let locales = match &self.locales {
            Some(locales) => locales.clone(),
            None => discover(&source)?,
        };
        let fallback = locales
            .iter()
            .position(|l| *l == self.fallback)
            .ok_or_else(|| {
                BuildError(format!(
                    "the fallback locale `{}` is not in {}",
                    self.fallback,
                    source.display()
                ))
            })?;

        let mut groups = Vec::new();
        let mut json = Vec::new();
        for locale in &locales {
            let (g, j) = read_locale(&source.join(format!("{locale}.json")))?;
            groups.push(g);
            json.push(j);
        }
        Ok(Tables::new(
            locales,
            fallback,
            &groups,
            json,
            self.plural_aliases.clone(),
        ))
    }
}

/// Every `{locale}.json` of the folder, sorted.
fn discover(source: &Path) -> Result<Vec<String>, BuildError> {
    let entries = std::fs::read_dir(source).map_err(|e| {
        BuildError(format!(
            "{}: {e} (run export/lang-export.php)",
            source.display()
        ))
    })?;
    let mut locales: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.strip_suffix(".json").map(str::to_owned)
        })
        .collect();
    locales.sort();
    if locales.is_empty() {
        return Err(BuildError(format!(
            "{}: no {{locale}}.json files",
            source.display()
        )));
    }
    Ok(locales)
}

type Json = Vec<(String, String)>;

fn read_locale(path: &Path) -> Result<(Value, Json), BuildError> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        BuildError(format!(
            "{}: {e} (run export/lang-export.php)",
            path.display()
        ))
    })?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| BuildError(format!("{}: {e}", path.display())))?;
    if value.get("owlfold-laravel-lang").is_none() {
        return Ok((value, Vec::new()));
    }
    let groups = value
        .get("groups")
        .cloned()
        .unwrap_or(Value::Object(serde_json::Map::new()));
    let mut json: Json =
        value
            .get("json")
            .and_then(Value::as_object)
            .map_or_else(Vec::new, |lines| {
                lines
                    .iter()
                    .filter_map(|(k, v)| scalar(v).map(|text| (k.clone(), text)))
                    .collect()
            });
    json.sort_by(|a, b| a.0.cmp(&b.0));
    Ok((groups, json))
}

/// How PHP prints a scalar line.
fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(if *b { "1".into() } else { String::new() }),
        _ => None,
    }
}

enum Node {
    Text(String),
    List(Vec<String>),
    Map(Vec<(String, String)>),
}

fn walk(prefix: &str, value: &Value, out: &mut HashMap<String, Node>) {
    match value {
        Value::Object(map) => {
            let mut children = Vec::new();
            for (name, child) in map {
                let key = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{prefix}.{name}")
                };
                walk(&key, child, out);
                children.push((name.clone(), key));
            }
            if !prefix.is_empty() {
                out.insert(prefix.to_owned(), Node::Map(children));
            }
        }
        Value::Array(items) => {
            let mut children = Vec::new();
            for (i, child) in items.iter().enumerate() {
                let key = format!("{prefix}.{i}");
                walk(&key, child, out);
                children.push(key);
            }
            out.insert(prefix.to_owned(), Node::List(children));
        }
        Value::Null => {}
        other => {
            if let Some(text) = scalar(other) {
                out.insert(prefix.to_owned(), Node::Text(text));
            }
        }
    }
}

/// The tables before they become Rust code or leaked statics.
struct Tables {
    locales: Vec<String>,
    fallback: usize,
    keys: Vec<String>,
    /// Per locale and key: the entry, the fallback's where the locale has none.
    entries: Vec<Vec<OwnedEntry>>,
    own: Vec<Vec<bool>>,
    json: Vec<Json>,
    plural_aliases: Vec<(String, String)>,
}

enum OwnedEntry {
    Missing,
    Text(String),
    List(Vec<u32>),
    Map(Vec<(String, u32)>),
}

impl Tables {
    fn new(
        locales: Vec<String>,
        fallback: usize,
        groups: &[Value],
        json: Vec<Json>,
        plural_aliases: Vec<(String, String)>,
    ) -> Self {
        let nodes: Vec<HashMap<String, Node>> = groups
            .iter()
            .map(|g| {
                let mut nodes = HashMap::new();
                walk("", g, &mut nodes);
                nodes
            })
            .collect();
        let keys: Vec<String> = nodes
            .iter()
            .flat_map(|n| n.keys().cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let ids: BTreeMap<&str, u32> = keys
            .iter()
            .enumerate()
            .map(|(i, k)| (k.as_str(), u32::try_from(i).expect("fewer than 2^32 keys")))
            .collect();

        let entries = (0..locales.len())
            .map(|li| {
                keys.iter()
                    .map(
                        |k| match nodes[li].get(k).or_else(|| nodes[fallback].get(k)) {
                            None => OwnedEntry::Missing,
                            Some(Node::Text(t)) => OwnedEntry::Text(t.clone()),
                            Some(Node::List(children)) => {
                                OwnedEntry::List(children.iter().map(|c| ids[c.as_str()]).collect())
                            }
                            Some(Node::Map(children)) => OwnedEntry::Map(
                                children
                                    .iter()
                                    .map(|(name, c)| (name.clone(), ids[c.as_str()]))
                                    .collect(),
                            ),
                        },
                    )
                    .collect()
            })
            .collect();
        let own = nodes
            .iter()
            .map(|n| keys.iter().map(|k| n.contains_key(k)).collect())
            .collect();
        Self {
            locales,
            fallback,
            keys,
            entries,
            own,
            json,
            plural_aliases,
        }
    }

    fn to_rust(&self) -> String {
        let mut out = String::new();
        out.push_str(
            "// Generated by owlfold-laravel-lang from the translation export. Do not edit.\n",
        );
        out.push_str("::owlfold_laravel_lang::Translations::__from_tables(\n");
        let _ = writeln!(out, "    &{:?},", self.locales);
        let _ = writeln!(out, "    {},", self.fallback);
        let _ = writeln!(out, "    &{:?},", self.keys);
        out.push_str("    &[\n");
        for locale in &self.entries {
            out.push_str("        &[");
            for entry in locale {
                match entry {
                    OwnedEntry::Missing => out.push_str("::owlfold_laravel_lang::Entry::Missing,"),
                    OwnedEntry::Text(t) => {
                        let _ = write!(out, "::owlfold_laravel_lang::Entry::Text({t:?}),");
                    }
                    OwnedEntry::List(ids) => {
                        let _ = write!(out, "::owlfold_laravel_lang::Entry::List(&{ids:?}),");
                    }
                    OwnedEntry::Map(children) => {
                        let _ = write!(out, "::owlfold_laravel_lang::Entry::Map(&{children:?}),");
                    }
                }
            }
            out.push_str("],\n");
        }
        out.push_str("    ],\n    &[\n");
        for own in &self.own {
            let _ = writeln!(out, "        &{own:?},");
        }
        out.push_str("    ],\n    &[\n");
        for json in &self.json {
            let _ = writeln!(out, "        &{json:?},");
        }
        out.push_str("    ],\n");
        let _ = writeln!(out, "    &{:?},", self.plural_aliases);
        out.push_str(")\n");
        out
    }

    fn leak(self) -> &'static Translations {
        fn s(text: String) -> &'static str {
            Box::leak(text.into_boxed_str())
        }
        fn slice<T>(items: Vec<T>) -> &'static [T] {
            Box::leak(items.into_boxed_slice())
        }
        let entries: Vec<&'static [Entry]> = self
            .entries
            .into_iter()
            .map(|locale| {
                slice(
                    locale
                        .into_iter()
                        .map(|e| match e {
                            OwnedEntry::Missing => Entry::Missing,
                            OwnedEntry::Text(t) => Entry::Text(s(t)),
                            OwnedEntry::List(ids) => Entry::List(slice(ids)),
                            OwnedEntry::Map(children) => Entry::Map(slice(
                                children.into_iter().map(|(n, id)| (s(n), id)).collect(),
                            )),
                        })
                        .collect(),
                )
            })
            .collect();
        let json: Vec<&'static [(&'static str, &'static str)]> = self
            .json
            .into_iter()
            .map(|lines| slice(lines.into_iter().map(|(k, v)| (s(k), s(v))).collect()))
            .collect();
        Box::leak(Box::new(Translations::__from_tables(
            slice(self.locales.into_iter().map(s).collect()),
            self.fallback,
            slice(self.keys.into_iter().map(s).collect()),
            slice(entries),
            slice(self.own.into_iter().map(slice).collect()),
            slice(json),
            slice(
                self.plural_aliases
                    .into_iter()
                    .map(|(a, b)| (s(a), s(b)))
                    .collect(),
            ),
        )))
    }
}
