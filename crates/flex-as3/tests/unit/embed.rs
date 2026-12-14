//! Embed fixtures through the public pass entry points.

use crate::helpers::types_of;
use flex_as3::ast::render;
use flex_as3::embed::EmbedExtension;
use flex_as3::passes::Extension;
use flex_as3::passes::Level;

#[test]
fn fixture_embed_class_var_rewrite() {
    use crate::fixtures::embed;
    let mut p = embed::icon_class();
    let before = render(&p);
    let types = types_of(&p);
    let mut ext = EmbedExtension::new();
    assert!(ext.parse1(&mut p, &types).is_empty());
    assert!(ext.parse2(&mut p, &types).is_empty(), "{:?}", ext.assets);
    assert_eq!(ext.assets.len(), 1);
    let asset = &ext.assets[0];
    assert_eq!(asset.asset_class, "com.example.App_icon");
    assert_eq!(asset.source, "assets/icon.png");
    assert_eq!(asset.kind, flex_as3::embed::DefineKind::Bits);
    // Initializer rewritten to the asset class (generateClassInitializer).
    let var = match &p.classes[0].members[0] {
        flex_as3::ast::Member::Var(v) => v,
        m => panic!("expected var, got {m:?}"),
    };
    assert_eq!(var.initializer.as_deref(), Some("App_icon"));
    // Generated source follows EmbedClass.vm shape.
    let code = ext.generated[0].1.clone();
    // EmbedClass.vm renders two leading blank lines (template CRLF +
    // license comment); definition-help `pos` offsets count them.
    assert!(code.starts_with("\n\npackage"), "{code:?}");
    assert!(
        code.contains("[Embed(source=\"assets/icon.png\")]"),
        "{code}"
    );
    assert!(
        code.contains("public class App_icon extends mx.core.BitmapAsset"),
        "{code}"
    );
    assert!(ext.type_deps.contains(&"com.example:App_icon".to_string()));
    // generate materializes the synthetic asset class.
    assert!(ext.generate(&mut p, &types).is_empty());
    assert!(p.classes.iter().any(|c| c.name == "App_icon"), "{before}");
    println!(
        "--- before ---\n{before}--- after ---\n{}\n--- asset ---\n{code}",
        render(&p)
    );
}

#[test]
fn parse1_collects_skin_class_dependency() {
    // Java `EmbedSkinClassEvaluator`: every `[Embed(skinClass=...)]`
    // metadata node contributes the skin class to the unit's inheritance
    // deps, whether attached to a var or to the class itself.
    use flex_as3::ast::{ClassDef, Member, Metadata, Program, VarDef, Visibility};
    let skin_meta = || Metadata {
        id: "Embed".into(),
        args: vec![("skinClass".into(), "skins.PlainSkin".into())],
        positional: vec![],
    };
    let mut program = Program {
        classes: vec![ClassDef {
            name: "Main".into(),
            package: String::new(),
            attrs: vec![],
            super_class: None,
            metadata: vec![skin_meta()],
            interfaces: vec![],
            imports: vec![],
            members: vec![Member::Var(VarDef {
                name: "S".into(),
                ty: "Class".into(),
                is_static: false,
                vis: Visibility::Public,
                is_const: false,
                metadata: vec![skin_meta()],
                initializer: None,
                decl: String::new(),
            })],
            bindings: vec![],
        }],
    };
    let types = types_of(&program);
    let mut ext = EmbedExtension::new();
    assert!(ext.parse1(&mut program, &types).is_empty());
    // Both the var-level and class-level nodes contribute; dedup happens
    // on `unit.add_dependency` (Java's `inheritance` is also a Set).
    assert_eq!(ext.skin_classes, ["skins.PlainSkin", "skins.PlainSkin"]);
}

#[test]
fn fixture_embed_string_symbol_and_bad_type() {
    use crate::fixtures::embed;
    // String-typed var with `#symbol` suffix.
    let mut p = embed::string_embed_with_symbol();
    let types = types_of(&p);
    let mut ext = EmbedExtension::new();
    assert!(ext.parse2(&mut p, &types).is_empty());
    assert_eq!(ext.assets[0].symbol.as_deref(), Some("Theme"));
    let var = match &p.classes[0].members[0] {
        flex_as3::ast::Member::Var(v) => v,
        m => panic!("expected var, got {m:?}"),
    };
    assert_eq!(var.initializer.as_deref(), Some("\"Lib_theme\""));
    // Non-Class/String var is an error (UnsupportedTypeForEmbed).
    let mut bad = embed::bad_type_embed();
    let bad_types = types_of(&bad);
    let mut bad_ext = EmbedExtension::new();
    let diags = bad_ext.parse2(&mut bad, &bad_types);
    assert!(diags.iter().any(|d| d.level == Level::Error), "{diags:?}");
    // Compat table: Bitmap vs Sound base is incompatible; unknown base passes.
    assert!(
        flex_as3::embed::check_compat(flex_as3::embed::DefineKind::Bits, Some("flash.media:Sound"))
            .is_err()
    );
    assert!(flex_as3::embed::check_compat(flex_as3::embed::DefineKind::Sound, None).is_ok());
    println!("--- after ---\n{}", render(&p));
}

// ---- Style ----

#[test]
fn skin_class_embed_generates_skin_subclass_source() {
    // Java `SkinTranscoder.doTranscode`/`generateSource`
    // (SkinTranscoder.java:66-77,87-108): a `skinClass` embed stages a
    // generated subclass of the skin, with the interface implementations.
    use flex_as3::ast::{ClassDef, Member, Metadata, Program, VarDef, Visibility};
    let meta = Metadata {
        id: "Embed".into(),
        args: vec![("skinClass".into(), "skins.PlainSkin".into())],
        positional: vec![],
    };
    let mut program = Program {
        classes: vec![ClassDef {
            name: "Main".into(),
            package: String::new(),
            attrs: vec![],
            super_class: None,
            metadata: vec![],
            interfaces: vec![],
            imports: vec![],
            members: vec![Member::Var(VarDef {
                name: "S".into(),
                ty: "Class".into(),
                is_static: false,
                vis: Visibility::Public,
                is_const: false,
                metadata: vec![meta],
                initializer: None,
                decl: String::new(),
            })],
            bindings: vec![],
        }],
    };
    let types = types_of(&program);
    let mut ext = EmbedExtension::new();
    assert!(ext.parse2(&mut program, &types).is_empty());
    assert!(ext.assets.is_empty(), "a skinClass embed stages no asset");
    let (qname, code) = ext.generated.first().expect("generated skin subclass");
    assert_eq!(qname, "Main_S");
    for fragment in [
        "public class Main_S extends skins.PlainSkin",
        "implements IBorder, IFlexAsset, IFlexDisplayObject",
        "createUniqueName(this)",
        "_measuredWidth = width;",
        "public function get borderMetrics():EdgeMetrics",
        "public function move(x:Number, y:Number):void",
        "public function setActualSize(newWidth:Number, newHeight:Number):void",
        "displayObjectToString(this)",
    ] {
        assert!(code.contains(fragment), "missing {fragment} in {code}");
    }
    let var = match &program.classes[0].members[0] {
        Member::Var(v) => v,
        m => panic!("expected var, got {m:?}"),
    };
    assert_eq!(var.initializer.as_deref(), Some("Main_S"));
}
