//! Batch2 Parse1 schedule tests (FLEX-1 slices 7/10):
//! grouped parse1 against one snapshot changes MultiName
//! promotion outcomes (slice-7 hazard), and Asc parse1
//! itself reads sibling registrations made between
//! parse1s (slice-10 blocker for deferred promotion).

use flex_compiler_core::{AscAdapter, CompilationUnit, Source, SubCompiler, SymbolTable, mime};

/// Mirror of `driver/resolve.rs::resolve_inheritance` promotion
/// (definitions registration + MultiName promotion), for the
/// schedule simulation below.
fn register_and_promote(units: &mut [CompilationUnit], symbols: &mut SymbolTable) {
    for unit in units.iter() {
        for definition in unit.defs.definitions().collect::<Vec<_>>() {
            let dotted = definition.to_string();
            symbols.define_str(&dotted, &unit.source_name.clone());
        }
    }
    for unit in units.iter_mut() {
        if unit.resolve_state.inheritance.is_empty() {
            continue;
        }
        let pending = std::mem::take(&mut unit.resolve_state.inheritance);
        let mut remaining = Vec::new();
        let mut qnames = Vec::new();
        for multi in &pending {
            if let Some(qname) = symbols.is_multi_name_resolved(multi) {
                unit.resolve_state
                    .inheritance_history
                    .push((multi.clone(), qname));
                qnames.push(qname);
                continue;
            }
            let mut found: Option<flex_ids::QName> = None;
            let mut ambiguous: Option<flex_ids::QName> = None;
            for ns in &multi.namespaces {
                let Some(_src) = symbols.find_source_by_qname(&multi.candidate_qname(*ns)) else {
                    continue;
                };
                let qname = multi.candidate_qname(*ns);
                match &found {
                    None => found = Some(qname),
                    Some(first) if *first != qname => ambiguous = Some(qname),
                    Some(_) => {}
                }
                if ambiguous.is_some() {
                    break;
                }
            }
            match (found, ambiguous) {
                (Some(qname), None) => {
                    // `register_qname` would define an already-defined
                    // QName (first-wins no-op), so it is elided here.
                    symbols.register_multi_name(multi, &qname);
                    unit.resolve_state
                        .inheritance_history
                        .push((multi.clone(), qname));
                    qnames.push(qname);
                }
                (Some(first), Some(second)) => {
                    unit.resolve_state
                        .ambiguous
                        .push((multi.clone(), first, second));
                    remaining.push(multi.clone());
                }
                _ => remaining.push(multi.clone()),
            }
        }
        unit.resolve_state.inheritance = remaining;
        for qname in qnames {
            unit.deps
                .add_kinded(qname, flex_ids::DepKinds::from_codes("i"));
        }
    }
}

fn hazard_specs() -> Vec<(&'static str, String)> {
    vec![
        (
            "pkg/Uses.as",
            "package pkg { public class Uses extends Worker {} }".to_string(),
        ),
        (
            "pkg/Worker.as",
            "package pkg { public class Worker {} }".to_string(),
        ),
        (
            "Worker.as",
            "package { public class Worker {} }".to_string(),
        ),
    ]
}

