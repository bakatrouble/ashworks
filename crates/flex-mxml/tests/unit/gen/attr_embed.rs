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
        code.contains(&format!("private var {prop}: Class;")),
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
    assert!(code.contains(": String;"), "{code}");
}

#[test]
fn embed_mangled_name_hashes_args_only() {
    // Java `AtEmbed.createMangledName` (`AtEmbed.java:353-398`) XORs
    // `attrs.hashCode()` with the resolved file's canonical-path hash
    // (`AtEmbed.java:362-370`). The port drops the resolved-file term
    // (FLEX-167): it adds no within-document discrimination beyond the
    // source string already in the carrier base, and its suffix is
    // downstream-masked (golden-harness `EMBED-MANGLED-HASH`) precisely
    // because the Java term is bless-machine-specific. The suffix is
    // therefore `attrs.hashCode()` alone, with or without an embed base.
    let dir = std::env::temp_dir().join(format!(
        "flex_mxml_attr_embed_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("basicImage.jpg"), b"not-a-real-jpeg").unwrap();
    let doc = dir.join("Main.mxml");
    let source =
        format!("{APP}<s:BitmapImage source=\"@Embed(source='basicImage.jpg')\"/></s:Application>");
    let opts = GenOptions::new("", "Main").with_embed_base(&doc.to_string_lossy());
    let code = gen_with(&source, &opts);
    let hash = flex_css::name_hash::attrs_hash(&[("source", "basicImage.jpg")]);
    let expected = flex_css::name_hash::create_mangled_name("_embed_mxml_basicImage_jpg", hash);
    assert!(
        code.contains(&format!("private var {expected}: Class;")),
        "expected {expected}:\n{code}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn embed_in_model_leaf_and_object_literals_emits_class_carrier() {
    // Java: dynamic `Object`-typed values take the same at-function
    // arm (`TextParser.java:201-208,1007-1012` →
    // `AbstractBuilder.embed`, `AbstractBuilder.java:171-188`); the
    // lvalue type is `Object` (model graph,
    // `AnonymousObjectGraphBuilder.java:67`, attributes via
    // `processDynamicPropertyText`, `AbstractBuilder.java:420`), so
    // `strType` is false (`AbstractBuilder.java:173`) — a `:Class`
    // carrier with no `_s` suffix.
    let head = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
                xmlns:s=\"library://ns.adobe.com/flex/spark\">";
    let model = format!(
        "{head}<fx:Declarations><fx:Model id=\"m\"><data>\
         <pic>@Embed(source='assets/pic.jpg')</pic>\
         <n1 kind=\"@Embed(source='k.png')\"><v>x</v></n1>\
         </data></fx:Model></fx:Declarations></s:Application>"
    );
    let code = gen_with(&model, &GenOptions::new("", "Main"));
    assert!(
        code.contains("temp.pic = _embed_mxml_assets_pic_jpg_"),
        "model text leaf must read the carrier:\n{code}"
    );
    assert!(
        code.contains("temp.kind = _embed_mxml_k_png_"),
        "model attribute must read the carrier:\n{code}"
    );
    assert!(
        code.contains("[Embed(source=\"assets/pic.jpg\")]")
            && code.contains("private var _embed_mxml_assets_pic_jpg_"),
        "{code}"
    );
    assert!(
        !code.contains("_s_"),
        "Object lvalues carry no _s suffix:\n{code}"
    );

    let object = format!(
        "{head}<fx:Declarations>\
         <fx:Object id=\"o\" pic=\"@Embed(source='p.jpg')\">\
         <label>@Embed(source='assets/pic.jpg')</label>\
         </fx:Object></fx:Declarations></s:Application>"
    );
    let code = gen_with(&object, &GenOptions::new("", "Main"));
    assert!(
        code.contains("pic: _embed_mxml_p_jpg_"),
        "fx:Object attribute must read the carrier:\n{code}"
    );
    assert!(
        code.contains("label: _embed_mxml_assets_pic_jpg_"),
        "fx:Object text child must read the carrier:\n{code}"
    );
}

#[test]
fn splash_embed_carrier_renders_loader_static_var() {
    // Java: `DocumentBuilder.generateLoaderInfo` registers the
    // splash `@Embed` as a loader-class embed var
    // (`DocumentBuilder.java:1304-1324`); `AtEmbed.codegenEmbedVar`
    // (`AtEmbed.java:127-133`) is a `private static var …:Class;`
    // (the loader-path `create` passes `strType=false`,
    // `AtEmbed.java:218-220`).
    let carrier = flex_mxml::r#gen::parse_splash_embed("@Embed(source='assets/pic.jpg')", None)
        .expect("splash carrier");
    let var = genco_as3::FormatOptions::default()
        .format_file(&carrier.codegen_embed_var())
        .unwrap();
    assert!(var.contains("[Embed(source=\"assets/pic.jpg\")]"), "{var}");
    assert!(
        var.contains(&format!("private static var {}:Class;", carrier.prop)),
        "{var}"
    );
    assert!(
        flex_mxml::r#gen::parse_splash_embed("com.example.Splash", None).is_none(),
        "class-valued splash is not an embed carrier"
    );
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
