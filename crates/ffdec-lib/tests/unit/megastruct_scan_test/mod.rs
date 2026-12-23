// SPDX-License-Identifier: LGPL-3.0-or-later
//! Megastruct source scan gate for
//! `crates/ffdec-lib/src` (the syn walk lives in
//! `census`): fails on Java-god-class-shaped types
//! and mechanical-split naming:
//!
//! - `mega:<Type>`: a struct type with more than 12
//!   fields, or more than 25 inherent methods across
//!   all impl blocks, or more than 800 lines of impl
//!   blocks (impls bucketed onto the defining file by
//!   directory prefix, so same-named types in
//!   different modules stay separate; enums are not
//!   flagged here because each variant payload type
//!   is scanned on its own).
//! - `borrowed-bundle`: a struct with more than 8
//!   fields where at least half are lifetime
//!   references (an argument bundle passed to one
//!   function's phases, not a data type).
//! - `mech-name`: an item (fn, type, mod) or file
//!   stem named by mechanical split (`_part`,
//!   `_rest`, `_tail`, `_inner`, `_more`, `_late`,
//!   `_cont`, `_helper`, `_impl`, `_body`, `_args`,
//!   `_step`, `_v2`, numbered, `_old`/`_new` twins).
//!
//! Violations are compared against
//! `tests/megastruct_allowlist.txt`
//! (`pattern|relpath|count|reason` lines, sorted);
//! the allowlist is shrink-only. Final state: empty
//! allowlist, or every remaining entry carries a
//! site-specific invariant reason. Totals are pinned
//! by `EXPECTED_MEGA` / `EXPECTED_BORROWED` /
//! `EXPECTED_MECH`.
//!
//! Set `MEGASTRUCT_PRINT=1` to print the ranked
//! survey table instead of asserting. Regenerate
//! after an intentional shrink with
//! `MEGASTRUCT_SCAN_BLESS=1` set (existing reasons
//! are preserved), then lower the `EXPECTED_*`
//! constants to the printed totals.

mod census;

use std::collections::BTreeMap;
use std::path::PathBuf;

use census::{MAX_FIELDS, MAX_IMPL_LINES, MAX_METHODS, Survey, lib_src, survey, totals};

