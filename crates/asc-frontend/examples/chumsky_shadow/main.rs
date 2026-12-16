//! Shadow scorer (not production code): runs every AS3-bearing fabricated-corpus input (plus, with `--blessed`, the blessed SDK sources) through both the production parser (`parse_all`) and the chumsky spike, comparing accept/reject, AST shape (spans stripped), first diagnostic, and error counts.
//! Run: `cargo run --release -p asc-frontend --features chumsky-spike --example chumsky_shadow [--blessed]`
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "comparison tool: fail loudly on bugs"
)]

mod extract;

use asc_frontend::ast::Program;
use asc_frontend::parser::{parse_all_handwritten as parse_all, ParseError};
use extract::script_bodies;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Debug shape with every `Span { ... }` removed.
fn shape<T: std::fmt::Debug + ?Sized>(value: &T) -> String {
    let raw = format!("{value:?}");
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw.as_str();
    while let Some(idx) = rest.find("Span {") {
        out.push_str(&rest[..idx]);
        out.push_str("Span");
        let Some(end) = rest[idx..].find('}') else {
            break;
        };
        rest = &rest[idx + end + 1..];
    }
    out.push_str(rest);
    out
}

fn first_diag(errors: &[ParseError]) -> Option<String> {
    errors
        .first()
        .map(|e| format!("{}:{}: {}", e.line, e.column, e.message))
}

/// One scored input.
struct Input {
    area: String,
    case_id: String,
    label: String,
    src: String,
    lossy: bool,
    /// Whole compilation unit (`.as`) vs script fragment (`.mxml` body).
    unit: bool,
}

fn read_lossy(path: &Path) -> Option<(String, bool)> {
    let bytes = std::fs::read(path).ok()?;
    match String::from_utf8(bytes.clone()) {
        Ok(s) => Some((s, false)),
        Err(_) => Some((String::from_utf8_lossy(&bytes).into_owned(), true)),
    }
}

fn walk(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, files);
        } else {
            files.push(path);
        }
    }
}

fn collect_dir_inputs(area: &str, case_dir: &Path, out: &mut Vec<Input>) {
    let case_id = case_dir
        .file_name()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let mut files: Vec<PathBuf> = Vec::new();
    walk(case_dir, &mut files);
    files.sort();
    for file in files {
        let ext = file
            .extension()
            .map_or_else(String::new, |e| e.to_string_lossy().to_lowercase());
        let fname = file
            .file_name()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let Some((text, lossy)) = read_lossy(&file) else {
            continue;
        };
        match ext.as_str() {
            "as" => out.push(Input {
                area: area.to_string(),
                case_id: case_id.clone(),
                label: fname,
                src: text,
                lossy,
                unit: true,
            }),
            "mxml" => {
                for (n, body) in script_bodies(&text).into_iter().enumerate() {
                    out.push(Input {
                        area: area.to_string(),
                        case_id: case_id.clone(),
                        label: format!("{fname}#script{n}"),
                        src: body,
                        lossy,
                        unit: false,
                    });
                }
            }
            _ => {}
        }
    }
}

/// Minimal `spec.json` field extraction (`"src": "..."` / `"kind": "..."`).
fn spec_field(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\": \"");
    let start = text.find(&needle)? + needle.len();
    let end = text[start..].find('"')? + start;
    Some(text[start..end].to_string())
}

fn collect_blessed(root: &Path, out: &mut Vec<Input>) {
    let cases = root.join("tests/blessed/cases");
    let Ok(entries) = std::fs::read_dir(&cases) else {
        return;
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        let case_id = dir
            .file_name()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let Ok(spec) = std::fs::read_to_string(dir.join("spec.json")) else {
            continue;
        };
        let (Some(kind), Some(src_rel)) = (spec_field(&spec, "kind"), spec_field(&spec, "src"))
        else {
            continue;
        };
        let path = root.join("apache-flex-sdk-4.16.1-src").join(&src_rel);
        let Some((text, lossy)) = read_lossy(&path) else {
            continue;
        };
        match kind.as_str() {
            "mxml" => {
                for (n, body) in script_bodies(&text).into_iter().enumerate() {
                    out.push(Input {
                        area: "blessed-mxml".to_string(),
                        case_id: case_id.clone(),
                        label: format!("{src_rel}#script{n}"),
                        src: body,
                        lossy,
                        unit: false,
                    });
                }
            }
            "as" => out.push(Input {
                area: "blessed-as".to_string(),
                case_id: case_id.clone(),
                label: src_rel,
                src: text,
                lossy,
                unit: true,
            }),
            _ => {}
        }
    }
}

