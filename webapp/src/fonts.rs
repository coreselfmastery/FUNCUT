// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The base fonts, lent to the window, and the faces it falls back on for
//! the scripts they have no glyphs for - the same bytes the desktop
//! registers (src/crates/concat/src/fonts.rs), by the same rules, from the
//! same files concat-text carries. A browser has system fonts of its own
//! for the scripts; these stand behind them so the interface is never
//! rows of boxes on a machine that has none.

use std::sync::Arc;

use slint::fontique_011::fontique::{self, FallbackKey, FamilyId, Language, Script};

/// The base faces, the ones a text preset's card names the preset in and
/// the window draws with: concat-text's own table, over the same files.
const BASE_FONTS: [&[u8]; 41] = [
    include_bytes!("../../src/crates/concat-text/fonts/Inter-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Inter-Bold.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Inter-Black.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Inter-Italic.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Montserrat-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Montserrat-Bold.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Montserrat-ExtraBold.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Montserrat-Black.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/SpaceGrotesk-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/SpaceGrotesk-Medium.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/SpaceGrotesk-Bold.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/ArchivoBlack-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/BebasNeue-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Anton-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/DMSerifDisplay-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/DMSerifDisplay-Italic.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/AbrilFatface-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Bangers-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/PermanentMarker-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Pacifico-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Lobster-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/CaveatBrush-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Staatliches-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/BlackOpsOne-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/GermaniaOne-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/AtomicAge-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/HammersmithOne-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/SecularOne-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/LondrinaSolid-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/LondrinaSolid-Black.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/BungeeHairline-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/RubikScribble-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/ShadowsIntoLightTwo-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/PixelifySans-Variable.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/GoogleSansCode-Variable.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/KosugiMaru-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/Frijole-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/EmilysCandy-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/MysteryQuest-Regular.ttf"),
    include_bytes!("../../src/crates/concat-text/fonts/ZenTokyoZoo-Regular.ttf"),
];

/// Noto Sans CJK SC, cut to what the interface needs: Han, Hangul, the
/// kana, the CJK punctuation and fullwidth forms, and every character in
/// the shipped locales.
const CJK_FALLBACK: &[u8] =
    include_bytes!("../../src/crates/concat-text/fonts/NotoSansCJKsc-Concat.otf");
const ARABIC_FALLBACK: &[u8] =
    include_bytes!("../../src/crates/concat-text/fonts/NotoSansArabicUI-Concat.ttf");
const HEBREW_FALLBACK: &[u8] =
    include_bytes!("../../src/crates/concat-text/fonts/NotoSansHebrew-Concat.ttf");
const DEVANAGARI_FALLBACK: &[u8] =
    include_bytes!("../../src/crates/concat-text/fonts/NotoSansDevanagari-Concat.ttf");
const BENGALI_FALLBACK: &[u8] =
    include_bytes!("../../src/crates/concat-text/fonts/NotoSansBengali-Concat.ttf");
const THAI_FALLBACK: &[u8] =
    include_bytes!("../../src/crates/concat-text/fonts/NotoSansThai-Concat.ttf");

/// A face the window falls back on, and the fallback lists it goes on: a
/// script, and the locales fontique keeps a list of its own for under it
/// ("" is the script's default list).
struct Fallback {
    face: &'static [u8],
    family: &'static str,
    scripts: &'static [(&'static str, &'static [&'static str])],
}

/// Every bundled fallback face, in the desktop's order.
const FALLBACKS: [Fallback; 6] = [
    Fallback {
        face: CJK_FALLBACK,
        family: "Noto Sans CJK SC",
        scripts: &[
            (
                "Hani",
                &["", "zh-TW", "zh-HK", "zh-MO", "zh-SG", "ja", "ko"],
            ),
            ("Hang", &[""]),
            ("Hira", &[""]),
            ("Kana", &[""]),
            ("Bopo", &[""]),
        ],
    },
    Fallback {
        face: ARABIC_FALLBACK,
        family: "Noto Sans Arabic UI",
        scripts: &[("Arab", &["", "fa", "ur"])],
    },
    Fallback {
        face: HEBREW_FALLBACK,
        family: "Noto Sans Hebrew",
        scripts: &[("Hebr", &[""])],
    },
    Fallback {
        face: DEVANAGARI_FALLBACK,
        family: "Noto Sans Devanagari",
        scripts: &[("Deva", &[""])],
    },
    Fallback {
        face: BENGALI_FALLBACK,
        family: "Noto Sans Bengali",
        scripts: &[("Beng", &[""])],
    },
    Fallback {
        face: THAI_FALLBACK,
        family: "Noto Sans Thai",
        scripts: &[("Thai", &[""])],
    },
];

/// The scripts Inter stands behind the machine's fonts for: Hanken
/// Grotesk has Latin and nothing else.
const INTER_SCRIPTS: [&str; 2] = ["Cyrl", "Grek"];

/// Registers every base font with the window's text renderer, and each
/// bundled face as the fallback for its scripts - the desktop's own
/// register(), unchanged.
pub fn register() {
    let mut collection = slint::fontique_011::shared_collection();
    register_base(&mut collection);
    let _ = register_fallbacks(&mut collection);
}

/// Registers the base fonts with `collection`, and puts Inter on the
/// Cyrillic and Greek fallback lists, behind whatever the machine has.
fn register_base(
    collection: &mut fontique::Collection,
) -> Vec<(FamilyId, Vec<fontique::FontInfo>)> {
    let mut registered = Vec::new();
    for face in BASE_FONTS {
        let blob = fontique::Blob::new(Arc::new(face));
        registered.extend(collection.register_fonts(blob, None));
    }
    let inter = registered
        .iter()
        .map(|(family, _)| *family)
        .find(|family| collection.family_name(*family) == Some("Inter"));
    if let Some(inter) = inter {
        for script in INTER_SCRIPTS {
            if let Ok(script) = script.parse::<Script>() {
                collection.append_fallbacks(FallbackKey::from(script), std::iter::once(inter));
            }
        }
    }
    registered
}

/// Registers each bundled face with `collection` and appends it to the
/// fallback list of every script it is for, behind whatever the machine
/// has.
fn register_fallbacks(
    collection: &mut fontique::Collection,
) -> Vec<(FamilyId, Vec<fontique::FontInfo>)> {
    let mut out = Vec::new();
    for fallback in &FALLBACKS {
        let blob = fontique::Blob::new(Arc::new(fallback.face));
        let registered = collection.register_fonts(blob, None);
        let families: Vec<FamilyId> = registered.iter().map(|(family, _)| *family).collect();
        for key in fallback_keys(fallback) {
            collection.append_fallbacks(key, families.iter().copied());
        }
        out.extend(registered);
    }
    out
}

/// The fallback lists `fallback` goes on, each once.
fn fallback_keys(fallback: &Fallback) -> Vec<FallbackKey> {
    let mut keys = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (script, locales) in fallback.scripts {
        let Ok(script) = script.parse::<Script>() else {
            continue;
        };
        for locale in *locales {
            let language = if locale.is_empty() {
                None
            } else {
                Language::parse(locale).ok()
            };
            let key = FallbackKey::new(script, language.as_ref());
            if seen.insert(key) {
                keys.push(key);
            }
        }
    }
    keys
}