/// Splits a CamelCase or snake_case identifier into
/// lowercase snake segments.
fn segments(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c == '_' {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        if c.is_ascii_uppercase()
            && !cur.is_empty()
            && (i == 0
                || !chars[i - 1].is_ascii_uppercase()
                || chars.get(i + 1).is_some_and(char::is_ascii_lowercase))
        {
            out.push(std::mem::take(&mut cur));
        }
        cur.push(c.to_ascii_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Mechanical-split name predicate (suffix/prefix
/// families only; see module doc).
fn is_mechanical_name(name: &str) -> bool {
    let segs = segments(name);
    if segs.len() < 2 {
        return false;
    }
    let snake = segs.join("_");
    if snake.starts_with("part_") || snake.starts_with("inner_") {
        return true;
    }
    let last = &segs[segs.len() - 1];
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    for prefix in ["part", "rest", "cont"] {
        if last == prefix || (last.starts_with(prefix) && digits(&last[prefix.len()..])) {
            return true;
        }
    }
    matches!(
        last.as_str(),
        "tail"
            | "inner"
            | "more"
            | "late"
            | "helper"
            | "helpers"
            | "impl"
            | "body"
            | "args"
            | "step"
            | "v2"
            | "old"
            | "new"
    ) || digits(last)
}

fn type_is_reference(ty: &syn::Type) -> bool {
    matches!(ty, syn::Type::Reference(_))
}

fn type_has_owner(ty: &syn::Type) -> bool {
    fn walk(ty: &syn::Type, out: &mut bool) {
        if *out {
            return;
        }
        match ty {
            syn::Type::Path(tp) => {
                for seg in &tp.path.segments {
                    let name = seg.ident.to_string();
                    if name == "Rc" || name == "RefCell" || name == "Cell" {
                        *out = true;
                        return;
                    }
                    if let syn::PathArguments::AngleBracketed(args) = &seg.arguments {
                        for arg in &args.args {
                            if let syn::GenericArgument::Type(inner) = arg {
                                walk(inner, out);
                            }
                        }
                    }
                }
            }
            syn::Type::Reference(r) => walk(&r.elem, out),
            syn::Type::Paren(p) => walk(&p.elem, out),
            syn::Type::Group(g) => walk(&g.elem, out),
            syn::Type::Slice(s) => walk(&s.elem, out),
            syn::Type::Array(a) => walk(&a.elem, out),
            syn::Type::Tuple(t) => {
                for e in &t.elems {
                    walk(e, out);
                }
            }
            _ => {}
        }
    }
    let mut out = false;
    walk(ty, &mut out);
    out
}

pub(super) fn count_fields<'a>(fs: impl Iterator<Item = &'a syn::Field>) -> (usize, usize, usize) {
    let fs: Vec<&syn::Field> = fs.collect();
    (
        fs.len(),
        fs.iter().filter(|f| type_is_reference(&f.ty)).count(),
        fs.iter().filter(|f| type_has_owner(&f.ty)).count(),
    )
}

/// Longest common directory-component prefix length
/// between two `src`-relative file paths.
pub(super) fn common_dir_prefix(a: &str, b: &str) -> usize {
    fn dir(p: &str) -> &str {
        p.rsplit_once('/').map_or("", |(d, _)| d)
    }
    dir(a)
        .split('/')
        .zip(dir(b).split('/'))
        .take_while(|(x, y)| x == y)
        .count()
}

/// Megastruct offenders permitted now.
const EXPECTED_MEGA: usize = 106;

/// Borrowed-bundle offenders permitted now.
const EXPECTED_BORROWED: usize = 92;

/// Mechanical-name offenders permitted now.
const EXPECTED_MECH: usize = 823;

fn allowlist_path() -> PathBuf {
    lib_src()
        .parent()
        .expect("package dir")
        .join("tests/megastruct_allowlist.txt")
}

fn load_allowlist() -> BTreeMap<String, (usize, String)> {
    let path = allowlist_path();
    let mut map = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(&path) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.splitn(4, '|');
            let pattern = parts.next().expect("pattern field");
            let file = parts.next().expect("file field");
            let count: usize = parts.next().expect("count field").parse().expect("count");
            let reason = parts.next().expect("reason field").trim();
            assert!(!reason.is_empty(), "allowlist line without reason: {line}");
            map.insert(format!("{pattern}|{file}"), (count, reason.to_string()));
        }
    }
    map
}

fn print_survey(found: &Survey) {
    let (mega, borrowed_total, mech_total) = totals(&found.counts);
    println!(
        "megastruct survey: mega={mega} borrowed-bundle={borrowed_total} mech-name={mech_total}"
    );
    println!("type fields refs owners methods traitimpls impllines defs");
    let mut ranked: Vec<(&String, &census::TypeStats)> = found
        .types
        .iter()
        .filter(|((_, file), s)| {
            !file.is_empty()
                && (s.fields > MAX_FIELDS
                    || s.inherent_methods > MAX_METHODS
                    || s.impl_lines > MAX_IMPL_LINES)
        })
        .map(|((name, _), s)| (name, s))
        .collect();
    ranked.sort_by_key(|(_, s)| {
        std::cmp::Reverse((
            s.impl_lines / MAX_IMPL_LINES,
            s.inherent_methods / MAX_METHODS,
            s.fields / MAX_FIELDS,
        ))
    });
    for (name, s) in &ranked {
        let defs = s
            .defs
            .iter()
            .map(|(f, l, _)| format!("{f}:{l}"))
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "{name} {} {} {} {} {} {} {}",
            s.fields,
            s.ref_fields,
            s.owner_fields,
            s.inherent_methods,
            s.trait_impls,
            s.impl_lines,
            defs
        );
    }
    println!("borrowed-bundle:");
    for (file, label, line) in &found.borrowed {
        println!("  {file}:{line} {label}");
    }
    println!("mech-name by name:");
    let mut by_name: BTreeMap<String, usize> = BTreeMap::new();
    for (_, n) in &found.mech_names {
        *by_name.entry(n.clone()).or_default() += 1;
    }
    for (name, n) in &by_name {
        println!("  {name} x{n}");
    }
}

