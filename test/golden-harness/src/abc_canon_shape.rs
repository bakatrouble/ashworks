//! Permutable registration-run shape for the `PHASEOUT-ORDER`
//! stale-hash bridge (see
//! `crate::abc_canon_hash::doabc_phaseout_order_shape`).

use crate::abc_canon_encode::{Canon, Instr, Opnd};

impl Canon {
    /// Count units in permutable runs: maximal consecutive
    /// sequences of >= 2 independent units — either assignment
    /// units `[object push][side-effect-free value][setproperty]`
    /// (style-declaration `this.<prop> = <literal>;` sequences),
    /// registration-call units `[pure instrs][callproperty]`
    /// (FlexInit style/module registrations), or string-pair
    /// object-literal entries `[pushstring key][convert_s]
    /// [pushstring value]` (generated locale-bundle content —
    /// `newobject` consumes the pairs into one object, so a
    /// permuted run is the same object) — whose operand keys
    /// are pairwise distinct. Emission order of all sequences is
    /// source/declaration order since phase-out batch 2 (formerly
    /// a Java HashMap/HashSet walk). Unit prefixes are restricted
    /// to pushes and property/local/scope reads — no nested calls
    /// or branches inside a unit — so the sequences are the known
    /// registration patterns, not arbitrary code.
    #[expect(
        clippy::too_many_lines,
        reason = "one-pass run scanner with four unit pattern parsers; splitting would obscure the shared scan state"
    )]
    pub(crate) fn permutable_assignment_triples(&self) -> usize {
        const SETPROPERTY: u8 = 0x61;
        fn is_object_push(op: u8) -> bool {
            // getlocal (0x62), getlocal0..3 (0xD0..0xD3).
            op == 0x62 || (0xD0..=0xD3).contains(&op)
        }
        fn is_pure_value(op: u8) -> bool {
            // Push block (0x20..=0x2F), getlex (0x60), getlocal
            // (0x62), getscopeobject (0x65), getproperty (0x66),
            // getslot (0x6C), findpropstrict (0x5D), getlocal0..3.
            (0x20..=0x2F).contains(&op)
                || matches!(op, 0x5D | 0x60 | 0x62 | 0x65 | 0x66 | 0x6C)
                || (0xD0..=0xD3).contains(&op)
        }
        // Parse one registration-call unit at `at`:
        // `[pure instrs][callproperty|callpropvoid mn]` (the
        // FlexInit inheriting-style/module registration sequences
        // whose order was a Java HashSet walk before phase-out).
        // On success returns (key, next index).
        fn call_unit_at(instrs: &[Instr], at: usize) -> Option<(&[u8], usize)> {
            let mut j = at;
            while is_pure_value(instrs.get(j).map_or(0, |i| i.op)) {
                j += 1;
            }
            if j == at {
                return None;
            }
            let call = instrs.get(j)?;
            if !matches!(call.op, 0x46 | 0x4F) {
                return None;
            }
            match call.ops.first() {
                Some(Opnd::PoolKey(key)) => Some((key.as_slice(), j + 1)),
                _ => None,
            }
        }
        // Parse one string-pair object-literal entry at `at`:
        // `[pushstring key][convert_s][pushstring value]`; the key
        // operand is the unit identity.
        fn literal_entry_at(instrs: &[Instr], at: usize) -> Option<(&[u8], usize)> {
            let key_instr = instrs.get(at)?;
            if key_instr.op != 0x2C || instrs.get(at + 1)?.op != 0x70 {
                return None;
            }
            if instrs.get(at + 2)?.op != 0x2C {
                return None;
            }
            match key_instr.ops.first() {
                Some(Opnd::PoolKey(key)) => Some((key.as_slice(), at + 3)),
                _ => None,
            }
        }
        // Parse one array-element unit at `at`: a lone
        // `pushstring` (FlexInit inheriting-style name arrays are
        // emitted as consecutive string pushes into `newarray`).
        fn pushstring_unit_at(instrs: &[Instr], at: usize) -> Option<(&[u8], usize)> {
            let instr = instrs.get(at)?;
            if instr.op != 0x2C {
                return None;
            }
            match instr.ops.first() {
                Some(Opnd::PoolKey(key)) => Some((key.as_slice(), at + 1)),
                _ => None,
            }
        }
        // Parse one assignment unit at `at`; on success returns
        // (key, next index).
        fn unit_at(instrs: &[Instr], at: usize) -> Option<(&[u8], usize)> {
            if !is_object_push(instrs.get(at)?.op) {
                return None;
            }
            let mut j = at + 1;
            if !is_pure_value(instrs.get(j)?.op) {
                return None;
            }
            while is_pure_value(instrs.get(j).map_or(0, |i| i.op)) {
                j += 1;
            }
            let set = instrs.get(j)?;
            if set.op != SETPROPERTY {
                return None;
            }
            match set.ops.first() {
                Some(Opnd::PoolKey(key)) => Some((key.as_slice(), j + 1)),
                _ => None,
            }
        }
        let mut total = 0usize;
        for body in &self.bodies {
            let instrs = &body.instrs;
            let mut i = 0usize;
            while i < instrs.len() {
                let parse = |at: usize| {
                    unit_at(instrs, at)
                        .or_else(|| call_unit_at(instrs, at))
                        .or_else(|| literal_entry_at(instrs, at))
                };
                let Some((_, first_next)) = parse(i) else {
                    i += 1;
                    continue;
                };
                let mut keys: Vec<&[u8]> = Vec::new();
                let mut j = i;
                while let Some((key, next)) = parse(j) {
                    if keys.contains(&key) {
                        break;
                    }
                    keys.push(key);
                    j = next;
                }
                if keys.len() >= 2 {
                    total += keys.len();
                    i = j;
                } else {
                    i = first_next;
                }
            }
            // Array-literal runs: >= 8 consecutive distinct
            // `pushstring` units (FlexInit style-name arrays). The
            // length floor keeps ordinary two-argument string calls
            // from qualifying.
            let mut run: Vec<&[u8]> = Vec::new();
            for instr in instrs {
                match pushstring_unit_at(std::slice::from_ref(instr), 0) {
                    Some((key, _)) if !run.contains(&key) => run.push(key),
                    _ => {
                        if run.len() >= 8 {
                            total += run.len();
                        }
                        run.clear();
                        if let Some((key, _)) = pushstring_unit_at(std::slice::from_ref(instr), 0) {
                            run.push(key);
                        }
                    }
                }
            }
            if run.len() >= 8 {
                total += run.len();
            }
        }
        total
    }
}
