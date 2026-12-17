//! FLEX-231 durable checks for the genco-as3 migration of the
//! generated-unit emitters: token-level properties of the rendered
//! sources that existing substring tests cannot pin (the temporary
//! before/after probe that drove the migration is recorded on
//! FLEX-231; these tests keep the load-bearing token shapes).

use flex_compiler_core::codegen::{LoaderData, LoaderKind, emit_loader};

fn bare_loader() -> LoaderData {
    LoaderData {
        class_name: "_Bare_mx_managers_SystemManager".into(),
        kind: LoaderKind::SystemManager,
        main_class: "Bare".into(),
        mixins: Vec::new(),
        locales: vec!["en_US".into()],
        resource_bundles: Vec::new(),
        fonts: Vec::new(),
        frames: Vec::new(),
        preloader: None,
        preloader_import: None,
        runtime_dpi_provider_import: None,
        splash_screen_image: None,
        splash_screen_image_embed_name: None,
        splash_screen_image_embed_var: None,
        qualified_type_selectors: true,
        is_library: false,
        compatibility_version: None,
        cd_rsls: Vec::new(),
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: flex_compiler_core::codegen::LoaderDefaults::default(),
    }
}

/// The reference `info()` template commas `mainClassName`
/// unconditionally: with no following entry the object literal
/// keeps a trailing comma (`mainClassName: "Bare", }`). Token-level:
/// the token after the main-class string is `,`, then `}`.
#[test]
fn bare_info_keeps_trailing_comma_after_main_class_name() {
    let code = emit_loader(&bare_loader());
    let tokens = asc_frontend::lexer::tokenize(&code).expect("generated loader lexes");
    // The `create()` var also carries "Bare"; the info entry is the
    // last string occurrence.
    let pos = tokens
        .iter()
        .rposition(|t| matches!(&t.kind, asc_frontend::lexer::TokenKind::Str(s) if s == "Bare"))
        .expect("main class string present");
    assert!(
        matches!(tokens[pos + 1].kind, asc_frontend::lexer::TokenKind::Comma),
        "trailing comma after mainClassName in: {code}"
    );
    assert!(
        matches!(tokens[pos + 2].kind, asc_frontend::lexer::TokenKind::RBrace),
        "object close after trailing comma in: {code}"
    );
}

/// Library Sprite factories carry `function get/set` accessors for
/// the RSL security surface (AS3 accessor shape, no bare `get`).
#[test]
fn sprite_factory_accessors_use_function_get_set_shape() {
    let mut data = bare_loader();
    data.kind = LoaderKind::SpriteFactory;
    data.class_name = "LibRoot".into();
    data.is_library = true;
    data.fonts = vec![flex_mxml::r#gen::FontFaceInfo {
        family: "Fam".into(),
        bold: false,
        italic: false,
    }];
    let code = emit_loader(&data);
    assert!(asc_frontend::parser::parse(&code).is_ok(), "{code}");
    for needle in [
        "public function get allowDomainsInNewRSLs():Boolean",
        "public function set allowDomainsInNewRSLs(value:Boolean):void",
        "public function get preloadedRSLs():Dictionary",
    ] {
        assert!(code.contains(needle), "{needle} in:\n{code}");
    }
    assert!(!code.contains("public get "), "{code}");
}
