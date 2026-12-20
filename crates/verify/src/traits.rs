//! Duplicate trait-slot scan over the unified decoded model.
//!
//! Slot ids are unique per trait container (instance/class/script/
//! body), not per ABC file — different classes legitimately reuse
//! slot 1.

use std::collections::HashSet;

use ash_abc_core::model::{Abc, Trait};

type ScanResult<T> = Result<T, String>;

fn scan_traits(traits: &[Trait], label: &str, out: &mut Vec<(String, u32)>) {
    let mut seen = HashSet::new();
    for (index, t) in traits.iter().enumerate() {
        let slot = matches!(t.wire_tag(), 0x00 | 0x04 | 0x05 | 0x06).then_some(t.slot_or_disp);
        // Slot id 0 means "no slot" in AVM2 and the reference compiler
        // emits it repeatedly (verified against a Java-mxmlc SWF); it
        // is not an allocated slot, so it cannot be a uniqueness
        // violation.
        if let Some(id) = slot
            && id != 0
            && !seen.insert(id)
        {
            out.push((format!("{label}#{index}"), id));
        }
    }
}

/// All duplicate `(container, slot_id)` pairs in one ABC image.
pub(crate) fn duplicate_slots(bytes: &[u8]) -> ScanResult<Vec<(String, u32)>> {
    let file: Abc = ash_abc_core::model::decode(bytes).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for (i, inst) in file.instances.iter().enumerate() {
        scan_traits(&inst.traits, &format!("instance#{i}"), &mut out);
    }
    for (i, cls) in file.classes.iter().enumerate() {
        scan_traits(&cls.traits, &format!("class#{i}"), &mut out);
    }
    for (i, script) in file.scripts.iter().enumerate() {
        scan_traits(&script.traits, &format!("script#{i}"), &mut out);
    }
    for (i, body) in file.bodies.iter().enumerate() {
        scan_traits(&body.traits, &format!("body#{i}"), &mut out);
    }
    Ok(out)
}
