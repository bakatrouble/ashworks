//! `flex-localization`: `flash.localization.*` + `ThreadLocalToolkit`
//! equivalent + `*.properties` catalogs.
//!
//! The catalogs below are **generated** by `build.rs` from the vendored
//! `catalog/<locale>/*_<locale>.properties` files — never hand-edit
//! `catalog_*.generated.rs`. English covers 15 bundles; every other
//! compiled-in locale covers the 13 fully-translated ones (`extensions`
//! and `OEMException` are en-only upstream). [`lookup`] follows the Java
//! requested → language-prefix → `en` fallback chain.

use std::cell::RefCell;

include!("catalog_en.generated.rs");
include!("catalog_da.generated.rs");
include!("catalog_de.generated.rs");
include!("catalog_es.generated.rs");
include!("catalog_fi.generated.rs");
include!("catalog_fr.generated.rs");
include!("catalog_it.generated.rs");
include!("catalog_ja.generated.rs");
include!("catalog_ko.generated.rs");
include!("catalog_nb.generated.rs");
include!("catalog_nl.generated.rs");
include!("catalog_pt.generated.rs");
include!("catalog_ru.generated.rs");
include!("catalog_sv.generated.rs");
include!("catalog_zh_CN.generated.rs");
include!("catalog_zh_TW.generated.rs");

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "flex-localization";

/// Placeholder entry point for future catalog lookup.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}

/// Default locale used when none was set on this thread.
pub const DEFAULT_LOCALE: &str = "en";

/// Non-English tools locales compiled in, in rollout order (waves 1–4).
/// `extensions` and `OEMException` stay en-only upstream and are never
/// vendored, so every locale below holds the same 13 bundles.
pub const SUPPORTED_LOCALES: &[&str] = &[
    // Wave 1 — CLI errors: de, ja.
    "de", "ja", // Wave 2 — Romance core: fr, es, it, pt, nl.
    "fr", "es", "it", "pt", "nl", // Wave 3 — CJK/Cyrillic: ko, zh_CN, zh_TW, ru.
    "ko", "zh_CN", "zh_TW", "ru", // Wave 4 — tail: da, fi, nb, sv.
    "da", "fi", "nb", "sv",
];

thread_local! {
    /// Thread-local current locale, the `ThreadLocalToolkit` localization
    /// slot equivalent (`ThreadLocalToolkit.get/setLocalizationManager` held
    /// the per-thread `LocalizationManager`, whose only per-thread state that
    /// matters for lookup is its `Locale`).
    static CURRENT_LOCALE: RefCell<String> = RefCell::new(DEFAULT_LOCALE.to_owned());
}

/// `ThreadLocalToolkit`-equivalent localization slot.
pub mod toolkit {
    use super::CURRENT_LOCALE;
    use super::DEFAULT_LOCALE;

    /// Set this thread's locale (e.g. `"en"`, `"ja"`, `"zh_CN"`).
    /// Normalizes `-` to `_`, matching Java `Locale` parsing.
    pub fn set_locale(locale: &str) {
        let normalized = locale.replace('-', "_");
        CURRENT_LOCALE.with(|slot| *slot.borrow_mut() = normalized);
    }

    /// This thread's current locale, or `"en"` if never set.
    #[must_use]
    pub fn locale() -> String {
        CURRENT_LOCALE.with(|slot| slot.borrow().clone())
    }

    /// Clear this thread's locale back to the default (`"en"`).
    /// Mirrors `ThreadLocalToolkit`'s clear-at-end-of-compilation discipline.
    pub fn clear() {
        CURRENT_LOCALE.with(|slot| slot.borrow_mut().clone_from(&DEFAULT_LOCALE.to_owned()));
    }
}

/// Look up the English template for a fully-qualified `<bundle>.<key>`
/// (e.g. `"compiler.css.CssCompiler.InvalidComponentName"`).
/// Returns `None` for unknown keys — the spike equivalent of a missing
/// `ILocalizedText` before the `en` fallback.
#[must_use]
pub fn lookup_en(key: &str) -> Option<&'static str> {
    lookup_en_inner(key)
}

