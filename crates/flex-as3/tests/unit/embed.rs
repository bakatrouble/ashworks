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
