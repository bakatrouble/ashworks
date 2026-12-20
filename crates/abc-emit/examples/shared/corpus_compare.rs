//! Whole-corpus ABC fidelity: reference `-optimize=false` per-unit DoABCs
//! vs the port emitter over every valid `as3` fabricated case.
//!
//! Measurement tool, not a gate: it always exits 0 on completion (2 on
//! environment misuse) and reports the byte-identical count the emitter
//! work drives up. The reference side shells out to the binary SDK
//! (`java-8` + `mxmlc.jar`); the port side parses and emits in-process
//! with debug names (`-optimize=false` shape) and the playerglobal
//! ancestor chains the reference dances walk.

/// How many reference compiles run at once (each forks a ~384 MB JVM).
const JOBS: usize = 8;

/// One valid `as3` case: id, main source, extra compiler flags.
pub struct Case {
    pub id: String,
    pub dir: PathBuf,
    pub main: String,
    pub flags: Vec<String>,
}

/// One compared unit: port bytes vs reference bytes (`None` = missing).
pub struct UnitOutcome {
    pub name: String,
    pub identical: bool,
    pub detail: String,
}

/// Whole-case outcome for the final report.
pub struct CaseOutcome {
    pub id: String,
    pub status: String,
    pub units: Vec<UnitOutcome>,
}

use super::byte_compare_dump::{mn_list, ns_list, pool_summary, string_head};
use super::corpus_stage::{
    AncestorSource, discover_cases, emit_ours, emit_reference, load_chains, parse_sources,
    reachable_units, read_texts, stage_case,
};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Compare one port/reference unit pair; the returned bool is byte identity.
fn compare_unit(ours: &[u8], ref_bytes: &[u8]) -> (bool, String) {
    if ours == ref_bytes {
        return (true, String::from("identical"));
    }
    let first = ours
        .iter()
        .zip(ref_bytes.iter())
        .position(|(a, b)| a != b)
        .unwrap_or(ours.len().min(ref_bytes.len()));
    let mut detail = format!(
        "len {} vs {}, first-diff {first}",
        ours.len(),
        ref_bytes.len()
    );
    if let (Ok(o), Ok(r)) = (
        ash_abc_core::UnifiedAbc::decode(ours),
        ash_abc_core::UnifiedAbc::decode(ref_bytes),
    ) {
        use std::fmt::Write as _;
        let os = o.counts();
        let rs = r.counts();
        let _ = write!(
            detail,
            "; methods {}/{} bodies {}/{} classes {}/{} scripts {}/{}",
            os.methods,
            rs.methods,
            os.bodies,
            rs.bodies,
            os.classes,
            rs.classes,
            os.scripts,
            rs.scripts
        );
        let _ = write!(detail, "; pool {}", pool_summary(&o.pool));
        let _ = write!(detail, " vs {}", pool_summary(&r.pool));
        let _ = write!(
            detail,
            "; strings {:?} vs {:?}",
            string_head(&o.pool, 8),
            string_head(&r.pool, 8)
        );
        let _ = write!(
            detail,
            "; ns {:?} vs {:?}",
            ns_list(&o.pool),
            ns_list(&r.pool)
        );
        let _ = write!(
            detail,
            "; mn {:?} vs {:?}",
            mn_list(&o.pool),
            mn_list(&r.pool)
        );
    }
    (false, detail)
}

/// Run one case end to end (stage, emit both sides, compare name-aligned).
/// Merged mode: the port side becomes one `frame1` blob, merged with the
/// default options (peephole on, debug names stripped), like the reference
/// default compile's `frame1` DoABC.
fn merged_frame(units: &[(String, Vec<u8>)]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let inputs: Vec<&[u8]> = units.iter().map(|(_, bytes)| bytes.as_slice()).collect();
    if inputs.is_empty() {
        return Err(String::from("no port units to merge"));
    }
    let merged = ash_abc_core::merge_abcs(&inputs, &ash_abc_core::MergeOptions::default())
        .map_err(|e| format!("merge: {e:?}"))?;
    Ok(vec![(String::from("frame1"), merged)])
}

/// Port-side units for one case: the per-unit emit, or the merged frame.
fn port_units(
    sources: &[(String, ash_asc_parser::ast::Program)],
    chains: &AncestorSource,
    main_stem: &str,
    texts: &[(String, String)],
    merged: bool,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let keep = reachable_units(sources, main_stem, texts);
    let units = emit_ours(sources, chains, main_stem, &keep);
    if merged {
        merged_frame(&units)
    } else {
        Ok(units)
    }
}

