//! `movie::metadata` tests: the `MetadataConfiguration` RDF rendering
//! (field order, set sorting, localized maps, CDATA escaping, raw wins).

use flex_compiler::mxmlc::movie::metadata::MetadataConfig;

fn config() -> MetadataConfig {
    MetadataConfig {
        title: Some("Hi".to_string()),
        description: Some("A test app".to_string()),
        publishers: vec!["Acme".to_string()],
        creators: vec!["Kurumi".to_string()],
        languages: vec!["en".to_string()],
        date: Some("2026".to_string()),
        ..MetadataConfig::default()
    }
}

#[test]
fn renders_reference_field_order() {
    let rendered = config().render("Dec 12, 2026");
    assert_eq!(
        rendered,
        "<rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
         <rdf:Description rdf:about='' xmlns:dc='http://purl.org/dc/elements/1.1'>\
         <dc:format>application/x-shockwave-flash</dc:format>\
         <dc:title>Hi</dc:title><dc:description>A test app</dc:description>\
         <dc:publisher>Acme</dc:publisher><dc:creator>Kurumi</dc:creator>\
         <dc:language>en</dc:language><dc:date>2026</dc:date>\
         </rdf:Description></rdf:RDF>"
    );
}

#[test]
fn unset_config_has_no_payload() {
    assert_eq!(MetadataConfig::default().payload("Dec 12, 2026"), None);
}

#[test]
fn raw_metadata_wins_verbatim() {
    let mut cfg = config();
    cfg.raw = Some("<a/>".to_string());
    assert_eq!(cfg.payload("Dec 12, 2026").as_deref(), Some("<a/>"));
}

#[test]
fn localized_title_merges_with_default() {
    let mut cfg = MetadataConfig {
        title: Some("Apache Flex Application".to_string()),
        ..MetadataConfig::default()
    };
    cfg.set_localized_title("fr_FR", "Bonjour");
    let rendered = cfg.render("Dec 12, 2026");
    assert!(
        rendered.contains(
            "<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>Apache Flex Application</rdf:li>\
             <rdf:li xml:lang='fr_FR'>Bonjour</rdf:li></rdf:Alt></dc:title>"
        ),
        "{rendered}"
    );
}

#[test]
fn overlay_replaces_per_option() {
    let mut base = MetadataConfig {
        title: Some("Default".to_string()),
        publishers: vec!["DefaultPub".to_string()],
        ..MetadataConfig::default()
    };
    let mut cli = MetadataConfig {
        publishers: vec!["CliPub".to_string()],
        ..MetadataConfig::default()
    };
    cli.set_localized_title("fr_FR", "Bonjour");
    base.overlay(&cli);
    // CLI publisher replaces the default; the CLI localized title joins
    // the default (x-default) title in one map.
    assert_eq!(base.publishers, ["CliPub"]);
    let rendered = base.render("Dec 12, 2026");
    assert!(rendered.contains("xml:lang='fr_FR'>Bonjour"), "{rendered}");
    assert!(
        rendered.contains("xml:lang='x-default'>Default"),
        "{rendered}"
    );
}

#[test]
fn markup_values_are_cdata_wrapped_and_sorted() {
    let cfg = MetadataConfig {
        creators: vec!["Bob".to_string(), "Alice <Admin>".to_string()],
        ..MetadataConfig::default()
    };
    let rendered = cfg.render("Dec 12, 2026");
    let alice = rendered.find("<dc:creator><![CDATA[Alice <Admin>]]></dc:creator>");
    let bob = rendered.find("<dc:creator>Bob</dc:creator>");
    assert!(alice.is_some() && bob.is_some(), "{rendered}");
    assert!(alice.unwrap() < bob.unwrap(), "{rendered}");
    assert!(cfg.date.is_none());
    assert!(
        rendered.contains("<dc:date>Dec 12, 2026</dc:date>"),
        "{rendered}"
    );
}
