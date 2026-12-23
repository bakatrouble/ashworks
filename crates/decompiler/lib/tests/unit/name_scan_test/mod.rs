// SPDX-License-Identifier: LGPL-3.0-or-later
//! Workspace name/lifetime source scan (the syn
//! walk lives in `census`): fails on
//! mechanical-split naming and excessive
//! lifetimes across every `crates/*/src` and
//! `bin/*/src` tree:
//!
//! - `mech-name`: an item (fn, type, mod) or file
//!   stem named by mechanical split (`_part`,
//!   `_rest`, `_tail`, `_inner`, `_more`, `_late`,
//!   `_cont`, `_helper`, `_impl`, `_body`, `_args`,
//!   `_step`, `_v2`, numbered, `_old`/`_new` twins;
//!   see `is_mechanical_name`, the same predicate
//!   the ffdec-local megastruct scan uses). Test
//!   file stems are flagged without parsing.
//! - `lifetime`: any item with more than 2
//!   explicit lifetime parameters (merge to one
//!   `'a` where the borrow checker allows,
//!   otherwise split the bundle by concern).
//! - `bigstruct`: any struct whose name ends in
//!   `Args`, `Walk`, or `Setup` with more than 8
//!   fields.
//!
//! Violations are compared against
//! `tests/name_allowlist.txt`
//! (`pattern|relpath|count|reason` lines, sorted;
//! workspace-relative paths). The allowlist is
//! shrink-only; every kept line needs a
//! site-specific reason (a domain term such as
//! `GraphPart`, or an invariant that cannot be
//! written otherwise). Totals are pinned by
//! `EXPECTED_MECH` / `EXPECTED_LIFETIME` /
//! `EXPECTED_BIGSTRUCT`.
//!
//! Set `NAME_SCAN_PRINT=1` to print every
//! violation as `pattern file:line name` instead
//! of asserting. Regenerate after an intentional
//! shrink with `NAME_SCAN_BLESS=1` set (existing
//! reasons are preserved), then lower the
//! `EXPECTED_*` constants to the printed totals.

mod census;

use std::collections::BTreeMap;
use std::path::PathBuf;

use census::{Survey, survey, totals, workspace_root};

/// Splits a CamelCase or snake_case identifier into
/// lowercase snake segments (mirrors the
/// megastruct scan predicate).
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

fn digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// Mechanical-split name predicate: suffix/prefix
/// families, plus single-segment `part2`-style
/// names (`part_<n>`/`rest<n>`/`cont<n>`).
fn is_mechanical_name(name: &str) -> bool {
    let segs = segments(name);
    if segs.len() < 2 {
        let Some(only) = segs.first() else {
            return false;
        };
        return ["part", "rest", "cont"]
            .iter()
            .any(|prefix| only.starts_with(prefix) && digits(&only[prefix.len()..]));
    }
    let snake = segs.join("_");
    if snake.starts_with("part_") || snake.starts_with("inner_") {
        return true;
    }
    let last = &segs[segs.len() - 1];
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

/// Mech-name offenders permitted now.
const EXPECTED_MECH: usize = 39;

/// Lifetime offenders permitted now.
const EXPECTED_LIFETIME: usize = 0;

/// Big-bundle-struct offenders permitted now.
const EXPECTED_BIGSTRUCT: usize = 13;

fn allowlist_path() -> PathBuf {
    workspace_root().join("crates/decompiler/lib/tests/name_allowlist.txt")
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

fn bless_allowlist(found: &Survey, found_totals: (usize, usize, usize)) -> ! {
    let (total_mech, total_lifetime, total_bigstruct) = found_totals;
    let old = load_allowlist();
    let mut lines = vec![
        "# pattern|relpath|count|reason (generated by name_scan_test bless); shrink-only, site-specific reasons required\n"
            .to_string(),
    ];
    for key in found.counts.keys() {
        let (pattern, file) = key.split_once('|').expect("key fields");
        let n = found.counts[key];
        let reason = match old.get(key) {
            Some((_, r)) => r.clone(),
            None => format!("pending mechanical rename in {file}"),
        };
        lines.push(format!("{pattern}|{file}|{n}|{reason}\n"));
    }
    std::fs::write(allowlist_path(), lines.concat()).expect("write allowlist");
    panic!(
        "blessed allowlist with mech={total_mech} lifetime={total_lifetime} bigstruct={total_bigstruct}; \
         set EXPECTED_MECH = {total_mech}, EXPECTED_LIFETIME = {total_lifetime} and \
         EXPECTED_BIGSTRUCT = {total_bigstruct} and remove NAME_SCAN_BLESS"
    );
}

fn assert_matches_allowlist(found: &Survey, found_totals: (usize, usize, usize)) {
    let (total_mech, total_lifetime, total_bigstruct) = found_totals;
    let allow = load_allowlist();
    let allow_counts: BTreeMap<String, usize> =
        allow.iter().map(|(k, (n, _))| (k.clone(), *n)).collect();
    let (allow_mech, allow_lifetime, allow_bigstruct) = totals(&allow_counts);
    assert_eq!(
        total_mech, EXPECTED_MECH,
        "mech total {total_mech} != EXPECTED_MECH {EXPECTED_MECH}"
    );
    assert_eq!(
        total_lifetime, EXPECTED_LIFETIME,
        "lifetime total {total_lifetime} != EXPECTED_LIFETIME {EXPECTED_LIFETIME}"
    );
    assert_eq!(
        total_bigstruct, EXPECTED_BIGSTRUCT,
        "bigstruct total {total_bigstruct} != EXPECTED_BIGSTRUCT {EXPECTED_BIGSTRUCT}"
    );
    assert_eq!(allow_mech, EXPECTED_MECH, "allowlist mech drift");
    assert_eq!(
        allow_lifetime, EXPECTED_LIFETIME,
        "allowlist lifetime drift"
    );
    assert_eq!(
        allow_bigstruct, EXPECTED_BIGSTRUCT,
        "allowlist bigstruct drift"
    );

    if found.counts != allow_counts {
        let mut lines = vec![format!(
            "name scan drift: mech {total_mech}, lifetime {total_lifetime}, bigstruct {total_bigstruct}\nnew/changed:\n"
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
        lines.push("first violation lines:\n".to_string());
        for (pattern, file, line, name) in found.violations.iter().take(40) {
            lines.push(format!("  {pattern} {file}:{line} {name}\n"));
        }
        panic!("{}", lines.concat());
    }
}

#[test]
fn name_scan_matches_allowlist() {
    let found = survey();
    let found_totals = totals(&found.counts);
    if std::env::var_os("NAME_SCAN_PRINT").is_some() {
        let (mech, lifetime, bigstruct) = found_totals;
        println!("name survey: mech={mech} lifetime={lifetime} bigstruct={bigstruct}");
        for (pattern, file, line, name) in &found.violations {
            println!("{pattern} {file}:{line} {name}");
        }
        return;
    }
    if std::env::var_os("NAME_SCAN_BLESS").is_some() {
        bless_allowlist(&found, found_totals);
    }
    assert_matches_allowlist(&found, found_totals);
}
