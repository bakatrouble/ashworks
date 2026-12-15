//! MXML `@Embed(...)` attribute carriers (`AbstractBuilder.embed` /
//! `AtEmbed.create` / `ImplementationGenerator.generateEmbeds`).

use flex_mxml::r#gen::{GenOptions, generate};
use flex_mxml::parse;

#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helper: fixtures are known-valid"
)]
fn gen_with(source: &str, opts: &GenOptions) -> String {
    let doc = parse(source).unwrap();
    generate(&doc, opts).unwrap().code
}

const APP: &str = "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">";

#[test]
fn embed_attribute_emits_carrier_and_reads_identifier() {
    // Java: `AbstractBuilder.embed` registers an `AtEmbed` on the
    // document; `generateEmbeds` (`ImplementationGenerator.java:1585-1615`)
    // emits `[Embed(...)] private var <mangled>:Class;`; the assignment
    // reads that identifier (`ValueInitializer.java:1441-1443`).
    let source =
        format!("{APP}<s:BitmapImage source=\"@Embed(source='assets/pic.jpg')\"/></s:Application>");
    let opts = GenOptions::new("", "Main");
    let code = gen_with(&source, &opts);
    assert!(
        code.contains("temp.source = _embed_mxml_assets_pic_jpg_"),
        "{code}"
    );
    assert!(
        code.contains("[Embed(source=\"assets/pic.jpg\")]"),
        "{code}"
    );
    let prop = code
        .lines()
        .find_map(|l| l.trim().strip_prefix("private var _embed_mxml_"))
        .and_then(|l| l.split_once(':'))
        .map(|(p, _)| format!("_embed_mxml_{p}"))
        .expect("carrier declaration");
    assert!(
        code.contains(&format!("private var {prop}:Class;")),
        "{code}"
    );
}

#[test]
fn embed_string_lvalue_uses_s_suffix_and_string_type() {
    // `strType = type.isAssignableTo(stringType)` (`AbstractBuilder.
    // java:172`; `AtEmbed.java:117-120`): String carriers append `_s`
    // and declare `:String`.
    let source = format!("{APP}<s:Label text=\"@Embed(source='x.png')\"/></s:Application>");
    let mut opts = GenOptions::new("", "Main");
    // Minimal type table is unnecessary when the lvalue has no model:
    // fall back to an explicit model-free check below with a stub.
    opts.component_model = Some(std::sync::Arc::new(TextLabel));
    let code = gen_with(&source, &opts);
    assert!(
        code.contains("temp.text = _embed_mxml_x_png_s_"),
        "String lvalue must carry the _s suffix:\n{code}"
    );
    assert!(code.contains(":String;"), "{code}");
}

#[test]
fn embed_mangled_name_hashes_args_and_resolved_file() {
    // Java `AtEmbed.createMangledName` (`AtEmbed.java:353-398`):
    // `attrs.hashCode()` xor `resolvedFile.hashCode()` where the file
    // hash is `java.lang.String.hashCode()` of the canonical path.
    let dir = std::env::temp_dir().join(format!(
        "flex_mxml_attr_embed_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let img = dir.join("basicImage.jpg");
    std::fs::write(&img, b"not-a-real-jpeg").unwrap();
    let doc = dir.join("Main.mxml");
    let source =
        format!("{APP}<s:BitmapImage source=\"@Embed(source='basicImage.jpg')\"/></s:Application>");
    let opts = GenOptions::new("", "Main").with_embed_base(&doc.to_string_lossy());
    let code = gen_with(&source, &opts);
    let canonical = std::fs::canonicalize(&img)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let attrs = flex_css::java_hash::attrs_hash(&[("source", "basicImage.jpg")]);
    let hash = attrs ^ flex_css::java_hash::java_string_hash(&canonical);
    let expected = flex_css::java_hash::create_mangled_name("_embed_mxml_basicImage_jpg", hash);
    assert!(
        code.contains(&format!("private var {expected}:Class;")),
        "expected {expected}:\n{code}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Stub component model naming `text` as a String property.
#[derive(Debug)]
struct TextLabel;

impl flex_mxml::r#gen::ComponentModel for TextLabel {
    fn class_exists(&self, _qname: &str) -> bool {
        true
    }

    fn component_info(&self, _qname: &str) -> Option<flex_mxml::r#gen::ComponentInfo> {
        let mut info = flex_mxml::r#gen::ComponentInfo::default();
        info.properties.insert(
            "text".into(),
            flex_mxml::r#gen::PropertyInfo {
                type_name: Some("String".into()),
                writable: true,
                ..Default::default()
            },
        );
        Some(info)
    }
}