/// Locale-aware lookup with the Java fallback chain: the requested locale
/// (with `-` normalized to `_`), then its language prefix (`ja_JP` → `ja`),
/// then the compiled-in English catalog — exactly what
/// `LocalizationManager.getLocalizedTextString` does when the requested
/// locale has no bundle. Returns `None` for unknown keys.
#[must_use]
pub fn lookup(locale: &str, key: &str) -> Option<&'static str> {
    let normalized = locale.replace('-', "_");
    if let Some(template) = lookup_for_locale(&normalized, key) {
        return Some(template);
    }
    if let Some((language, _)) = normalized.split_once('_') {
        if let Some(template) = lookup_for_locale(language, key) {
            return Some(template);
        }
    }
    lookup_en_inner(key)
}

/// Look up with this thread's current locale (see [`toolkit`]).
#[must_use]
pub fn lookup_current(key: &str) -> Option<&'static str> {
    let locale = toolkit::locale();
    lookup(&locale, key)
}

/// Direct lookup in one locale's catalog, no fallback. `en` reads the
/// English catalog; anything not compiled in returns `None`.
fn lookup_for_locale(locale: &str, key: &str) -> Option<&'static str> {
    match locale {
        "en" => lookup_en_generated(key),
        "da" => lookup_da_generated(key),
        "de" => lookup_de_generated(key),
        "es" => lookup_es_generated(key),
        "fi" => lookup_fi_generated(key),
        "fr" => lookup_fr_generated(key),
        "it" => lookup_it_generated(key),
        "ja" => lookup_ja_generated(key),
        "ko" => lookup_ko_generated(key),
        "nb" => lookup_nb_generated(key),
        "nl" => lookup_nl_generated(key),
        "pt" => lookup_pt_generated(key),
        "ru" => lookup_ru_generated(key),
        "sv" => lookup_sv_generated(key),
        "zh_CN" => lookup_zh_cn_generated(key),
        "zh_TW" => lookup_zh_tw_generated(key),
        _ => None,
    }
}

fn lookup_en_inner(key: &str) -> Option<&'static str> {
    // Defined in `catalog_en.generated.rs` (via `include!` above).
    lookup_en_generated(key)
}

/// Substitute `${name}` placeholders using `params`, replicating
/// `LocalizationManager.replaceInlineReferences`:
/// - up to 100 substitution passes (nested references resolve),
/// - `$${` is an escaped literal `${` (a `${` preceded by `$` is skipped,
///   then `$${` → `${` at the end),
/// - missing parameters substitute as `""`,
/// - an unterminated `${` leaves the remainder untouched (Java returns
///   `null` there; keeping the tail is the documented spike deviation).
#[must_use]
pub fn format_template(template: &str, params: &[(&str, &str)]) -> String {
    let mut text = template.to_owned();
    let mut depth = 100;
    while depth > 0 {
        depth -= 1;
        let Some(start) = find_placeholder(&text) else {
            break;
        };
        let close = match text[start + 2..].find('}') {
            Some(i) => start + 2 + i,
            None => break, // unterminated: keep remainder (see docs)
        };
        let name = &text[start + 2..close];
        let value = params
            .iter()
            .find(|(k, _)| *k == name)
            .map_or("", |(_, v)| *v);
        text.replace_range(start..=close, value);
    }
    text.replace("$${", "${")
}

/// Format an English catalog entry with `params`. `None` for unknown keys.
#[must_use]
pub fn format_en(key: &str, params: &[(&str, &str)]) -> Option<String> {
    lookup_en(key).map(|t| format_template(t, params))
}

/// Format a catalog entry for `locale` with `params`, following the same
/// requested → language → `en` fallback as [`lookup`]. `None` for unknown
/// keys.
#[must_use]
pub fn format_locale(locale: &str, key: &str, params: &[(&str, &str)]) -> Option<String> {
    lookup(locale, key).map(|t| format_template(t, params))
}

/// Format with this thread's current locale (English fallback). `None` for
/// unknown keys.
#[must_use]
pub fn format_current(key: &str, params: &[(&str, &str)]) -> Option<String> {
    lookup_current(key).map(|t| format_template(t, params))
}

/// Byte index of the next unescaped `${` (`$${` does not count), or `None`.
fn find_placeholder(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'$' && bytes[i + 1] == b'{' {
            if i > 0 && bytes[i - 1] == b'$' {
                // Escaped `$${`: skip past it (final replace turns it
                // into a literal `${`).
                i += 2;
                continue;
            }
            return Some(i);
        }
        i += 1;
    }
    None
}