/// Slice-2 hazard, proven: grouping parse1s against one snapshot
/// changes MultiName promotion outcomes vs the serial
/// interleave (register+promote after each parse1). Hence
/// batch2 `Parse1` stays serial.
#[test]
fn parse1_grouping_changes_promotion_outcomes() {
    let specs = hazard_specs();
    let sources: Vec<Source> = specs
        .iter()
        .map(|(n, t)| Source::inline(*n, mime::AS, t.clone()))
        .collect();
    let asc = AscAdapter::new().with_strict(false);

    // Serial schedule: parse1, register+promote, parse1, ...
    let mut serial_units: Vec<CompilationUnit> =
        sources.iter().map(CompilationUnit::for_source).collect();
    let mut serial_symbols = SymbolTable::default();
    for i in 0..sources.len() {
        asc.parse1(&sources[i], &mut serial_units[i], &mut serial_symbols)
            .expect("serial parse1");
        register_and_promote(&mut serial_units, &mut serial_symbols);
    }
    let uses_serial = &serial_units[0];
    assert!(
        uses_serial
            .resolve_state
            .inheritance_history
            .iter()
            .any(|(_, q)| *q == flex_ids::QName::parse_any("pkg.Worker")),
        "serial schedule must promote Uses extends Worker to pkg.Worker: {:?}",
        uses_serial.resolve_state.inheritance_history
    );
    assert!(uses_serial.resolve_state.ambiguous.is_empty());

    // Grouped schedule: parse1_batch against the empty snapshot,
    // one register+promote afterwards.
    let mut grouped_units: Vec<CompilationUnit> =
        sources.iter().map(CompilationUnit::for_source).collect();
    let mut grouped_symbols = SymbolTable::default();
    let empty = SymbolTable::default();
    let mut items: Vec<(&Source, &mut CompilationUnit)> =
        sources.iter().zip(grouped_units.iter_mut()).collect();
    for result in asc
        .parse1_batch(&mut items, &empty, 4)
        .expect("batch parse1")
    {
        result.expect("grouped parse1");
    }
    drop(items);
    register_and_promote(&mut grouped_units, &mut grouped_symbols);
    let uses_grouped = &grouped_units[0];
    assert!(
        !uses_grouped.resolve_state.ambiguous.is_empty(),
        "grouped schedule must turn ambiguous (pkg.Worker + Worker): hist={:?}",
        uses_grouped.resolve_state.inheritance_history
    );
    assert!(
        !uses_grouped
            .resolve_state
            .inheritance_history
            .iter()
            .any(|(_, q)| *q == flex_ids::QName::parse_any("pkg.Worker")),
        "grouped schedule must not promote to pkg.Worker"
    );
}

/// Slice-10 audit probe: Asc `parse1` itself reads the catalog
/// (dependency census + metadata-type gate), so parsing B
/// after A's definitions are registered must differ from
/// parsing both against the empty snapshot. This is the
/// blocker for naive deferred-promotion batch2 Parse1
/// grouping (see the slice-10 section in parallelize.md).
#[test]
fn parse1_reads_sibling_definitions() {
    let specs: Vec<(&str, String)> = vec![
        (
            "pkg/Alpha.as",
            "package pkg { public class Alpha { public var x:int; } }".to_string(),
        ),
        (
            "pkg/Beta.as",
            "package pkg { import pkg.Alpha; public class Beta { \
             [ArrayElementType(\"pkg.Alpha\")] public var items:Array; \
             public var a:Alpha; } }"
                .to_string(),
        ),
    ];
    let sources: Vec<Source> = specs
        .iter()
        .map(|(n, t)| Source::inline(*n, mime::AS, t.clone()))
        .collect();
    let asc = AscAdapter::new().with_strict(false);

    // Serial interleave: parse A, register, parse B.
    let mut serial_units: Vec<CompilationUnit> =
        sources.iter().map(CompilationUnit::for_source).collect();
    let mut serial_symbols = SymbolTable::default();
    asc.parse1(&sources[0], &mut serial_units[0], &mut serial_symbols)
        .expect("serial parse1 A");
    register_and_promote(&mut serial_units, &mut serial_symbols);
    asc.parse1(&sources[1], &mut serial_units[1], &mut serial_symbols)
        .expect("serial parse1 B");

    // Grouped: parse1_batch against the empty snapshot.
    let mut grouped_units: Vec<CompilationUnit> =
        sources.iter().map(CompilationUnit::for_source).collect();
    let empty = SymbolTable::default();
    let mut items: Vec<(&Source, &mut CompilationUnit)> =
        sources.iter().zip(grouped_units.iter_mut()).collect();
    for result in asc
        .parse1_batch(&mut items, &empty, 4)
        .expect("batch parse1")
    {
        result.expect("grouped parse1");
    }
    drop(items);

    let serial_beta = &serial_units[1];
    let grouped_beta = &grouped_units[1];
    // Serial interleave: Beta's parse1 census sees pkg.Alpha
    // (registered from Alpha's parse1), so the dependency is
    // recorded. Grouped against the empty snapshot it is not.
    assert_eq!(
        serial_beta
            .deps
            .names()
            .map(|q| q.to_string())
            .collect::<Vec<_>>(),
        ["pkg.Alpha"]
    );
    assert_eq!(
        serial_beta
            .deps
            .list
            .iter()
            .map(|dep| dep.kind.to_code_string())
            .collect::<Vec<_>>(),
        ["se"]
    );
    assert!(
        grouped_beta.deps.list.is_empty(),
        "grouped parse1 must miss the sibling dependency: {:?}",
        grouped_beta.deps.list.clone()
    );
}