/// Find the workspace root (ancestor containing `tests/fabricated`).
fn find_root() -> PathBuf {
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if dir.join("tests/fabricated").is_dir() {
            return dir;
        }
        if !dir.pop() {
            break;
        }
    }
    PathBuf::from(".")
}

fn shape_note(prod: &Program, spike_stmts: &[asc_frontend::ast::Stmt]) -> String {
    if !prod.packages.is_empty() {
        format!("prod_packages={}", prod.packages.len())
    } else if shape(&prod.statements) == shape(spike_stmts) {
        "shape_eq".to_string()
    } else {
        "statements_differ".to_string()
    }
}

fn run_spike(
    input: &Input,
    prod: &Result<Program, Vec<ParseError>>,
) -> (Option<String>, Vec<ParseError>, String, bool) {
    if input.unit {
        let (spike_prog, errs) = asc_frontend::parser::chumsky_spike::parse_unit(&input.src);
        let note = match &prod {
            Ok(program) => format!(
                "prod_packages={} spike_packages={}",
                program.packages.len(),
                spike_prog.as_ref().map_or(0, |p| p.packages.len())
            ),
            Err(_) => String::new(),
        };
        let eq = match (&prod, &spike_prog) {
            (Ok(program), Some(spike)) => shape(program) == shape(spike),
            _ => false,
        };
        (spike_prog.as_ref().map(shape), errs, note, eq)
    } else {
        let (stmts, errs) = asc_frontend::parser::chumsky_spike::parse_program(&input.src);
        let note = match (&prod, &stmts) {
            (Ok(program), Some(stmts)) => shape_note(program, stmts),
            _ => String::new(),
        };
        let eq = match (&prod, &stmts) {
            (Ok(program), Some(stmts)) => {
                program.packages.is_empty() && shape(&program.statements) == shape(stmts)
            }
            _ => false,
        };
        (stmts.as_ref().map(shape), errs, note, eq)
    }
}

fn score(input: &Input, counts: &mut BTreeMap<String, usize>) {
    let prod = parse_all(&input.src);
    let (spike_shape, spike_errors, shape_note_str, shape_eq) = run_spike(input, &prod);
    let lossy = if input.lossy { " lossy" } else { "" };
    let category = match (&prod, spike_shape.as_ref(), spike_errors.is_empty()) {
        (Ok(_), Some(_), true) => {
            if shape_eq {
                "AGREE_OK_SHAPE"
            } else {
                println!(
                    "DISAGREE\t{}\t{}\t{}\tSHAPE_DIFF\t{}{}",
                    input.area, input.case_id, input.label, shape_note_str, lossy
                );
                "AGREE_OK_SHAPE_DIFF"
            }
        }
        (Ok(_), Some(_), false) => {
            println!(
                "DISAGREE\t{}\t{}\t{}\tPROD_OK_SPIKE_ERR\t{}\tprod_shape={}\tn_spike={}{}",
                input.area,
                input.case_id,
                input.label,
                first_diag(&spike_errors).unwrap_or_default(),
                shape_note_str,
                spike_errors.len(),
                lossy
            );
            "PROD_OK_SPIKE_ERR"
        }
        (Ok(_), None, _) => {
            println!(
                "DISAGREE\t{}\t{}\t{}\tPROD_OK_SPIKE_NO_OUTPUT\tspike_first={}{}",
                input.area,
                input.case_id,
                input.label,
                first_diag(&spike_errors).unwrap_or_default(),
                lossy
            );
            "PROD_OK_SPIKE_ERR"
        }
        (Err(prod_errors), _, true) => {
            println!(
                "DISAGREE\t{}\t{}\t{}\tPROD_ERR_SPIKE_OK\tprod_first={}\tn_prod={}{}",
                input.area,
                input.case_id,
                input.label,
                first_diag(prod_errors).unwrap_or_default(),
                prod_errors.len(),
                lossy
            );
            "PROD_ERR_SPIKE_OK"
        }
        (Err(prod_errors), _, false) => {
            if first_diag(prod_errors) == first_diag(&spike_errors) {
                "AGREE_ERR_DIAG"
            } else {
                println!(
                    "DISAGREE\t{}\t{}\t{}\tDIAG_DIFF\tprod={} (n={}) spike={} (n={}){}",
                    input.area,
                    input.case_id,
                    input.label,
                    first_diag(prod_errors).unwrap_or_default(),
                    prod_errors.len(),
                    first_diag(&spike_errors).unwrap_or_default(),
                    spike_errors.len(),
                    lossy
                );
                "AGREE_ERR_DIAG_DIFF"
            }
        }
    };
    // Soft metric (deferred per scope policy): error-count parity on both-rejected inputs.
    if let Err(prod_errors) = &prod {
        let key = if category.starts_with("AGREE_ERR") {
            if prod_errors.len() == spike_errors.len() {
                "COUNT_EQ"
            } else {
                "COUNT_DIFF"
            }
        } else {
            "COUNT_DIFF"
        };
        if key == "COUNT_DIFF" && std::env::args().any(|arg| arg == "--error-details") {
            println!(
                "ERROR_DETAILS\t{}\t{}\t{}\nsource:\n{}\nhandwritten: {prod_errors:#?}\nchumsky: {spike_errors:#?}",
                input.area, input.case_id, input.label, input.src
            );
        }
        *counts.entry(format!("{}\t{key}", input.area)).or_insert(0) += 1;
    }
    *counts
        .entry(format!("{}\t{}", input.area, category))
        .or_insert(0) += 1;
    *counts
        .entry(format!("{}\tTOTAL_INPUTS", input.area))
        .or_insert(0) += 1;
}