fn bless_allowlist(found: &Survey, found_totals: (usize, usize, usize)) -> ! {
    let (total_mega, total_borrowed, total_mech) = found_totals;
    let old = load_allowlist();
    let mut lines = vec![
        "# pattern|relpath|count|reason (generated by megastruct_scan_test bless)\n".to_string(),
    ];
    for key in found.counts.keys() {
        let (pattern, file) = key.split_once('|').expect("key fields");
        let n = found.counts[key];
        let reason = match old.get(key) {
            Some((_, r)) => r.clone(),
            None => format!("pending dissolution in {file}"),
        };
        lines.push(format!("{pattern}|{file}|{n}|{reason}\n"));
    }
    std::fs::write(allowlist_path(), lines.concat()).expect("write allowlist");
    panic!(
        "blessed allowlist with mega={total_mega} borrowed={total_borrowed} mech={total_mech}; \
         set EXPECTED_MEGA = {total_mega} and EXPECTED_BORROWED = {total_borrowed} and \
         EXPECTED_MECH = {total_mech} and remove MEGASTRUCT_SCAN_BLESS"
    );
}

fn assert_matches_allowlist(found: &Survey, found_totals: (usize, usize, usize)) {
    let (total_mega, total_borrowed, total_mech) = found_totals;
    let allow = load_allowlist();
    let allow_counts: BTreeMap<String, usize> =
        allow.iter().map(|(k, (n, _))| (k.clone(), *n)).collect();
    let (allow_mega, allow_borrowed, allow_mech) = totals(&allow_counts);
    assert_eq!(
        total_mega, EXPECTED_MEGA,
        "mega total {total_mega} != EXPECTED_MEGA {EXPECTED_MEGA}"
    );
    assert_eq!(
        total_borrowed, EXPECTED_BORROWED,
        "borrowed total {total_borrowed} != EXPECTED_BORROWED {EXPECTED_BORROWED}"
    );
    assert_eq!(
        total_mech, EXPECTED_MECH,
        "mech total {total_mech} != EXPECTED_MECH {EXPECTED_MECH}"
    );
    assert_eq!(allow_mega, EXPECTED_MEGA, "allowlist mega drift");
    assert_eq!(
        allow_borrowed, EXPECTED_BORROWED,
        "allowlist borrowed drift"
    );
    assert_eq!(allow_mech, EXPECTED_MECH, "allowlist mech drift");

    if found.counts != allow_counts {
        let mut lines = vec![format!(
            "megastruct scan drift: mega {total_mega}, borrowed {total_borrowed}, mech {total_mech}\nnew/changed:\n"
        )];
        for (key, n) in &found.counts {
            match allow_counts.get(key) {
                Some(&a) if a == *n => {}
                Some(&a) => lines.push(format!("  {key}: found {n}, allowlisted {a}\n")),
                None => lines.push(format!("  {key}: found {n}, not allowlisted\n")),
            }
        }
        for (key, a) in &allow_counts {
            if !found.counts.contains_key(key) {
                lines.push(format!(
                    "  {key}: allowlisted {a}, no longer found (shrink EXPECTED_*)\n"
                ));
            }
        }
        panic!("{}", lines.concat());
    }
}

#[test]
fn megastruct_scan_matches_allowlist() {
    let found = survey();
    let found_totals = totals(&found.counts);
    if std::env::var_os("MEGASTRUCT_PRINT").is_some() {
        print_survey(&found);
        return;
    }
    if std::env::var_os("MEGASTRUCT_SCAN_BLESS").is_some() {
        bless_allowlist(&found, found_totals);
    }
    assert_matches_allowlist(&found, found_totals);
}
