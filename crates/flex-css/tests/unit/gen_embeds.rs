//! StyleDef embed emission order: first-seen order of prop names
//! in the generated `_Styles` class.

use flex_css::r#gen::{CodegenOptions, collect_embeds_from_sheet, emit_style_def_class};
use flex_css::parse_stylesheet;

fn advanced_opts() -> CodegenOptions {
    CodegenOptions {
        advanced: true,
        allow_duplicate_default_style_declarations: false,
        module_name: "TestModule".to_string(),
    }
}

#[test]
fn style_def_class_declares_resolved_embeds_in_first_seen_order() {
    // Pre-resolved embeds (the `_Styles` production shape): the emitted
    // embed vars follow first-seen order (phase-out of the former
    // Java `HashSet<AtEmbed>` bucket-order emulation). Each var is
    // initialized independently, so declaration order only fixes
    // trait slots.
    let sheet = parse_stylesheet(
        "Button { icon: Embed(source=\"a.png\", _resolvedSource=\"/x/a.png\"); }\n\
         ToggleButton { icon: Embed(source=\"b.jpg\", _resolvedSource=\"/x/b.jpg\"); }\n\
         .c75 { background-image: Embed(source=\"c.gif\", _resolvedSource=\"/x/c.gif\"); }\n\
         .c76 { background-image: Embed(source=\"d.gif\", _resolvedSource=\"/x/d.gif\"); }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let collected = collect_embeds_from_sheet(&sheet, None);
    assert_eq!(collected.len(), 4, "{collected:?}");
    let keys: Vec<String> = collected.iter().map(|e| e.prop_name.clone()).collect();
    let out = emit_style_def_class("ButtonStyle", &sheet, &advanced_opts());
    let emitted: Vec<String> = out
        .code
        .lines()
        .filter_map(|line| line.trim().strip_prefix("private static var "))
        .filter_map(|rest| rest.strip_suffix(":Class;"))
        .map(str::to_string)
        .collect();
    assert_eq!(emitted, keys, "{}", out.code);
}

/// Java `String.hashCode()` over UTF-16 code units, wrapping `i32`
/// (used by `AtEmbed.createResolved` at AtEmbed.java:213).
fn java_hash(s: &str) -> i32 {
    s.encode_utf16()
        .fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(i32::from(u)))
}

#[test]
fn declaration_embed_names_follow_java_mangling_rule() {
    // `AtEmbed.createResolved` appends the signed `String.hashCode()` of
    // the absolute resolved source to the source value (AtEmbed.java:213),
    // then `createMangledName` scrubs every non-alphanumeric to '_' and
    // appends `Math.abs(attrs.hashCode())` (AtEmbed.java:218, 395-397).
    // Derive the expectation from that rule on a synthetic root instead
    // of pinning a measured reference name.
    let root = "/synthetic/theme";
    let sheet = parse_stylesheet(
        "@namespace s \"library://ns.adobe.com/flex/spark\";\n\
         s|Button { icon: Embed(\"alpha.png\"); }\n\
         s|ToggleButton { icon: Embed(source=\"beta.jpg\"); }\n\
         .c75 { background-image: Embed(\"gamma.gif\"); }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let names: Vec<String> = collect_embeds_from_sheet(&sheet, Some(root))
        .iter()
        .map(|e| e.prop_name.clone())
        .collect();
    let expected: Vec<String> = ["alpha.png", "beta.jpg", "gamma.gif"]
        .iter()
        .map(|src| {
            let resolved = format!("{root}/{src}");
            let mut attrs = 0i32;
            for (key, value) in [
                ("original", *src),
                ("_resolvedSource", resolved.as_str()),
                ("source", resolved.as_str()),
            ] {
                attrs = attrs.wrapping_add(java_hash(key) ^ java_hash(value));
            }
            let abs = if attrs == i32::MIN {
                attrs
            } else {
                attrs.abs()
            };
            let base = format!("_embed_css_{src}_{}_{abs}", java_hash(&resolved));
            base.chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect()
        })
        .collect();
    assert_eq!(names, expected);
    assert!(
        names
            .iter()
            .all(|n| n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')),
        "mangled names use only legal id chars: {names:?}"
    );
}
