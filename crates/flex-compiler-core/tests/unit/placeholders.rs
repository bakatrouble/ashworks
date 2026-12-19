//! Forward-reference census decisions (`placeholder_holders`).

use flex_compiler_core::{
    CompilationUnit, CompilerContext, UnitEmbed, Workflow, placeholder_holders,
    record_generate_census,
};

fn unit(defs: &[(&str, &str)]) -> CompilationUnit {
    CompilationUnit {
        source_name: "U.as".into(),
        unit_id: None,
        resolve_state: flex_compiler_core::UnitResolveState::default(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        bytes: None,
        defs: flex_compiler_core::Defs {
            list: defs
                .iter()
                .map(|(pkg, short)| {
                    flex_compiler_core::Definition::new(
                        flex_ids::QName::from_parts(pkg, short),
                        flex_compiler_core::DefKind::DefinedClass,
                        None,
                    )
                })
                .collect(),
            ..flex_compiler_core::Defs::default()
        },
        deps: flex_compiler_core::Deps::default(),
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        generated_text: None,
        diags: flex_compiler_core::Diags::default(),
        resource_bundle_history: Vec::new(),
        licensed_class_reqs: Vec::new(),
        resource_bundles: Vec::new(),
        assets: Vec::new(),
        embeds: Vec::new(),
        embed_classes: Vec::new(),
        mxml_components: Vec::new(),
        parse_probes: Vec::new(),
        file_private_rank: None,
        file_includes: Vec::new(),
        generated_kind: flex_compiler_core::GeneratedKind::None,
    }
}

fn embed(class_name: &str, mime: Option<&str>) -> UnitEmbed {
    let mut args = vec![("source".to_string(), "asset".to_string())];
    if let Some(mime) = mime {
        args.push(("mimeType".to_string(), mime.to_string()));
    }
    UnitEmbed {
        class_name: class_name.to_string(),
        args,
    }
}

#[test]
fn text_xml_embed_asset_is_not_a_placeholder() {
    // A `text/xml` embed asset is defined normally by the reference
    // (allocated slot, `getscopeobject 0`), unlike a byte/image asset.
    let mut referrer = unit(&[]);
    referrer
        .embeds
        .push(embed("Main_D", Some("application/octet-stream")));
    referrer.embeds.push(embed("Main_X", Some("text/xml")));
    let units = vec![referrer, unit(&[("", "Main_D"), ("", "Main_X")])];
    assert_eq!(
        placeholder_holders(&units, 1)
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>(),
        ["Main_D"]
    );
}

#[test]
fn image_embed_asset_stays_a_placeholder() {
    // Image/byte embed assets keep the placeholder slot-0 path; narrowing
    // the census must leave them there.
    let mut referrer = unit(&[]);
    referrer.embeds.push(embed("Main_ImgP", None));
    let units = vec![referrer, unit(&[("", "Main_ImgP")])];
    assert_eq!(
        placeholder_holders(&units, 1)
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>(),
        ["Main_ImgP"]
    );
}

#[test]
fn mxml_preloader_context_marks_placeholder() {
    // A `preloader="pkg.Class"` root attribute stages the factory in the
    // generated loader's own PreLink round, so ASC resolves it before its
    // definition reaches scope 0 (varIndex -1, FindProperty).
    let mut app = unit(&[]);
    app.context.set("mxml.preloader", "com.rsl.MyFactory");
    let empty = asc_frontend::parser::parse("package {}").expect("fixture must parse");
    record_generate_census(&mut app, &empty);
    let units = vec![app, unit(&[("com.rsl", "MyFactory")])];
    assert_eq!(
        placeholder_holders(&units, 1)
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>(),
        ["com.rsl.MyFactory"]
    );
}

#[test]
fn runtime_dpi_context_is_not_a_placeholder() {
    // Unlike `preloader=` (recorded on the document for the loader
    // round, `DocumentBuilder.java:1132-1143`), the
    // `runtimeDPIProvider=` attribute only validates the class name
    // (`DocumentBuilder.java:1147-1156`); the reference publishes that
    // class normally (allocated slot, `getscopeobject 0`) even though
    // the generated loader imports and references it
    // (`PreLink.java:2074-2078,2235-2239`).
    let mut app = unit(&[]);
    app.context
        .set("mxml.runtimeDPIProvider", "com.rsl.MyDPI33");
    let units = vec![app, unit(&[("com.rsl", "MyDPI33")])];
    assert!(placeholder_holders(&units, 1).is_empty());
}

#[test]
fn program_identifier_reference_is_not_a_placeholder() {
    // A generated MXML body references its FXG view class by a program
    // identifier. ASC registers the view in the global scope during
    // parse1 (`slot.declaredBy == cx.scope(0)`, CodeGenerator.java:1322-1335),
    // so the class keeps its allocated slot and publishes with
    // `getscopeobject 0`, not `findpropstrict` + a self-Multiname.
    let mut app = unit(&[]);
    app.context.set("mxml.class", "Main");
    app.deps.referenced.insert(flex_ids::QName::parse_any("x0"));
    app.deps
        .referenced
        .insert(flex_ids::QName::parse_any("fxg.views.x0"));
    let mut view = unit(&[("fxg.views", "x0")]);
    view.context.set("fxg.class", "x0");
    let units = vec![app, view];
    assert!(placeholder_holders(&units, 1).is_empty());
}

#[test]
fn plain_as3_program_reference_stays_a_placeholder() {
    // A plain `.as` dependency is staged after the main source, so a
    // program reference from the MXML document's generated body to it
    // keeps Java's `varIndex < 0` FindProperty path
    // (`CodeGenerator.java:1321-1336`).
    let mut app = unit(&[]);
    app.context.set("mxml.class", "Main");
    app.deps
        .referenced
        .insert(flex_ids::QName::parse_any("Acc"));
    let units = vec![app, unit(&[("", "Acc")])];
    assert_eq!(
        placeholder_holders(&units, 1)
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>(),
        ["Acc"]
    );
}

#[test]
fn plain_as_referrer_marks_placeholder() {
    // A plain `.as` body referencing another plain `.as` class keeps
    // the placeholder path: same-dir reference probes publish the
    // defined class in placeholder form (+5 ABC bytes vs standalone)
    // for root `.as` → `.as`, root `.as` → `.as` → `.as`, and root
    // `.mxml` → `.as` → `.as` chains alike.
    let mut referrer = unit(&[]);
    referrer
        .deps
        .referenced
        .insert(flex_ids::QName::parse_any("Acc"));
    let units = vec![referrer, unit(&[("", "Acc")])];
    assert_eq!(
        placeholder_holders(&units, 1)
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>(),
        ["Acc"]
    );
}

#[test]
fn file_backed_renderer_companion_is_not_a_placeholder() {
    // A named-renderer companion unit is a real `.mxml` unit in Java
    // (generated during host analysis), materialized by the port as a
    // synthetic `{Class}-generated.as` unit. The driver flags it
    // `mxml.extra_early`, so a host reference keeps its allocated
    // slot instead of the placeholder path a plain `.as` dependency
    // (see `plain_as3_program_reference_stays_a_placeholder`) takes.
    let mut app = unit(&[]);
    app.deps
        .referenced
        .insert(flex_ids::QName::parse_any("Rend"));
    let mut rend = unit(&[("", "Rend")]);
    rend.context.set("mxml.extra_early", "true");
    let units = vec![app, rend];
    assert!(placeholder_holders(&units, 1).is_empty());
}

#[test]
fn unflagged_companion_reference_stays_a_placeholder() {
    // Same shape without the early flag (an inline-companion unit):
    // the MXML host's generated body forward-registers the class,
    // placeholder.
    let mut app = unit(&[]);
    app.context.set("mxml.class", "Main");
    app.deps
        .referenced
        .insert(flex_ids::QName::parse_any("Rend"));
    let units = vec![app, unit(&[("", "Rend")])];
    assert_eq!(
        placeholder_holders(&units, 1)
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>(),
        ["Rend"]
    );
}

#[test]
fn unrelated_units_do_not_mark_placeholder() {
    let app = unit(&[]);
    let units = vec![app, unit(&[("com.rsl", "MyFactory")])];
    assert!(placeholder_holders(&units, 1).is_empty());
}
