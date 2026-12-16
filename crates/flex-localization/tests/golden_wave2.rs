//! Wave 2 goldens: Romance core — `fr`, `es`, `it`, `pt`, `nl`.
//!
//! Focus: the 400-key `compiler` core bundle, whose Romance group shares
//! `${…}` shapes (good substitution regression coverage), plus the shared
//! compiler key and the CLI-error parity key (same reference-run method as
//! wave 1: `-Duser.language=<lang>` + `mxmlc_<locale>.jar` on the
//! class path; see `docs/workflow/spike-l10n.md` §CLI parity).

use flex_localization::{
    ES_BUNDLE_COUNT, ES_ENTRY_COUNT, FR_BUNDLE_COUNT, FR_ENTRY_COUNT, IT_BUNDLE_COUNT,
    IT_ENTRY_COUNT, NL_BUNDLE_COUNT, NL_ENTRY_COUNT, PT_BUNDLE_COUNT, PT_ENTRY_COUNT,
    format_locale,
};

#[test]
fn wave2_catalog_sizes() {
    for (bundles, entries) in [
        (FR_BUNDLE_COUNT, FR_ENTRY_COUNT),
        (ES_BUNDLE_COUNT, ES_ENTRY_COUNT),
        (IT_BUNDLE_COUNT, IT_ENTRY_COUNT),
        (PT_BUNDLE_COUNT, PT_ENTRY_COUNT),
        (NL_BUNDLE_COUNT, NL_ENTRY_COUNT),
    ] {
        assert_eq!((bundles, entries), (13, 735));
    }
}

#[test]
fn golden_invalid_component_name_romance() {
    // Same key as the `en` golden.
    let params = [("name", "spark.components.Button")];
    let cases = [
        (
            "fr",
            "Nom de composant 'spark.components.Button' incorrect : il doit s'agir d'un nom de classe ActionScript valable.",
        ),
        (
            "es",
            "Nombre de componente 'spark.components.Button' no válido: el nombre del componente debe ser un nombre de clase ActionScript válido.",
        ),
        (
            "it",
            r#"Nome "spark.components.Button" del componente non valido: è necessario che tale nome sia conforme ai nomi di classe ActionScript."#,
        ),
        (
            "pt",
            "Nome de componente inválido 'spark.components.Button': o nome do componente deve ser um nome de classe ActionScript legal.",
        ),
        (
            "nl",
            "Ongeldige componentnaam 'spark.components.Button': componentnaam moet geldige ActionScript-klassenaam zijn.",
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
fn cli_error_parity_unknown_variable_romance() {
    // Bodies of the reference `command line: …` stderr lines.
    let params = [("var", "bad-flag-xyz")];
    let cases = [
        ("fr", "variable de configuration bad-flag-xyz inconnue"),
        ("es", "variable de configuración ‘bad-flag-xyz’ desconocida"),
        (
            "it",
            "variabile di configurazione sconosciuta 'bad-flag-xyz'",
        ),
        ("pt", "variável de configuração 'bad-flag-xyz' desconhecida"),
        ("nl", "onbekende configuratievariabele 'bad-flag-xyz'"),
    ];
    for (locale, blessed) in cases {
        assert_eq!(
            format_locale(locale, "ConfigurationException.UnknownVariable", &params),
            Some(blessed.to_owned()),
            "locale {locale}"
        );
    }
    // Level-name infixes observed on the reference lines.
    let levels = [
        ("fr", "Erreur"),
        ("es", "Error"),
        ("it", "Errore"),
        ("pt", "Erro"),
        ("nl", "Fout"),
    ];
    for (locale, blessed) in levels {
        assert_eq!(
            format_locale(locale, "compiler.util.AbstractLogger.Error", &[]),
            Some(blessed.to_owned()),
            "locale {locale}"
        );
    }
}

#[test]
fn golden_compiler_core_substitution_romance() {
    // Two-parameter message: exercises nested-`${}` substitution passes.
    let params = [("bundleName", "core"), ("locale", "xx")];
    let cases = [
        (
            "fr",
            "Impossible de résoudre l'ensemble de ressources \"core\" pour le paramètre régional \"xx\".",
        ),
        (
            "es",
            "No se puede resolver el paquete de recursos \"core\" para la configuración regional \"xx\".",
        ),
        (
            "it",
            "Impossibile risolvere il gruppo di risorse \"core\" per le impostazioni internazionali \"xx\".",
        ),
        (
            "pt",
            "Não foi possível resolver o pacote de recursos \"core\" para o local \"xx\".",
        ),
        (
            "nl",
            "Kan resourcebundel \"core\" niet omzetten voor landinstelling \"xx\".",
        ),
    ];
    for (locale, blessed) in cases {
        assert_eq!(
            format_locale(
                locale,
                "compiler.CompilerAPI.UnableToResolveResourceBundleForLocale",
                &params
            ),
            Some(blessed.to_owned()),
            "locale {locale}"
        );
    }
}
