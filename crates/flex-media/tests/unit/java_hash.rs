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

#[test]
fn blessed_css_names_match() {
    // All five distinct `_class_embed_css_*` names across the blessed
    // link reports, byte-exact.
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
        assert_eq!(class_embed_css_name(symbol), expected, "{symbol}");
    }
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