fn main() {
    let blessed = std::env::args().any(|a| a == "--blessed");
    let root = find_root();
    let mut inputs: Vec<Input> = Vec::new();
    let mut case_totals: BTreeMap<String, usize> = BTreeMap::new();
    for area in [
        "as3",
        "cli-config",
        "css-media",
        "link-swc",
        "mutation",
        "mxml",
    ] {
        let cases = root.join("tests/fabricated").join(area).join("cases");
        let Ok(entries) = std::fs::read_dir(&cases) else {
            continue;
        };
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        *case_totals.entry(area.to_string()).or_insert(0) += dirs.len();
        for dir in &dirs {
            collect_dir_inputs(area, dir, &mut inputs);
        }
    }
    if blessed {
        collect_blessed(&root, &mut inputs);
    }
    println!(
        "# inputs={} lossy={}",
        inputs.len(),
        inputs.iter().filter(|i| i.lossy).count()
    );
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (idx, input) in inputs.iter().enumerate() {
        if idx % 100 == 0 {
            eprintln!("# progress {idx}/{}", inputs.len());
        }
        score(input, &mut counts);
    }
    println!("== per-area summary ==");
    println!("area\tcases_total\tinputs\tAGREE_OK_SHAPE\tAGREE_OK_SHAPE_DIFF\tPROD_OK_SPIKE_ERR\tPROD_ERR_SPIKE_OK\tAGREE_ERR_DIAG\tAGREE_ERR_DIAG_DIFF\tCOUNT_EQ\tCOUNT_DIFF");
    let mut areas: Vec<String> = counts
        .keys()
        .filter_map(|k| k.split('\t').next().map(str::to_string))
        .collect();
    areas.sort();
    areas.dedup();
    for area in &areas {
        let get = |cat: &str| counts.get(&format!("{area}\t{cat}")).copied().unwrap_or(0);
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            area,
            case_totals.get(area).copied().unwrap_or(0),
            get("TOTAL_INPUTS"),
            get("AGREE_OK_SHAPE"),
            get("AGREE_OK_SHAPE_DIFF"),
            get("PROD_OK_SPIKE_ERR"),
            get("PROD_ERR_SPIKE_OK"),
            get("AGREE_ERR_DIAG"),
            get("AGREE_ERR_DIAG_DIFF"),
            get("COUNT_EQ"),
            get("COUNT_DIFF"),
        );
    }
}