fn run_case(case: &Case, scratch: &Path, chains: &AncestorSource, merged: bool) -> CaseOutcome {
    let work = scratch.join(&case.id);
    if let Err(e) = stage_case(case, &work) {
        return CaseOutcome {
            id: case.id.clone(),
            status: format!("STAGE-FAIL {e}"),
            units: Vec::new(),
        };
    }
    let sources = parse_sources(&work);
    if sources.is_empty() {
        return CaseOutcome {
            id: case.id.clone(),
            status: String::from("SKIP no parseable sources"),
            units: Vec::new(),
        };
    }
    // The main stem (file name without `.as`) is never a placeholder:
    // the reference always compiles the target first.
    let main_stem = case
        .main
        .rsplit('/')
        .next_back()
        .unwrap_or(&case.main)
        .strip_suffix(".as")
        .unwrap_or(&case.main);
    let texts = read_texts(&work);
    let ours = match port_units(&sources, chains, main_stem, &texts, merged) {
        Ok(units) => units,
        Err(e) => {
            return CaseOutcome {
                id: case.id.clone(),
                status: format!("MERGE-FAIL {e}"),
                units: Vec::new(),
            };
        }
    };
    let refs = match emit_reference(case, &work, !merged) {
        Ok(units) => units,
        Err(e) => {
            return CaseOutcome {
                id: case.id.clone(),
                status: format!("REF-FAIL {e}"),
                units: Vec::new(),
            };
        }
    };
    // Keep both sides on disk for manual diffing (`FULL=1` pairwise runs).
    let ours_dir = work.join("ours");
    let ref_dir = work.join("ref");
    let _ = std::fs::create_dir_all(&ours_dir);
    let _ = std::fs::create_dir_all(&ref_dir);
    for (name, bytes) in &ours {
        let _ = std::fs::write(ours_dir.join(format!("{name}.abc")), bytes);
    }
    for (name, bytes) in &refs {
        let _ = std::fs::write(ref_dir.join(format!("{name}.ref.abc")), bytes);
    }
    let mut used = vec![false; refs.len()];
    let mut units = Vec::new();
    for (oname, obytes) in &ours {
        // Port names carry a `.ours` suffix on the file stem; reference
        // tags carry the class name. Strip the suffix, then fall back to
        // positional pairing for the unmatched (same rule as the pairwise
        // comparator).
        let stem = oname.strip_suffix(".ours").unwrap_or(oname);
        let mut pick: Option<usize> = refs.iter().position(|(r, _)| r == stem);
        if pick.is_none() {
            pick = used.iter().position(|u| !u);
        }
        if let Some(j) = pick {
            used[j] = true;
            let (identical, detail) = compare_unit(obytes, &refs[j].1);
            units.push(UnitOutcome {
                name: format!("{stem} vs {}", refs[j].0),
                identical,
                detail,
            });
        } else {
            units.push(UnitOutcome {
                name: format!("{stem} vs (no ref unit)"),
                identical: false,
                detail: String::from("port-only unit"),
            });
        }
    }
    for (j, (rname, _)) in refs.iter().enumerate() {
        if !used[j] {
            units.push(UnitOutcome {
                name: format!("(no port unit) vs {rname}"),
                identical: false,
                detail: String::from("ref-only unit"),
            });
        }
    }
    let identical = units.iter().filter(|u| u.identical).count();
    let status = if identical == units.len() && !units.is_empty() {
        String::from("IDENTICAL")
    } else {
        format!("DIFFER {identical}/{}", units.len())
    };
    CaseOutcome {
        id: case.id.clone(),
        status,
        units,
    }
}

/// Run the whole corpus (parallel reference compiles) and print the report.
/// Returns the `(identical, total)` unit count.
pub fn run_corpus(
    cases_dir: &Path,
    scratch: &Path,
    filter: Option<&str>,
    merged: bool,
) -> Result<(usize, usize), String> {
    let cases = discover_cases(cases_dir)?;
    let cases: Vec<Case> = cases
        .into_iter()
        .filter(|case| filter.is_none_or(|f| f.split(',').any(|part| case.id.contains(part))))
        .collect();
    if cases.is_empty() {
        return Err("no valid cases found".to_string());
    }
    std::fs::create_dir_all(scratch).map_err(|e| format!("mkdir {}: {e}", scratch.display()))?;
    let chains = load_chains();
    eprintln!(
        "corpus: {} valid cases, ancestor chains: {} supers",
        cases.len(),
        chains.supers.len()
    );
    let queue: Mutex<VecDeque<usize>> = Mutex::new((0..cases.len()).collect());
    let outcomes: Mutex<Vec<CaseOutcome>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..JOBS.min(cases.len()) {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().map_or(None, |mut q| q.pop_front());
                    let Some(i) = next else {
                        break;
                    };
                    let outcome = run_case(&cases[i], scratch, &chains, merged);
                    if let Ok(mut guard) = outcomes.lock() {
                        guard.push(outcome);
                    }
                }
            });
        }
    });
    let mut outcomes = outcomes.into_inner().map_err(|e| format!("join: {e}"))?;
    outcomes.sort_by(|a, b| a.id.cmp(&b.id));
    let mut identical_units = 0usize;
    let mut total_units = 0usize;
    let mut identical_cases = 0usize;
    for outcome in &outcomes {
        let same = outcome.units.iter().filter(|u| u.identical).count();
        identical_units += same;
        total_units += outcome.units.len();
        if outcome.status == "IDENTICAL" {
            identical_cases += 1;
        }
        println!("{}: {}", outcome.id, outcome.status);
        for unit in &outcome.units {
            if !unit.identical {
                println!("    {} {}", unit.name, unit.detail);
            }
        }
    }
    println!("byte-identical cases: {identical_cases}/{}", outcomes.len());
    println!("byte-identical units: {identical_units}/{total_units}");
    Ok((identical_units, total_units))
}
