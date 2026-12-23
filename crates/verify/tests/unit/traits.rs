use ash_abc_core::Writer;
use ash_verify::{Check, trait_slot_duplicates, verify_abc_bytes};

/// Minimal ABC: empty pools, no methods/classes/bodies, one script with
/// `slot_ids` slot traits.
fn script_abc(slot_ids: &[u32]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u16(16); // minor
    w.write_u16(46); // major
    for _ in 0..7 {
        w.write_u30(0); // ints, uints, doubles, strings, ns, ns_set, multiname
    }
    w.write_u30(0); // methods
    w.write_u30(0); // metadata
    w.write_u30(0); // classes
    w.write_u30(1); // scripts
    w.write_u30(0); // script init
    w.write_u30(slot_ids.len().try_into().unwrap_or(0));
    for id in slot_ids {
        w.write_u30(0); // trait name
        w.write_u8(0); // slot trait
        w.write_u30(*id);
        w.write_u30(0); // type name
        w.write_u30(0); // value index 0 => no value-kind byte
    }
    w.write_u30(0); // bodies
    w.into_bytes()
}

#[test]
fn unique_slot_ids_are_accepted() {
    assert!(
        trait_slot_duplicates(&script_abc(&[1, 2]))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn duplicate_slot_id_in_one_container_is_reported() {
    let dups = trait_slot_duplicates(&script_abc(&[1, 1])).unwrap_or_default();
    assert_eq!(dups, vec![("script#0#1".to_string(), 1)]);
}

#[test]
fn same_slot_id_in_different_containers_is_not_a_duplicate() {
    // Two scripts each use slot 1 — legal in AVM2.
    let mut w = Writer::new();
    w.write_u16(16);
    w.write_u16(46);
    for _ in 0..7 {
        w.write_u30(0);
    }
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(2);
    for _ in 0..2 {
        w.write_u30(0);
        w.write_u30(1);
        w.write_u30(0);
        w.write_u8(0);
        w.write_u30(1);
        w.write_u30(0);
        w.write_u30(0);
    }
    w.write_u30(0);
    assert!(
        trait_slot_duplicates(&w.into_bytes())
            .unwrap_or_default()
            .is_empty()
    );
}

#[test]
fn scanner_surfaces_duplicate_as_trait_slot_finding() {
    let findings = verify_abc_bytes(&script_abc(&[3, 3]), 0, 0, None);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].check, Check::TraitSlots);
}

#[test]
fn reserved_slot_zero_is_not_a_duplicate() {
    assert!(
        trait_slot_duplicates(&script_abc(&[0, 0]))
            .unwrap_or_default()
            .is_empty()
    );
}
