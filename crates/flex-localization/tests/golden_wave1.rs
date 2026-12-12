//! Wave 1 goldens: `de` + `ja` CLI-error bundles (`Mxmlc`, `Compc`,
//! `ConfigurationException`) plus the shared compiler key.
//!
//! Reference parity: each `UnknownVariable` blessed literal below is the
//! message body of the reference binary-SDK run
//! (`docs/workflow/spike-l10n.md` §CLI parity):
//! ```sh
//! export FLEX_HOME=/home/user/Applications/apache-flex-sdk-4.16.1-bin
//! java -Duser.language=de -Duser.country=DE -Xmx384m \
//!   -cp "$FLEX_HOME/lib/mxmlc.jar:$FLEX_HOME/lib/mxmlc_de.jar" \
//!   flex2.tools.Mxmlc +flexlib="$FLEX_HOME/frameworks" -bad-flag-xyz
//! # → command line: Fehler: unbekannte Konfigurationsvariable 'bad-flag-xyz'
//! ```
//! (`ja`: `-Duser.language=ja -Duser.country=JP` + `mxmlc_ja.jar`.)

use flex_localization::{
    DE_BUNDLE_COUNT, DE_ENTRY_COUNT, JA_BUNDLE_COUNT, JA_ENTRY_COUNT, format_locale,
};

#[test]
fn wave1_catalog_sizes() {
    // 13 fully-translated bundles each; the 5 en-only entries
    // (`extensions` × 4 + `OEMException` × 1) never ship in locales.
    assert_eq!((DE_BUNDLE_COUNT, DE_ENTRY_COUNT), (13, 735));
    assert_eq!((JA_BUNDLE_COUNT, JA_ENTRY_COUNT), (13, 735));
}

#[test]
fn golden_invalid_component_name_de_ja() {
    // Same key as the `en` golden (`tests/golden_en.rs`).
    let params = [("name", "spark.components.Button")];
    assert_eq!(
        format_locale("de", "compiler.css.CssCompiler.InvalidComponentName", &params),
        Some(r"Ungültiger Komponentenname „spark.components.Button“: Der Komponentenname muss ein gültiger ActionScript-Klassenname sein.".to_owned())
    );
    assert_eq!(
        format_locale("ja", "compiler.css.CssCompiler.InvalidComponentName", &params),
        Some("無効なコンポーネント名 'spark.components.Button' : コンポーネント名は正しい ActionScript クラス名である必要があります。".to_owned())
    );
}

#[test]
fn cli_error_parity_unknown_variable_de_ja() {
    // Bodies of the reference `command line: …` stderr lines above.
    let params = [("var", "bad-flag-xyz")];
    assert_eq!(
        format_locale("de", "ConfigurationException.UnknownVariable", &params),
        Some("unbekannte Konfigurationsvariable 'bad-flag-xyz'".to_owned())
    );
    assert_eq!(
        format_locale("ja", "ConfigurationException.UnknownVariable", &params),
        Some("不明な設定変数 'bad-flag-xyz' です".to_owned())
    );
    // Logger level names ride the same catalogs (`compiler` bundle), and
    // match the reference `Fehler:` / `エラー:` infixes.
    assert_eq!(
        format_locale("de", "compiler.util.AbstractLogger.Error", &[]),
        Some("Fehler".to_owned())
    );
    assert_eq!(
        format_locale("ja", "compiler.util.AbstractLogger.Error", &[]),
        Some("エラー".to_owned())
    );
}

#[test]
fn golden_mxmlc_compc_no_update_de_ja() {
    assert_eq!(
        format_locale("de", "Mxmlc.NoUpdateMessage", &[("name", "app.swf")]),
        Some("app.swf ist auf dem aktuellen Stand und muss nicht neu erstellt werden.".to_owned())
    );
    assert_eq!(
        format_locale("ja", "Mxmlc.NoUpdateMessage", &[("name", "app.swf")]),
        Some("app.swf は最新です。リビルドする必要はありません。".to_owned())
    );
    assert_eq!(
        format_locale("de", "Compc.NoUpdateMessage", &[("name", "lib.swc")]),
        Some("lib.swc ist auf dem aktuellen Stand und muss nicht neu erstellt werden.".to_owned())
    );
    assert_eq!(
        format_locale("ja", "Compc.NoUpdateMessage", &[("name", "lib.swc")]),
        Some("lib.swc は最新です。リビルドする必要はありません。".to_owned())
    );
}
