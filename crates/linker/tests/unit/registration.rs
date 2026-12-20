//! §3 registration-record consumer mapping (synthetic records).

use ash_linker::RegistrationOutputs;
use ash_xfl_compile::{
    DocumentRegistration, LinkedRegistration, RegistrationRecord, SymbolRegistration,
    remap_registration_records,
};

fn records() -> Vec<RegistrationRecord> {
    vec![
        RegistrationRecord::Symbol(SymbolRegistration {
            class_name: "Widget".to_string(),
            char_id: 101,
            abc: vec![1, 2, 3],
        }),
        RegistrationRecord::Symbol(SymbolRegistration {
            class_name: "Gadget".to_string(),
            char_id: 107,
            abc: vec![4, 5],
        }),
        RegistrationRecord::Document(DocumentRegistration {
            class_name: "RegPkg_fla.MainTimeline".to_string(),
            char_id: 0,
            abc: vec![9, 9, 9],
        }),
    ]
}

#[test]
fn records_map_to_symbols_abcs_and_root_only() {
    let out = RegistrationOutputs::from_records(&records());
    let symbols: Vec<_> = out
        .symbols
        .iter()
        .map(|s| (s.id, s.class_name.as_str()))
        .collect();
    assert_eq!(symbols, vec![(101, "Widget"), (107, "Gadget")]);
    assert_eq!(
        out.extra_abcs,
        vec![
            ("Widget".to_string(), vec![1, 2, 3]),
            ("Gadget".to_string(), vec![4, 5])
        ]
    );
    assert_eq!(out.root_class.as_deref(), Some("RegPkg_fla.MainTimeline"));
    assert_eq!(out.symbol_ids(), vec![101, 107]);
    assert_eq!(out.simple_pairs().len(), 2);
    assert!(out.exports().is_empty());
}

#[test]
fn remap_moves_symbol_ids_only_document_stays_zero() {
    let remapped = remap_registration_records(&records(), |id| id + 100);
    let out = RegistrationOutputs::from_records(&remapped);
    assert_eq!(out.symbol_ids(), vec![201, 207]);
    assert_eq!(out.root_class.as_deref(), Some("RegPkg_fla.MainTimeline"));
}

#[test]
fn linked_records_bind_without_extra_abc() {
    // Binding-only linkage records bind SymbolClass ids while
    // their ABCs ride the primary merged ABC (no extra DoAbc2).
    let records = vec![
        RegistrationRecord::Linked(LinkedRegistration {
            class_name: "app.Widget".to_string(),
            char_id: 55,
        }),
        RegistrationRecord::Document(DocumentRegistration {
            class_name: "DT".to_string(),
            char_id: 0,
            abc: vec![7],
        }),
    ];
    let out = RegistrationOutputs::from_records(&records);
    let symbols: Vec<_> = out
        .symbols
        .iter()
        .map(|s| (s.id, s.class_name.as_str()))
        .collect();
    assert_eq!(symbols, vec![(55, "app.Widget")]);
    assert!(out.extra_abcs.is_empty());
    assert_eq!(out.root_class.as_deref(), Some("DT"));
    let remapped = remap_registration_records(&records, |id| id + 100);
    let out = RegistrationOutputs::from_records(&remapped);
    assert_eq!(out.symbol_ids(), vec![155]);
}

#[test]
fn empty_records_leave_emitter_untouched() {
    let out = RegistrationOutputs::from_records(&[]);
    assert!(out.symbols.is_empty());
    assert!(out.extra_abcs.is_empty());
    assert!(out.root_class.is_none());
}
