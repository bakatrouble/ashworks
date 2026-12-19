//! Registration-helper tests (§3 seam): lowering output → local
//! registration records (symbol links + document root, document
//! last, id 0) and identical id remap across symbol records and
//! `DefineSprite` ids.

use flex_xfl_compile::{
    RegistrationGate, RegistrationRecord, defined_sprite_ids,
    lower_document_with_package_and_generator_report, registration_records, registration_report,
    remap_registration_records,
};
use std::cell::RefCell;
use std::rc::Rc;

type SlotCalls = Rc<RefCell<Vec<(String, Vec<(String, String)>)>>>;

const RECT: &str = r##"<DOMShape><fills><FillStyle index="1"><SolidColor color="#FF0000"/></FillStyle></fills><edges><Edge fillStyle0="1" edges="!0 0|100 0|100 100|0 100!0 0"/></edges></DOMShape>"##;
const WIDGET: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Widget">
 <timeline><layers><DOMLayer name="L"><frames><DOMFrame index="0" duration="1"><elements/>
  <Actionscript><script><![CDATA[trace(1);]]></script></Actionscript>
 </DOMFrame></frames></DOMLayer></layers></timeline>
</DOMSymbolItem>"#;

fn synth_package() -> (
    std::path::PathBuf,
    flex_xfl::XflPackage,
    flex_xfl::DomDocument,
    Vec<flex_xfl::SymbolItem>,
) {
    let dir = std::env::temp_dir()
        .join(format!("flex-media-registration-{}", std::process::id()))
        .join("RegPkg.xfl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("LIBRARY")).unwrap();
    let doc_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <symbols><Include href="LIBRARY/Widget.xml"/></symbols>
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="L"><frames><DOMFrame index="0" duration="1">
   <elements><DOMSymbolInstance libraryItemName="Widget" name="stats"/></elements>
   <Actionscript><script><![CDATA[stop();]]></script></Actionscript>
  </DOMFrame></frames></DOMLayer>
  <DOMLayer name="Shapes"><frames><DOMFrame index="0" duration="1"><elements>RECT</elements></DOMFrame></frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#
        .replace("RECT", RECT);
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    std::fs::write(dir.join("LIBRARY/Widget.xml"), WIDGET).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let symbols = package.resolve_symbols(&doc).unwrap();
    (dir, package, doc, symbols)
}

#[test]
fn registration_records_from_lowering_output() {
    let (dir, package, doc, symbols) = synth_package();
    let calls: SlotCalls = Rc::new(RefCell::new(Vec::new()));
    let seen = calls.clone();
    let generator: flex_xfl_compile::TimelineGenerator<'_> = Box::new(move |req| {
        let identity = match req.identity {
            flex_xfl_compile::TimelineIdentity::Symbol(name) => format!("Symbol:{name}"),
            flex_xfl_compile::TimelineIdentity::Document(pkg) => format!("Document:{pkg}"),
        };
        seen.borrow_mut().push((
            identity,
            req.instance_slots
                .iter()
                .map(|s| (s.name.clone(), s.type_qname.clone()))
                .collect::<Vec<_>>(),
        ));
        Some(b"ABC".to_vec())
    });
    let (tags, classes) = flex_xfl_compile::lower_document_with_package_and_generator(
        &doc, &symbols, &package, generator,
    )
    .expect("lowered");
    let records = registration_records(&tags, &classes);
    assert_eq!(records.len(), 2, "one symbol + document root");
    assert_eq!(records[0].class_name(), "Widget");
    assert!(matches!(records[0], RegistrationRecord::Symbol(_)));
    assert!(records[0].char_id() > 0, "allocated sprite id");
    assert_eq!(records[0].abc(), b"ABC");
    assert!(matches!(records[1], RegistrationRecord::Document(_)));
    assert_eq!(records[1].class_name(), "RegPkg_fla.MainTimeline");
    assert_eq!(records[1].char_id(), 0, "document root id 0");
    assert_eq!(records[1].abc(), b"ABC");
    // Slots were passed through unaffected (first-wins, typed via
    // the symbol's default MovieClip).
    let calls = calls.borrow();
    assert_eq!(
        calls[0].1,
        vec![("stats".to_string(), "flash.display.MovieClip".to_string())]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn id_remap_applies_to_symbols_and_define_sprite_ids_only() {
    // Synthetic lowering output: two symbol records + document id 0,
    // and a DefineSprite id list. Remap must transform symbol ids
    // identically; the root's 0 must remain untouched.
    let records = vec![
        RegistrationRecord::Symbol(flex_xfl_compile::SymbolRegistration {
            class_name: "A".to_string(),
            char_id: 1,
            abc: vec![1],
        }),
        RegistrationRecord::Symbol(flex_xfl_compile::SymbolRegistration {
            class_name: "B".to_string(),
            char_id: 7,
            abc: vec![2],
        }),
        RegistrationRecord::Document(flex_xfl_compile::DocumentRegistration {
            class_name: "Pkg_fla.MainTimeline".to_string(),
            char_id: 0,
            abc: vec![3],
        }),
    ];
    let remapped = remap_registration_records(&records, |id| id + 100);
    assert_eq!(
        remapped
            .iter()
            .map(RegistrationRecord::char_id)
            .collect::<Vec<_>>(),
        vec![101, 107, 0]
    );
    assert_eq!(
        remapped
            .iter()
            .map(RegistrationRecord::class_name)
            .collect::<Vec<_>>(),
        vec!["A", "B", "Pkg_fla.MainTimeline"]
    );
    assert_eq!(
        remapped
            .iter()
            .map(|r| r.abc().to_vec())
            .collect::<Vec<_>>(),
        vec![vec![1], vec![2], vec![3]]
    );
    // Same remap over the tag-side DefineSprite ids (synthetic
    // tags from an actual lowering would supply these via
    // `defined_sprite_ids`), identical to the symbol record ids.
    let sprite_ids = [1u16, 7];
    assert_eq!(
        sprite_ids.iter().map(|id| id + 100).collect::<Vec<_>>(),
        remapped[..2]
            .iter()
            .map(RegistrationRecord::char_id)
            .collect::<Vec<_>>()
    );
}

#[test]
fn decline_gate_reason_surfaced_without_changing_generator_signature() {
    let (dir, package, doc, symbols) = synth_package();
    let generator: flex_xfl_compile::TimelineGenerator<'_> = Box::new(|req| match req.identity {
        flex_xfl_compile::TimelineIdentity::Document(_) => Some(b"DOC".to_vec()),
        flex_xfl_compile::TimelineIdentity::Symbol(_) => None, // decline
    });
    let (result, gates) =
        lower_document_with_package_and_generator_report(&doc, &symbols, &package, generator);
    assert!(result.is_none(), "declined symbol gates the document");
    assert_eq!(
        gates,
        vec![RegistrationGate::GeneratorDeclined {
            identity: "Symbol:Widget".to_string()
        }]
    );
    // The report helper pairs the (empty, gated) records with the
    // machine-readable reason.
    let report = registration_report(&[], &[], &gates);
    assert!(report.records.is_empty());
    assert_eq!(report.gates, gates);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_generator_reason_is_distinct_from_decline() {
    let (dir, package, doc, _symbols) = synth_package();
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_resolver(&[], None)
        .with_document_package(package.document_package_name().to_string());
    assert!(lowerer.document_tags(&doc).is_none());
    assert_eq!(
        lowerer.registration_gates(),
        &[RegistrationGate::NoGenerator {
            identity: format!("Document:{}", package.document_package_name())
        }]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn empty_lowering_output_yields_no_records() {
    let tags: Vec<swf::Tag<'_>> = vec![];
    assert!(registration_records(&tags, &[]).is_empty());
    assert!(defined_sprite_ids(&tags).is_empty());
}
