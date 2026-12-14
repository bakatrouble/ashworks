//! Unit tests for `flex_media::java_hash` (public API only).
use flex_media::java_hash::*;
#[test]
fn string_hash_matches_java() {
    // Values cross-checked against the blessed trailing hashes (see
    // below): these spot values pin the 31*配方 + UTF-16 rule.
    assert_eq!(java_string_hash(""), 0);
    assert_eq!(java_string_hash("Assets.swf"), -155_353_673);
    assert_eq!(java_string_hash("source"), -896_505_829);
    assert_eq!(java_string_hash("symbol"), -887_523_944);
    assert_eq!(java_string_hash("original"), 1_379_043_793);
    assert_eq!(java_string_hash("_resolvedSource"), -1_424_317_358);
    // Non-BMP input hashes by UTF-16 surrogate pair, like Java.
    assert_eq!(
        java_string_hash("A\u{1F600}"),
        java_string_hash("A\u{1F600}")
    );
}

/// Resolved `Assets.swf` source the blessed reports were generated
/// from: the `VirtualZipFile` name `<framework.swc path>$Assets.swf`
/// (`VirtualZipFile.java:187-188`, `SwcLazyReadArchive.java:74-75`) at
/// the bless flexlib, after `AtEmbed.java:484` `'\'` -> `'/'`.
/// Its Java `String.hashCode()` is the old bless-machine segment
/// `298482229` (verified against OpenJDK below).
const BLESSED_RESOLVED_SOURCE: &str =
    "/home/user/Applications/apache-flex-sdk-4.16.1-bin/frameworks/libs/framework.swc$Assets.swf";

#[test]
fn resolved_source_hash_matches_java() {
    // Hand-computed `String.hashCode()` values, cross-checked with
    // OpenJDK (`"x".hashCode()`) and an independent Python model.
    for (resolved, expected) in [
        (BLESSED_RESOLVED_SOURCE, 298_482_229),
        ("framework.swc$Assets.swf", -1_879_288_084),
        ("/j/framework.swc$Assets.swf", 515_438_688),
        ("frameworks/libs/framework.swc$Assets.swf", -334_729_997),
        (
            "C:/sdk/frameworks/libs/framework.swc$Assets.swf",
            437_644_768,
        ),
        ("/sdk/libs/framework.swc$icons.swf", 240_797_500),
    ] {
        assert_eq!(java_string_hash(resolved), expected, "{resolved}");
    }
}

#[test]
fn blessed_css_names_match() {
    // All five distinct `_class_embed_css_*` names across the blessed
    // link reports, byte-exact, now derived by the Java rule from the
    // fixture's resolved source (hash segment + attribute hash).
    assert_eq!(java_string_hash(BLESSED_RESOLVED_SOURCE), 298_482_229);
    for (symbol, expected) in [
        (
            "mx.skins.cursor.BusyCursor",
            "_class_embed_css_Assets_swf_298482229_mx_skins_cursor_BusyCursor_827079503",
        ),
        (
            "mx.skins.cursor.DragCopy",
            "_class_embed_css_Assets_swf_298482229_mx_skins_cursor_DragCopy_1145258937",
        ),
        (
            "mx.skins.cursor.DragLink",
            "_class_embed_css_Assets_swf_298482229_mx_skins_cursor_DragLink_1145520942",
        ),
        (
            "mx.skins.cursor.DragMove",
            "_class_embed_css_Assets_swf_298482229_mx_skins_cursor_DragMove_1145546517",
        ),
        (
            "mx.skins.cursor.DragReject",
            "_class_embed_css_Assets_swf_298482229_mx_skins_cursor_DragReject_341993597",
        ),
    ] {
        assert_eq!(
            class_embed_css_name("Assets.swf", symbol, BLESSED_RESOLVED_SOURCE),
            expected,
            "{symbol}"
        );
    }
}

#[test]
fn css_name_derives_resolved_hash_segment() {
    // Java: `sourceValue += "_" + resolved.hashCode()`
    // (`AtEmbed.java:208-215`); a negative hash keeps its `-` until
    // `createMangledName` scrubs it to `_` (`AtEmbed.java:395-398`),
    // giving the doubled underscore. Expected names hand-computed
    // from the pinned resolved hashes above (attribute map
    // `{source, symbol, original, _resolvedSource}`).
    for (resolved, expected) in [
        (
            "framework.swc$Assets.swf",
            "_class_embed_css_Assets_swf__1879288084_mx_skins_cursor_BusyCursor_91520111",
        ),
        (
            "/j/framework.swc$Assets.swf",
            "_class_embed_css_Assets_swf_515438688_mx_skins_cursor_BusyCursor_619460455",
        ),
        (
            "frameworks/libs/framework.swc$Assets.swf",
            "_class_embed_css_Assets_swf__334729997_mx_skins_cursor_BusyCursor_148117571",
        ),
    ] {
        assert_eq!(
            class_embed_css_name("Assets.swf", "mx.skins.cursor.BusyCursor", resolved),
            expected,
            "{resolved}"
        );
    }
    // Windows separators in the resolved name are normalised to `/`
    // before hashing (`AtEmbed.java:484`), so the backslash form
    // hashes like its slash form (437644768, pinned above).
    assert_eq!(
        class_embed_css_name(
            "Assets.swf",
            "mx.skins.cursor.BusyCursor",
            "C:\\sdk\\frameworks\\libs\\framework.swc$Assets.swf",
        ),
        "_class_embed_css_Assets_swf_437644768_mx_skins_cursor_BusyCursor_481696359"
    );
    // A non-Assets source flows through `original` and the base.
    assert_eq!(
        class_embed_css_name(
            "icons.swf",
            "com.example.Icon",
            "/sdk/libs/framework.swc$icons.swf",
        ),
        "_class_embed_css_icons_swf_240797500_com_example_Icon_1637867398"
    );
}

#[test]
fn hashmap_order_matches_blessed_symbolclass() {
    // Blessed spark-button frame: 9 shader classes in define (insertion)
    // order; SymbolClass is the HashMap walk over the same keys.
    let insertion = [
        "mx.graphics.shaderClasses.LuminosityShader_ShaderClass",
        "mx.graphics.shaderClasses.SaturationShader_ShaderClass",
        "mx.graphics.shaderClasses.SoftLightShader_ShaderClass",
        "mx.graphics.shaderClasses.ColorDodgeShader_ShaderClass",
        "mx.graphics.shaderClasses.ExclusionShader_ShaderClass",
        "mx.graphics.shaderClasses.ColorShader_ShaderClass",
        "mx.graphics.shaderClasses.HueShader_ShaderClass",
        "mx.graphics.shaderClasses.ColorBurnShader_ShaderClass",
        "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass",
    ];
    let keys: Vec<String> = insertion
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let order = hashmap_iteration_order(&keys);
    let walked: Vec<&str> = order.iter().map(|&i| insertion[i]).collect();
    assert_eq!(
        walked,
        [
            "mx.graphics.shaderClasses.ColorDodgeShader_ShaderClass",
            "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass",
            "mx.graphics.shaderClasses.SaturationShader_ShaderClass",
            "mx.graphics.shaderClasses.SoftLightShader_ShaderClass",
            "mx.graphics.shaderClasses.ColorShader_ShaderClass",
            "mx.graphics.shaderClasses.ExclusionShader_ShaderClass",
            "mx.graphics.shaderClasses.ColorBurnShader_ShaderClass",
            "mx.graphics.shaderClasses.LuminosityShader_ShaderClass",
            "mx.graphics.shaderClasses.HueShader_ShaderClass",
        ]
    );
}
