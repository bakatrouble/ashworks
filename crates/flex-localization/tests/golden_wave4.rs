//! Wave 4 goldens: long tail — `da`, `fi`, `nb`, `sv`.
//!
//! Same harness as waves 1–3 (shared compiler key + CLI-error parity key;
//! reference runs via `-Duser.language=<lang>` + `mxmlc_<locale>.jar`; see
//! `docs/workflow/spike-l10n.md` §CLI parity).

use flex_localization::{
    DA_BUNDLE_COUNT, DA_ENTRY_COUNT, FI_BUNDLE_COUNT, FI_ENTRY_COUNT, NB_BUNDLE_COUNT,
    NB_ENTRY_COUNT, SV_BUNDLE_COUNT, SV_ENTRY_COUNT, format_locale,
};

#[test]
fn wave4_catalog_sizes() {
    for (bundles, entries) in [
        (DA_BUNDLE_COUNT, DA_ENTRY_COUNT),
        (FI_BUNDLE_COUNT, FI_ENTRY_COUNT),
        (NB_BUNDLE_COUNT, NB_ENTRY_COUNT),
        (SV_BUNDLE_COUNT, SV_ENTRY_COUNT),
    ] {
        assert_eq!((bundles, entries), (13, 735));
    }
}

#[test]
fn golden_invalid_component_name_tail() {
    // Same key as the `en` golden.
    let params = [("name", "spark.components.Button")];
    let cases = [
        (
            "da",
            "Ugyldigt komponentnavn 'spark.components.Button': Komponentnavnet skal være et gyldigt ActionScript-klassenavn.",
        ),
        (
            "fi",
            "Virheellinen komponentin nimi spark.components.Button: komponentin nimen on oltava sallittu ActionScript-luokkanimi.",
        ),
        (
            "nb",
            r#"Ugyldig komponentnavn "spark.components.Button": komponentnavnet må være gyldig ActionScript-klassenavn."#,
        ),
        (
            "sv",
            r#"Ogiltigt komponentnamn "spark.components.Button": komponentnamnet måste vara ett giltigt ActionScript-klassnamn."#,
        ),
    ];
    for (locale, blessed) in cases {
        assert_eq!(
            format_locale(
                locale,
                "compiler.css.CssCompiler.InvalidComponentName",
                &params
            ),
            Some(blessed.to_owned()),
            "locale {locale}"
        );
    }
}

#[test]
fn cli_error_parity_unknown_variable_tail() {
    // Bodies of the reference `command line: …` stderr lines.
    let params = [("var", "bad-flag-xyz")];
    let cases = [
        ("da", "Konfigurationsvariablen 'bad-flag-xyz' er ukendt"),
        ("fi", "tuntematon määritysmuuttuja bad-flag-xyz"),
        ("nb", "ukjent konfigurasjonsvariabel bad-flag-xyz"),
        ("sv", "okänd konfigurationsvariabel 'bad-flag-xyz'"),
    ];
    for (locale, blessed) in cases {
        assert_eq!(
            format_locale(locale, "ConfigurationException.UnknownVariable", &params),
            Some(blessed.to_owned()),
            "locale {locale}"
        );
    }
    let levels = [
        ("da", "Fejl"),
        ("fi", "Virhe"),
        ("nb", "Feil"),
        ("sv", "Fel"),
    ];
    for (locale, blessed) in levels {
        assert_eq!(
            format_locale(locale, "compiler.util.AbstractLogger.Error", &[]),
            Some(blessed.to_owned()),
            "locale {locale}"
        );
    }
}
