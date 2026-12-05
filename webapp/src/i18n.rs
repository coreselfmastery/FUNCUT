// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The interface's words, as the desktop app has them: the same 26 locale
//! files the desktop compiles (src/crates/concat/src/i18n.rs), the same
//! keys, the same fallback to English. A browser has no config directory
//! to add a locale from, so the shipped files are the whole catalogue.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{Arc, OnceLock, RwLock};

/// The code the interface starts in, and the language of the keys.
pub const ENGLISH: &str = "en";

/// The locales the app ships, as `(code, file)` - the same table the
/// desktop compiles, over the same files by the same paths.
const BUILT_IN: [(&str, &str); 26] = [
    (
        "en",
        include_str!("../../src/crates/concat/locales/en.json"),
    ),
    (
        "ar",
        include_str!("../../src/crates/concat/locales/ar.json"),
    ),
    (
        "az",
        include_str!("../../src/crates/concat/locales/az.json"),
    ),
    (
        "bn",
        include_str!("../../src/crates/concat/locales/bn.json"),
    ),
    (
        "de",
        include_str!("../../src/crates/concat/locales/de.json"),
    ),
    (
        "es",
        include_str!("../../src/crates/concat/locales/es.json"),
    ),
    (
        "fa",
        include_str!("../../src/crates/concat/locales/fa.json"),
    ),
    (
        "fr",
        include_str!("../../src/crates/concat/locales/fr.json"),
    ),
    (
        "he",
        include_str!("../../src/crates/concat/locales/he.json"),
    ),
    (
        "hi",
        include_str!("../../src/crates/concat/locales/hi.json"),
    ),
    (
        "hr",
        include_str!("../../src/crates/concat/locales/hr.json"),
    ),
    (
        "id",
        include_str!("../../src/crates/concat/locales/id.json"),
    ),
    (
        "it",
        include_str!("../../src/crates/concat/locales/it.json"),
    ),
    (
        "ja",
        include_str!("../../src/crates/concat/locales/ja.json"),
    ),
    (
        "ko",
        include_str!("../../src/crates/concat/locales/ko.json"),
    ),
    (
        "nl",
        include_str!("../../src/crates/concat/locales/nl.json"),
    ),
    (
        "pl",
        include_str!("../../src/crates/concat/locales/pl.json"),
    ),
    (
        "pt-BR",
        include_str!("../../src/crates/concat/locales/pt-BR.json"),
    ),
    (
        "ru",
        include_str!("../../src/crates/concat/locales/ru.json"),
    ),
    (
        "th",
        include_str!("../../src/crates/concat/locales/th.json"),
    ),
    (
        "tr",
        include_str!("../../src/crates/concat/locales/tr.json"),
    ),
    (
        "uk",
        include_str!("../../src/crates/concat/locales/uk.json"),
    ),
    (
        "ur",
        include_str!("../../src/crates/concat/locales/ur.json"),
    ),
    (
        "vi",
        include_str!("../../src/crates/concat/locales/vi.json"),
    ),
    (
        "zh-Hans",
        include_str!("../../src/crates/concat/locales/zh-Hans.json"),
    ),
    (
        "zh-TW",
        include_str!("../../src/crates/concat/locales/zh-TW.json"),
    ),
];

/// One language's strings.
struct Catalog {
    code: String,
    strings: HashMap<String, String>,
}

fn active() -> &'static RwLock<Option<Arc<Catalog>>> {
    static ACTIVE: OnceLock<RwLock<Option<Arc<Catalog>>>> = OnceLock::new();
    ACTIVE.get_or_init(|| RwLock::new(None))
}

/// The English for every key, read once: what a key no locale translates
/// reads as.
struct English {
    by_key: HashMap<String, String>,
}

fn english() -> &'static English {
    static ENGLISH_STRINGS: OnceLock<English> = OnceLock::new();
    ENGLISH_STRINGS.get_or_init(|| {
        let by_key = parse(BUILT_IN[0].1)
            .map(|(_, strings)| strings)
            .unwrap_or_default();
        English { by_key }
    })
}

/// Makes `code` the interface's language: the shipped locale of that
/// code. English, or a code nothing answers to, is `en.json`.
pub fn select(code: &str) {
    let strings = if code != ENGLISH
        && let Some((_, built_in)) = BUILT_IN
            .iter()
            .find(|(held, _)| *held == code)
            .and_then(|(_, text)| parse(text))
    {
        built_in
    } else {
        HashMap::new()
    };
    let catalog = (!strings.is_empty() || code != ENGLISH).then(|| {
        Arc::new(Catalog {
            code: code.to_owned(),
            strings,
        })
    });
    if let Ok(mut slot) = active().write() {
        *slot = catalog;
    }
}

/// The code of the language the interface is in.
pub fn current() -> String {
    active()
        .read()
        .ok()
        .and_then(|slot| slot.as_ref().map(|catalog| catalog.code.clone()))
        .unwrap_or_else(|| ENGLISH.to_owned())
}

/// Every language on offer: English, then the shipped locales, each
/// named as its own file names itself.
pub fn languages() -> Vec<(String, String)> {
    let mut out = vec![(ENGLISH.to_owned(), "English".to_owned())];
    for (code, text) in BUILT_IN {
        if code == ENGLISH {
            continue;
        }
        if let Some((name, _)) = parse(text)
            && !name.is_empty()
        {
            out.push((code.to_owned(), name));
        }
    }
    out
}

/// `key` in the interface's language: its translation, else its English,
/// else - a key nothing lists - the key itself.
pub fn t(key: &str) -> String {
    translated(key)
        .or_else(|| english().by_key.get(key).cloned())
        .unwrap_or_else(|| key.to_owned())
}

/// The active language's line for `key`, if it has one.
fn translated(key: &str) -> Option<String> {
    active()
        .read()
        .ok()
        .and_then(|slot| slot.as_ref()?.strings.get(key).cloned())
}

/// [`t`], with `{0}`, `{1}`, ... replaced by `args` in order.
pub fn tf(key: &str, args: &[&dyn Display]) -> String {
    fill(&t(key), args)
}

/// `{0}`, `{1}`, ... in `text` replaced by `args`.
fn fill(text: &str, args: &[&dyn Display]) -> String {
    let mut out = text.to_owned();
    for (index, arg) in args.iter().enumerate() {
        out = out.replace(&format!("{{{index}}}"), &arg.to_string());
    }
    out
}

/// A locale file's name for its language and its strings. `None` for a
/// file that is not a JSON object.
fn parse(text: &str) -> Option<(String, HashMap<String, String>)> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let object = value.as_object()?;
    let name = object
        .get("_")
        .and_then(|meta| meta.get("name"))
        .and_then(|name| name.as_str())
        .unwrap_or_default()
        .to_owned();
    let strings = object
        .iter()
        .filter(|(key, _)| key.as_str() != "_")
        .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
        .collect();
    Some((name, strings))
}
