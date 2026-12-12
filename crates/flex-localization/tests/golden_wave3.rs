//! Wave 3 goldens: CJK + Cyrillic — `ko`, `zh_CN`, `zh_TW`, `ru`.
//!
//! Focus: `css`, `Linker`/`LinkerException`, `SwcException` (validates
//! `format_template` nested-`${}` passes and `$${` escaping on non-Latin
//! text), plus the shared compiler key and the CLI-error parity key (same
//! reference-run method as wave 1: `-Duser.language=<lang>` +
//! `mxmlc_<locale>.jar`; see `docs/workflow/spike-l10n.md` §CLI parity).

use flex_localization::{
    KO_BUNDLE_COUNT, KO_ENTRY_COUNT, RU_BUNDLE_COUNT, RU_ENTRY_COUNT, ZH_CN_BUNDLE_COUNT,
    ZH_CN_ENTRY_COUNT, ZH_TW_BUNDLE_COUNT, ZH_TW_ENTRY_COUNT, format_locale,
};

#[test]
fn wave3_catalog_sizes() {
    for (bundles, entries) in [
        (KO_BUNDLE_COUNT, KO_ENTRY_COUNT),
        (ZH_CN_BUNDLE_COUNT, ZH_CN_ENTRY_COUNT),
        (ZH_TW_BUNDLE_COUNT, ZH_TW_ENTRY_COUNT),
        (RU_BUNDLE_COUNT, RU_ENTRY_COUNT),
    ] {
        assert_eq!((bundles, entries), (13, 735));
    }
}

#[test]
fn golden_invalid_component_name_cjk_cyrillic() {
    // Same key as the `en` golden.
    let params = [("name", "spark.components.Button")];
    let cases = [
        (
            "ko",
            "spark.components.Button'은 잘못된 구성 요소입니다. 구성 요소 이름은 문법에 맞는 ActionScript 클래스 이름이어야 합니다.",
        ),
        (
            "zh_CN",
            "组件名称“spark.components.Button”无效: 组件名称必须是合法的 ActionScript 类名称。",
        ),
        (
            "zh_TW",
            "無效的元件名稱「spark.components.Button」: 元件名稱必須是合法的 ActionScript 類別名稱。",
        ),
        (
            "ru",
            r#"Недопустимое имя компонента "spark.components.Button": имя компонента должно быть допустимым именем класса ActionScript."#,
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
fn cli_error_parity_unknown_variable_cjk_cyrillic() {
    // Bodies of the reference `command line: …` stderr lines.
    let params = [("var", "bad-flag-xyz")];
    let cases = [
        ("ko", "bad-flag-xyz'은(는) 알 수 없는 구성 변수입니다."),
        ("zh_CN", "配置变量“bad-flag-xyz”未知"),
        ("zh_TW", "不詳的組態變數“bad-flag-xyz”"),
        (
            "ru",
            r#"Неизвестная переменная конфигурации "bad-flag-xyz""#,
        ),
    ];
    for (locale, blessed) in cases {
        assert_eq!(
            format_locale(locale, "ConfigurationException.UnknownVariable", &params),
            Some(blessed.to_owned()),
            "locale {locale}"
        );
    }
    let levels = [
        ("ko", "오류"),
        ("zh_CN", "错误"),
        ("zh_TW", "錯誤"),
        ("ru", "Ошибка"),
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
fn golden_linker_swc_cjk_cyrillic() {
    let swc = [("location", "libs/foo.swc")];
    let swc_cases = [
        ("ko", "SWC libs/foo.swc을(를) 불러올 수 없습니다."),
        ("zh_CN", "无法加载 SWC libs/foo.swc"),
        ("zh_TW", "無法裝載 SWC libs/foo.swc"),
        ("ru", "Невозможно загрузить SWC libs/foo.swc"),
    ];
    for (locale, blessed) in swc_cases {
        assert_eq!(
            format_locale(locale, "SwcException.SwcNotLoaded", &swc),
            Some(blessed.to_owned()),
            "locale {locale}"
        );
    }
    let sym = [("symbol", "foo")];
    let sym_cases = [
        ("ko", "foo'이(가) 정의되지 않았습니다."),
        ("zh_CN", "未定义“foo”。"),
        ("zh_TW", "未定義“foo”。"),
        ("ru", "foo не определен."),
    ];
    for (locale, blessed) in sym_cases {
        assert_eq!(
            format_locale(locale, "LinkerException.UndefinedSymbolException", &sym),
            Some(blessed.to_owned()),
            "locale {locale}"
        );
    }
}
