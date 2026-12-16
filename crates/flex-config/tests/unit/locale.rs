//! FLEX-163 `compiler.locale` layering tests (split from `config.rs`
//! for the layout cap): expectations are the reference
//! `mxmlc`/`compc -dump-config` probe outcomes (4.16.1) folded by
//! `cfgLocale` (`CompilerConfiguration.java:1249-1252`) over the
//! `ConfigurationBuffer.storeValue` survivor list (`:291-315`).
//! Hermetic defaults pin `[en_US]` for the JVM-default layer.

use flex_config::{CliOverrides, FlexConfig, LocaleOccurrence, TokenContext};

fn tokens() -> TokenContext {
    TokenContext::new("/sdk/frameworks", "flex")
}

fn occ(append: bool, values: &[&str]) -> LocaleOccurrence {
    LocaleOccurrence {
        append,
        values: values
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
    }
}

fn locale_cli(occurrences: Vec<LocaleOccurrence>) -> CliOverrides {
    CliOverrides {
        locale: Some(occurrences),
        ..Default::default()
    }
}

fn locale_file(elements: &[&str]) -> String {
    use std::fmt::Write as _;
    let mut inner = String::new();
    for element in elements {
        let _ = write!(inner, "<locale-element>{element}</locale-element>");
    }
    format!("<flex-config><compiler><locale>{inner}</locale></compiler></flex-config>")
}

fn resolve_locales(files: &[String], cli: &CliOverrides) -> Vec<String> {
    let ctx = tokens();
    let refs: Vec<(&str, &TokenContext)> = files.iter().map(|f| (f.as_str(), &ctx)).collect();
    FlexConfig::resolve(&refs, cli)
        .unwrap()
        .compiler
        .locale
        .value
}

#[test]
fn locale_defaults_only() {
    assert_eq!(resolve_locales(&[], &CliOverrides::default()), ["en_US"]);
    // A file without `<locale>` keeps the defaults layer.
    let no_locale = "<flex-config><compiler></compiler></flex-config>".to_string();
    assert_eq!(
        resolve_locales(&[no_locale], &CliOverrides::default()),
        ["en_US"]
    );
}

#[test]
fn locale_file_plain_replaces_defaults() {
    let file = locale_file(&["fr_FR", "de_DE"]);
    assert_eq!(
        resolve_locales(&[file], &CliOverrides::default()),
        ["fr_FR", "de_DE"]
    );
}

#[test]
fn locale_file_repeated_elements_prepend_per_occurrence() {
    // Reference buffer [[fr_FR], [de_DE, es_ES]] -> effective
    // [de_DE, es_ES, fr_FR] (each commit prepends).
    let file = "<flex-config><compiler>\
                <locale><locale-element>fr_FR</locale-element></locale>\
                <locale><locale-element>de_DE</locale-element>\
                <locale-element>es_ES</locale-element></locale>\
                </compiler></flex-config>"
        .to_string();
    assert_eq!(
        resolve_locales(&[file], &CliOverrides::default()),
        ["de_DE", "es_ES", "fr_FR"]
    );
}

#[test]
fn locale_file_append_retains_lower_layers() {
    let append_file = "<flex-config><compiler><locale append=\"true\">\
                       <locale-element>fr_FR</locale-element></locale>\
                       </compiler></flex-config>"
        .to_string();
    assert_eq!(
        resolve_locales(&[append_file], &CliOverrides::default()),
        ["fr_FR", "en_US"]
    );
}

#[test]
fn locale_file_plain_then_append_and_append_then_plain() {
    // Plain then append: append prepends over the plain element.
    let plain_then_append = "<flex-config><compiler>\
        <locale><locale-element>fr_FR</locale-element></locale>\
        <locale append=\"true\"><locale-element>de_DE</locale-element></locale>\
        </compiler></flex-config>"
        .to_string();
    assert_eq!(
        resolve_locales(&[plain_then_append], &CliOverrides::default()),
        ["de_DE", "fr_FR"]
    );
    // Append then plain: the plain element discards everything below.
    let append_then_plain = "<flex-config><compiler>\
        <locale append=\"true\"><locale-element>fr_FR</locale-element></locale>\
        <locale><locale-element>de_DE</locale-element></locale>\
        </compiler></flex-config>"
        .to_string();
    assert_eq!(
        resolve_locales(&[append_then_plain], &CliOverrides::default()),
        ["de_DE"]
    );
}

