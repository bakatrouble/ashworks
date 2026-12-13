//! StyleDef embed emission order: Java HashMap bucket order over
//! prop names in the generated `_Styles` class (v16/v21 probes).

use flex_css::r#gen::{CodegenOptions, collect_embeds_from_sheet, emit_style_def_class};
use flex_css::parse_stylesheet;

#[test]
fn sized_bucket_order_separates_subset_collision_at_sheet_capacity() {
    // `k0`/`k70` collide in bucket 5 at cap16 (subset simulation
    // keeps insertion order) but separate at cap64; sizing by the
    // sheet total (40) flips the walk order (v05 mechanism).
    let keys = vec!["k0".to_string(), "k70".to_string()];
    assert_eq!(
        flex_css::java_hash::hashmap_iteration_order(&keys),
        vec![0, 1]
    );
    assert_eq!(
        flex_css::java_hash::hashmap_iteration_order_sized(&keys, 40),
        vec![1, 0]
    );
    // Sizing by the subset itself agrees with the plain simulation
    // on this pair (cap16 both ways).
    assert_eq!(
        flex_css::java_hash::hashmap_iteration_order_sized(&keys, 2),
        vec![0, 1]
    );
}

fn advanced_opts() -> CodegenOptions {
    CodegenOptions {
        advanced: true,
        allow_duplicate_default_style_declarations: false,
        module_name: "TestModule".to_string(),
        embed_total: 0,
    }
}

#[test]
fn style_def_class_bucket_orders_resolved_embeds() {
    // Pre-resolved embeds (the `_Styles` production shape): the emitted
    // embed vars follow Java HashMap bucket order over prop names, not
    // declaration order (v16/v21 trait-order probes).
    let sheet = parse_stylesheet(
        "Button { icon: Embed(source=\"a.png\", _resolvedSource=\"/x/a.png\"); }\n\
         ToggleButton { icon: Embed(source=\"b.jpg\", _resolvedSource=\"/x/b.jpg\"); }\n\
         .c75 { background-image: Embed(source=\"c.gif\", _resolvedSource=\"/x/c.gif\"); }\n\
         .c76 { background-image: Embed(source=\"d.gif\", _resolvedSource=\"/x/d.gif\"); }\n\
         .c77 { background-image: Embed(source=\"e.gif\", _resolvedSource=\"/x/e.gif\"); }\n\
         .c78 { background-image: Embed(source=\"f.gif\", _resolvedSource=\"/x/f.gif\"); }\n\
         .c79 { background-image: Embed(source=\"g.gif\", _resolvedSource=\"/x/g.gif\"); }\n\
         .c80 { background-image: Embed(source=\"h.gif\", _resolvedSource=\"/x/h.gif\"); }\n\
         .c81 { background-image: Embed(source=\"i.gif\", _resolvedSource=\"/x/i.gif\"); }\n\
         .c82 { background-image: Embed(source=\"j.gif\", _resolvedSource=\"/x/j.gif\"); }\n\
         .c83 { background-image: Embed(source=\"k.gif\", _resolvedSource=\"/x/k.gif\"); }\n\
         .c84 { background-image: Embed(source=\"l.gif\", _resolvedSource=\"/x/l.gif\"); }",
    );
    assert!(sheet.warnings.is_empty(), "{:?}", sheet.warnings);
    let collected = collect_embeds_from_sheet(&sheet, None);
    assert_eq!(collected.len(), 12, "{collected:?}");
    let keys: Vec<String> = collected.iter().map(|e| e.prop_name.clone()).collect();
    let class_keys: Vec<String> = keys.iter().map(|k| format!("_class{k}")).collect();
    let expected: Vec<String> = flex_css::java_hash::hashmap_iteration_order(&class_keys)
        .into_iter()
        .map(|i| keys[i].clone())
        .collect();
    assert_ne!(expected, keys, "probe names must reorder: {keys:?}");
    let out = emit_style_def_class("ButtonStyle", &sheet, &advanced_opts());
    let emitted: Vec<String> = out
        .code
        .lines()
        .filter_map(|line| line.trim().strip_prefix("private static var "))
        .filter_map(|rest| rest.strip_suffix(":Class;"))
        .map(str::to_string)
        .collect();
    assert_eq!(emitted, expected, "{}", out.code);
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
