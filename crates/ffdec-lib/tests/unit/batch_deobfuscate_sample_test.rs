// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-256: SDT packs seq==par with deobfuscation
//! on (split from `batch_decompile_test` for the
//! layout gate).

use std::rc::Rc;

use ffdec_lib::flash::abc::types::traits::trait_convert::script_pack::{
    BatchPackOutcome, BatchPackSettings, to_source_packs_parallel_with_settings,
    to_source_packs_sequential, to_source_packs_sequential_with_settings,
};
use ffdec_lib::flash::abc::types::traits::trait_convert::script_packs;

use super::batch_decompile_test::sdt_abcs;

/// FLEX-256: same seq==par identity with deobfuscation
/// on (RemoveTraps level seeded through
/// `BatchPackSettings`), plus flag-off inequality
/// guard (the level must visibly change SDT pack
/// texts — SDT carries trap-shaped code).
#[test]
fn sdt_deobfuscate_packs_parallel_equals_sequential() {
    use ffdec_lib::flash::abc::avm2::deobfuscation::DeobfuscationLevel;
    let Some(abcs) = sdt_abcs() else {
        eprintln!("batch SDT deobfuscate packs test skipped: SDT.swf absent");
        return;
    };
    let mut all_packs = Vec::new();
    for abc in &abcs {
        let abc_rc = Rc::new(abc.clone());
        for si in 0..abc.scripts.len() {
            all_packs.extend(script_packs(&abc_rc, i32::try_from(si).unwrap_or(0), None));
        }
    }
    assert!(!all_packs.is_empty(), "SDT packs found");
    let settings = BatchPackSettings {
        deobfuscation_level: Some(DeobfuscationLevel::RemoveTraps),
        ..BatchPackSettings::default()
    };
    let seq = to_source_packs_sequential_with_settings(&all_packs, 10, &settings);
    let par = to_source_packs_parallel_with_settings(&all_packs, 10, 8, &settings);
    assert_eq!(
        seq, par,
        "SDT deobfuscate packs: parallel must equal sequential"
    );
    assert!(
        seq.iter().all(BatchPackOutcome::is_ok),
        "SDT deobfuscate packs clean"
    );
    let off = to_source_packs_sequential(&all_packs, 10);
    assert_ne!(
        seq.iter().map(|o| o.text.clone()).collect::<Vec<_>>(),
        off.iter().map(|o| o.text.clone()).collect::<Vec<_>>(),
        "remove-traps level must visibly change SDT pack texts"
    );
}
