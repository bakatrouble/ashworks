//! Embed fixtures through the public pass entry points.

use crate::helpers::types_of;
use ash_as3::ast::render;
use ash_as3::embed::EmbedExtension;
use ash_as3::passes::Extension;
use ash_as3::passes::Level;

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
    assert_eq!(asset.kind, ash_as3::embed::DefineKind::Bits);
    // Initializer rewritten to the asset class (generateClassInitializer).
    let var = match &p.classes[0].members[0] {
        ash_as3::ast::Member::Var(v) => v,
        m => panic!("expected var, got {m:?}"),
    };
    // Qualified: the carrier reference must carry the class package
    // (bare short names lower to the public namespace in packaged hosts).
    assert_eq!(var.initializer.as_deref(), Some("com.example.App_icon"));
    // Generated source follows EmbedClass.vm shape.
    let code = ext.generated[0].1.clone();
    // The AST printer synthesizes no leading blank lines (the old
    // template CRLF lines were formatting-only; this generated
    // text is internal and never fingerprinted).
    assert!(code.starts_with("package"), "{code:?}");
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
    use ash_as3::ast::{ClassDef, Member, Metadata, Program, VarDef, Visibility};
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
        ash_as3::ast::Member::Var(v) => v,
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
        ash_as3::embed::check_compat(ash_as3::embed::DefineKind::Bits, Some("flash.media:Sound"))
            .is_err()
    );
    assert!(ash_as3::embed::check_compat(ash_as3::embed::DefineKind::Sound, None).is_ok());
    println!("--- after ---\n{}", render(&p));
}

// ---- Style ----

#[test]
fn skin_class_embed_generates_skin_subclass_source() {
    // Java `SkinTranscoder.doTranscode`/`generateSource`
    // (SkinTranscoder.java:66-77,87-108): a `skinClass` embed stages a
    // generated subclass of the skin, with the interface implementations.
    use ash_as3::ast::{ClassDef, Member, Metadata, Program, VarDef, Visibility};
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

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "synthetic member-kind matrix in one fixture"
)]
fn skin_flags_distinguish_getters_from_functions_and_vars() {
    // Java `SkinTranscoder.generateSource` (`SkinTranscoder.java:92-99`):
    // `borderMetrics`/`measuredWidth`/`measuredHeight` are judged by
    // `definesGetter(name, true)`, `move`/`setActualSize` by
    // `definesFunction(name, true)` (`ClassInfo.java:87-109`,
    // `Info.java:158-198`). A var, setter, or getter of the same name
    // must not satisfy the other kind.
    use ash_as3::ast::{
        ClassDef, GetterDef, Member, Metadata, MethodDef, Program, SetterDef, VarDef, Visibility,
    };
    let meta = Metadata {
        id: "Embed".into(),
        args: vec![("skinClass".into(), "skins.PlainSkin".into())],
        positional: vec![],
    };
    let var_member = |name: &str| {
        Member::Var(VarDef {
            name: name.into(),
            ty: "Object".into(),
            is_static: false,
            vis: Visibility::Public,
            is_const: false,
            metadata: vec![],
            initializer: None,
            decl: String::new(),
        })
    };
    let getter_member = |name: &str| {
        Member::Getter(GetterDef {
            name: name.into(),
            ty: "Number".into(),
            is_static: false,
            vis: Visibility::Public,
            metadata: vec![],
            decl: String::new(),
        })
    };
    let mut program = Program {
        classes: vec![
            ClassDef {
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
            },
            ClassDef {
                name: "PlainSkin".into(),
                package: "skins".into(),
                attrs: vec![],
                super_class: Some("Sprite".into()),
                metadata: vec![],
                interfaces: vec![],
                imports: vec![],
                members: vec![
                    // Var named borderMetrics: not a getter → still needs.
                    var_member("borderMetrics"),
                    // Getter measuredWidth: satisfies → no generation.
                    getter_member("measuredWidth"),
                    // Setter measuredHeight: not a getter → still needs.
                    Member::Setter(SetterDef {
                        name: "measuredHeight".into(),
                        ty: "Number".into(),
                        is_static: false,
                        vis: Visibility::Public,
                        metadata: vec![],
                        decl: String::new(),
                    }),
                    // Function move: satisfies → no generation.
                    Member::Method(MethodDef {
                        name: "move".into(),
                        body_summary: String::new(),
                        is_static: false,
                        generated: false,
                        decl: String::new(),
                    }),
                    // Getter setActualSize: not a function → still needs.
                    getter_member("setActualSize"),
                ],
                bindings: vec![],
            },
        ],
    };
    let types = ash_as3::lowering::build_class_infos(&program);
    let mut ext = EmbedExtension::new();
    assert!(ext.parse2(&mut program, &types).is_empty());
    let (_, code) = ext.generated.first().expect("generated skin subclass");
    // needsBorderMetrics (var does not count).
    assert!(
        code.contains("public function get borderMetrics():EdgeMetrics"),
        "{code}"
    );
    // measuredWidth getter exists → no accessor/cache generated.
    assert!(
        !code.contains("get measuredWidth"),
        "getter must satisfy: {code}"
    );
    assert!(!code.contains("_measuredWidth = width;"), "{code}");
    // measuredHeight setter does not count → accessor generated.
    assert!(
        code.contains("public function get measuredHeight():Number"),
        "{code}"
    );
    // move function exists → no move generated.
    assert!(
        !code.contains("public function move(x:Number, y:Number):void"),
        "{code}"
    );
    // setActualSize getter does not count as function → generated.
    assert!(
        code.contains("public function setActualSize(newWidth:Number, newHeight:Number):void"),
        "{code}"
    );
}
