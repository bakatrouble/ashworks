//!  durable checks for the genco-as3 migration of the
//! generated-unit emitters: token-level properties of the rendered
//! sources that existing substring tests cannot pin (the temporary
//! before/after probe that drove the migration is recorded on
//! ; these tests keep the load-bearing token shapes).

use ash_prelink::codegen::{LoaderData, LoaderKind, emit_loader};

fn bare_loader() -> LoaderData {
    LoaderData {
        resource_bundles: Vec::new(),
        mixins: Vec::new(),
        class_name: "_Bare_mx_managers_SystemManager".into(),
        kind: LoaderKind::SystemManager,
        main_class: "Bare".into(),
        locales: vec!["en_US".into()],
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
        defaults: ash_prelink::codegen::LoaderDefaults::default(),
    }
}

/// The reference `info()` template commas `mainClassName`
/// unconditionally: with no following entry the object literal
/// keeps a trailing comma (`mainClassName: "Bare", }`). Token-level:
/// the token after the main-class string is `,`, then `}`.
#[test]
fn bare_info_keeps_trailing_comma_after_main_class_name() {
    let code = emit_loader(&bare_loader());
    let tokens = ash_asc_parser::lexer::tokenize(&code).expect("generated loader lexes");
    // The `create()` var also carries "Bare"; the info entry is the
    // last string occurrence.
    let pos = tokens
        .iter()
        .rposition(|t| t.string_text(&code).is_some_and(|s| &*s == "Bare"))
        .expect("main class string present");
    assert!(
        matches!(
            tokens[pos + 1].kind,
            ash_asc_parser::lexer::TokenKind::Comma
        ),
        "trailing comma after mainClassName in: {code}"
    );
    assert!(
        matches!(
            tokens[pos + 2].kind,
            ash_asc_parser::lexer::TokenKind::RBrace
        ),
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
    data.fonts = vec![ash_mxml::r#gen::FontFaceInfo {
        family: "Fam".into(),
        bold: false,
        italic: false,
    }];
    let code = emit_loader(&data);
    assert!(ash_asc_parser::parser::parse(&code).is_ok(), "{code}");
    for needle in [
        "public function get allowDomainsInNewRSLs():Boolean",
        "public function set allowDomainsInNewRSLs(value:Boolean):void",
        "public function get preloadedRSLs():Dictionary",
    ] {
        assert!(code.contains(needle), "{needle} in:\n{code}");
    }
    assert!(!code.contains("public get "), "{code}");
}