#[test]
fn locale_two_files_plain_later_wins() {
    let a = locale_file(&["fr_FR", "de_DE"]);
    let b = locale_file(&["ja_JP"]);
    assert_eq!(
        resolve_locales(&[a.clone(), b], &CliOverrides::default()),
        ["ja_JP"]
    );
    assert_eq!(
        resolve_locales(&[locale_file(&["ja_JP"]), a], &CliOverrides::default()),
        ["fr_FR", "de_DE"]
    );
}

#[test]
fn locale_cli_plain_replaces_file_and_reverses_occurrences() {
    let file = locale_file(&["fr_FR", "de_DE"]);
    assert_eq!(
        resolve_locales(
            std::slice::from_ref(&file),
            &locale_cli(vec![occ(false, &["ja_JP"])])
        ),
        ["ja_JP"]
    );
    // Repeated plain occurrences: each commit prepends.
    assert_eq!(
        resolve_locales(
            std::slice::from_ref(&file),
            &locale_cli(vec![occ(false, &["ja_JP"]), occ(false, &["ko_KR"])]),
        ),
        ["ko_KR", "ja_JP"]
    );
    assert_eq!(
        resolve_locales(
            &[locale_file(&[])],
            &locale_cli(vec![
                occ(false, &["fr_FR", "de_DE"]),
                occ(false, &["ja_JP"]),
            ]),
        ),
        ["ja_JP", "fr_FR", "de_DE"]
    );
}

#[test]
fn locale_cli_append_prepends_retained_layers() {
    let file = locale_file(&["fr_FR", "de_DE"]);
    assert_eq!(
        resolve_locales(&[file], &locale_cli(vec![occ(true, &["ja_JP"])])),
        ["ja_JP", "fr_FR", "de_DE"]
    );
    // Append chain over defaults + file append: last append leads.
    let append_file = "<flex-config><compiler><locale append=\"true\">\
                       <locale-element>fr_FR</locale-element></locale>\
                       </compiler></flex-config>"
        .to_string();
    assert_eq!(
        resolve_locales(
            &[append_file],
            &locale_cli(vec![occ(true, &["ja_JP"]), occ(true, &["ko_KR"])]),
        ),
        ["ko_KR", "ja_JP", "fr_FR", "en_US"]
    );
}

#[test]
fn locale_cli_append_then_plain_discards() {
    let file = locale_file(&["fr_FR", "de_DE"]);
    assert_eq!(
        resolve_locales(
            &[file],
            &locale_cli(vec![occ(true, &["ja_JP"]), occ(false, &["es_ES"])]),
        ),
        ["es_ES"]
    );
}

#[test]
fn locale_cli_empty_occurrence_resets() {
    let file = locale_file(&["fr_FR", "de_DE"]);
    // `-locale=` over a file layer: no locales.
    assert_eq!(
        resolve_locales(
            std::slice::from_ref(&file),
            &locale_cli(vec![occ(false, &[])])
        ),
        Vec::<String>::new()
    );
    // Plain then empty: the clear wins.
    assert_eq!(
        resolve_locales(
            std::slice::from_ref(&file),
            &locale_cli(vec![occ(false, &["ja_JP"]), occ(false, &[])]),
        ),
        Vec::<String>::new()
    );
    // Empty then plain: only the later plain remains.
    assert_eq!(
        resolve_locales(
            &[file],
            &locale_cli(vec![occ(false, &[]), occ(false, &["ja_JP"])]),
        ),
        ["ja_JP"]
    );
}
