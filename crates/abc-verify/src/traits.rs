//! Duplicate trait-slot scan over raw ABC sections.
//!
//! `abc::AbcFile` boundary-walks trait sections but does not expose trait
//! records publicly, so this module re-walks the four trait-bearing sections
//! with the public `abc::Reader`, mirroring `AbcFile::walk_traits`. Slot ids
//! are unique per trait container (instance/class/script/body), not per ABC
//! file — different classes legitimately reuse slot 1.

use std::collections::HashSet;

use abc::{AbcFile, Reader};

type ScanResult<T> = Result<T, String>;

fn scan_traits(r: &mut Reader<'_>, label: &str, out: &mut Vec<(String, u32)>) -> ScanResult<()> {
    let count = r.read_u30().map_err(|e| e.to_string())?;
    let mut seen = HashSet::new();
    for index in 0..count {
        r.read_u30().map_err(|e| e.to_string())?; // trait name
        let kind = r.read_u8().map_err(|e| e.to_string())?;
        let slot = match kind & 0x0f {
            0x00 | 0x06 => {
                let id = r.read_u30().map_err(|e| e.to_string())?;
                r.read_u30().map_err(|e| e.to_string())?; // type name
                let value = r.read_u30().map_err(|e| e.to_string())?;
                if value != 0 {
                    r.read_u8().map_err(|e| e.to_string())?; // value kind
                }
                Some(id)
            }
            0x01..=0x05 => {
                let id = r.read_u30().map_err(|e| e.to_string())?;
                r.read_u30().map_err(|e| e.to_string())?; // method / class ref
                if matches!(kind & 0x0f, 0x04 | 0x05) {
                    Some(id)
                } else {
                    None
                }
            }
            tag => return Err(format!("bad trait tag {tag} in {label}")),
        };
        if (kind >> 4) & 0x04 != 0 {
            let n = r.read_u30().map_err(|e| e.to_string())?;
            r.skip_entries(n).map_err(|e| e.to_string())?;
        }
        // Slot id 0 means "no slot" in AVM2 and the reference compiler emits
        // it repeatedly (verified against a Java-mxmlc SWF); it is not a
        // allocated slot, so it cannot be a uniqueness violation.
        if let Some(id) = slot
            && id != 0
            && !seen.insert(id)
        {
            out.push((format!("{label}#{index}"), id));
        }
    }
    Ok(())
}

/// All duplicate `(container, slot_id)` pairs in one ABC image.
pub(crate) fn duplicate_slots(bytes: &[u8]) -> ScanResult<Vec<(String, u32)>> {
    let file = AbcFile::decode(bytes).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for (name, start, _end) in &file.sections {
        let mut r = Reader::new(&file.tail);
        r.seek(*start).map_err(|e| e.to_string())?;
        match name.as_str() {
            "instances" => {
                for i in 0..file.counts.classes {
                    r.skip_entries(2).map_err(|e| e.to_string())?; // name, super
                    let flags = r.read_u8().map_err(|e| e.to_string())?;
                    if flags & 0x08 != 0 {
                        r.read_u30().map_err(|e| e.to_string())?; // protected ns
                    }
                    let interfaces = r.read_u30().map_err(|e| e.to_string())?;
                    r.skip_entries(interfaces).map_err(|e| e.to_string())?;
                    r.read_u30().map_err(|e| e.to_string())?; // iinit
                    scan_traits(&mut r, &format!("instance#{i}"), &mut out)?;
                }
            }
            "classes" => {
                for i in 0..file.counts.classes {
                    r.read_u30().map_err(|e| e.to_string())?; // cinit
                    scan_traits(&mut r, &format!("class#{i}"), &mut out)?;
                }
            }
            "scripts" => {
                for i in 0..file.counts.scripts {
                    r.read_u30().map_err(|e| e.to_string())?; // init
                    scan_traits(&mut r, &format!("script#{i}"), &mut out)?;
                }
            }
            "bodies" => {
                for i in 0..file.counts.bodies {
                    r.skip_entries(5).map_err(|e| e.to_string())?;
                    let code_len = r.read_u30().map_err(|e| e.to_string())? as usize;
                    r.skip(code_len).map_err(|e| e.to_string())?;
                    let exceptions = r.read_u30().map_err(|e| e.to_string())?;
                    let fields = if file.minor == 15 { 4 } else { 5 };
                    r.skip_entries(exceptions * fields)
                        .map_err(|e| e.to_string())?;
                    scan_traits(&mut r, &format!("body#{i}"), &mut out)?;
                }
            }
            _ => {}
        }
    }
    Ok(out)
}
