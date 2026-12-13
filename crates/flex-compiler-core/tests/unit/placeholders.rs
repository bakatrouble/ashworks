//! Forward-reference census decisions (`placeholder_holders`).

use flex_compiler_core::{
    CompilationUnit, CompilerContext, UnitEmbed, Workflow, placeholder_holders,
    record_generate_census,
};

fn unit(defs: &[(&str, &str)]) -> CompilationUnit {
    CompilationUnit {
        source_name: "U.as".into(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        bytes: None,
        definitions: vec![],
        defined_classes: defs
            .iter()
            .map(|(pkg, short)| ((*pkg).to_string(), (*short).to_string()))
            .collect(),
        referenced_names: std::collections::HashSet::new(),
        placeholders: Vec::new(),
        interface_first_dep: false,
        implements_interfaces: Vec::new(),
        implements_entry_ordinal: 0,
        class_census: Vec::new(),
        external_classes: abc::emitter::ExternalClasses::default(),
        dependencies: Vec::new(),
        dependency_kinds: Vec::new(),
        generated_text: None,
        diagnostics: vec![],
        mixins: Vec::new(),
        extra_classes: Vec::new(),
        resource_bundle_history: Vec::new(),
        assets: Vec::new(),
        embeds: Vec::new(),
        embed_classes: Vec::new(),
        mxml_components: Vec::new(),
        mxml_known_defs: Vec::new(),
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
    // cm-v-xml-00: `Main_X` is registered as a `text/xml` embed asset but
    // the reference defines it normally (slot 1, `getscopeobject 0`).
    let mut referrer = unit(&[]);
    referrer
        .embeds
        .push(embed("Main_D", Some("application/octet-stream")));
    referrer.embeds.push(embed("Main_X", Some("text/xml")));
    let units = vec![referrer, unit(&[("", "Main_D"), ("", "Main_X")])];
    assert_eq!(placeholder_holders(&units, 1), ["Main_D"]);
}

#[test]
fn image_embed_asset_stays_a_placeholder() {
    // cm-v-img-00: image assets are placeholders on both sides (slot 0),
    // so narrowing must leave them on the placeholder path.
    let mut referrer = unit(&[]);
    referrer.embeds.push(embed("Main_ImgP", None));
    let units = vec![referrer, unit(&[("", "Main_ImgP")])];
    assert_eq!(placeholder_holders(&units, 1), ["Main_ImgP"]);
}

#[test]
fn mxml_preloader_context_marks_placeholder() {
    // ls-v-mx-preloader-00: `preloader="com.rsl.MyFactory"` is metadata,
    // absent from `referenced_names`; the mxml adapter feeds its short
    // name into the census, so the generated factory is a placeholder.
    let mut app = unit(&[]);
    app.context.set("mxml.preloader", "com.rsl.MyFactory");
    let empty = asc_frontend::parser::parse("package {}").expect("fixture must parse");
    record_generate_census(&mut app, &empty);
    let units = vec![app, unit(&[("com.rsl", "MyFactory")])];
    assert_eq!(placeholder_holders(&units, 1), ["com.rsl.MyFactory"]);
}

#[test]
fn preloader_short_name_in_census_marks_placeholder() {
    // The mxml adapter inserts the short name into `referenced_names`;
    // that is the shape the census decision actually consumes.
    let mut app = unit(&[]);
    app.referenced_names.insert("MyFactory".to_string());
    let units = vec![app, unit(&[("com.rsl", "MyFactory")])];
    assert_eq!(placeholder_holders(&units, 1), ["com.rsl.MyFactory"]);
}

#[test]
fn unrelated_units_do_not_mark_placeholder() {
    let app = unit(&[]);
    let units = vec![app, unit(&[("com.rsl", "MyFactory")])];
    assert!(placeholder_holders(&units, 1).is_empty());
}
