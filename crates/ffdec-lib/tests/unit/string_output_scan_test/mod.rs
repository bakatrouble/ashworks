// SPDX-License-Identifier: LGPL-3.0-or-later
//! String-built output source scan: walks
//! `crates/ffdec-lib/src` with `syn` and fails on every
//! remaining hand-written AS code text in the model /
//! graph / printing paths:
//!
//! - `op-literal`: an exact operator/keyword string
//!   literal (see `census::OP_TOKENS`) in a scoped file,
//!   whether as a plain literal or inside a macro
//!   invocation token tree (op-item macros carry the
//!   operator that way). Operators and keywords must be
//!   typed `ash-ast` enum values mapped at the boundary.
//! - `as-format`: a `format!`/`write!` macro, or a
//!   `push_str`/`write_str` call, whose literal text
//!   (placeholders stripped) contains AS syntax tokens:
//!   brackets, `;`, multi-character operators, spaced
//!   single-character operators, or keyword words. AS
//!   code must be built as AST nodes and rendered by
//!   `ash-print`.
//!
//! Scope: `flash/action/model/`, `flash/abc/avm2/model/`,
//! `graph/` (except `graph/ir/`), `graph/ir/tokens/` for both
//! patterns, plus `graph/ir/convert/` for `op-literal`
//! (operator-text match arms at the graph-to-IR boundary).
//! `graph/ir/lower/` and `graph/ir/lower_as2/` are the
//! AST-construction sites and are out of scope.
//!
//! Violations are compared against
//! `tests/string_allowlist.txt` (per-pattern per-file
//! counts, `pattern|relpath|count` lines, sorted). The
//! allowlist may only shrink: each batch removes
//! entries and lowers `EXPECTED_MAX`. Remaining
//! entries are documented non-code or legacy-parity
//! text:
//!
//! - legacy `GraphTargetItem::tokens` text rendering
//!   (Java `appendTo` parity surface; final decompiled
//!   output renders through IR -> `ash-ast` ->
//!   `ash-print` in `graph/ir/lower` / `graph/ir/lower_as2`)
//! - string literal *values* and their escaping
//! - comment / doc-comment text content
//! - debug dumps and error-path text
//! - SWF identifier/name assembly (dotted chains)
//! - token-printer fallback enum spelling tables
//!   (`graph/ir/tokens/` maps IR operator enums to text)
//!
//! Regenerate after an intentional pattern change with
//! `STRING_SCAN_BLESS=1` set, then lower `EXPECTED_MAX`
//! to the new total printed by the test.

mod census;

use std::collections::BTreeMap;
use std::path::PathBuf;

use census::{lib_src, scan};

/// Total violations permitted by the current step.
const EXPECTED_MAX: usize = 47;

/// `graph/` subtrees/files that moved in from locations
/// outside the former scan scope (`flash/action/swf*`,
/// `flash/abc/avm2/{avm2_code,instructions}`,
/// `flash/abc/types/{method_body,traits}`,
/// `flash/identifiers_deobfuscation`, `flash/action`
/// core/wire/execute, parser script/pcode): they keep
/// their former out-of-scope status so scope follows the
/// scanned content, not the new directory.
const OUT_OF_SCOPE_PREFIXES: &[&str] = &[
    "graph/action.rs",
    "graph/action_base.rs",
    "graph/action_execute/",
    "graph/action_graph_source.rs",
    "graph/action_list.rs",
    "graph/action_local_data.rs",
    "graph/action_parse_exception.rs",
    "graph/action_script_array.rs",
    "graph/action_script_function.rs",
    "graph/action_script_object.rs",
    "graph/action_script_with.rs",
    "graph/action_second_pass.rs",
    "graph/action_special.rs",
    "graph/action_wire/",
    "graph/abc_indexing/",
    "graph/abc_namespaces.rs",
    "graph/as2_method.rs",
    "graph/as2_trait.rs",
    "graph/as2_variable.rs",
    "graph/asm_parsed_symbol.rs",
    "graph/assigned_value.rs",
    "graph/avm2_code/",
    "graph/avm2_constant_pool/",
    "graph/avm2_instructions/",
    "graph/avm2_model/avm2_graph_target_dialect.rs",
    "graph/convert_data.rs",
    "graph/convert_exception.rs",
    "graph/decl_tokens/",
    "graph/deobfuscation_level.rs",
    "graph/display_object.rs",
    "graph/flasm_lexer/",
    "graph/identifiers/",
    "graph/identifiers_print.rs",
    "graph/local_data_area.rs",
    "graph/method_cache.rs",
    "graph/method_render/",
    "graph/namespace_item.rs",
    "graph/namespaces.rs",
    "graph/script_model/",
    "graph/script_value.rs",
    "graph/value_kind.rs",
];

fn allowlist_path() -> PathBuf {
    lib_src()
        .parent()
        .expect("package dir")
        .join("tests/string_allowlist.txt")
}

fn load_allowlist() -> BTreeMap<String, usize> {
    let path = allowlist_path();
    let mut map = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(&path) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split('|');
            let pattern = parts.next().expect("pattern field");
            let file = parts.next().expect("file field");
            let count: usize = parts.next().expect("count field").parse().expect("count");
            map.insert(format!("{pattern}|{file}"), count);
        }
    }
    map
}

#[test]
fn string_output_scan_matches_allowlist() {
    let (violations, counts) = scan();
    let total: usize = counts.values().sum();

    if std::env::var_os("STRING_SCAN_BLESS").is_some() {
        let mut lines = vec![
            "# pattern|relpath|count (generated by string_output_scan_test bless)\n".to_string(),
        ];
        for (key, n) in &counts {
            lines.push(format!("{key}|{n}\n"));
        }
        std::fs::write(allowlist_path(), lines.concat()).expect("write allowlist");
        panic!(
            "blessed allowlist with {total} violations; set EXPECTED_MAX = {total} and remove STRING_SCAN_BLESS"
        );
    }

    let allow = load_allowlist();
    let allow_total: usize = allow.values().sum();
    assert_eq!(
        total, EXPECTED_MAX,
        "scan total {total} != EXPECTED_MAX {EXPECTED_MAX}; update both when shrinking"
    );
    assert_eq!(
        allow_total, EXPECTED_MAX,
        "allowlist total {allow_total} != EXPECTED_MAX {EXPECTED_MAX}; update both when shrinking"
    );

    if counts != allow {
        let mut lines = vec![format!(
            "string scan drift: found {total} violations, allowlist {allow_total}\nnew/changed:\n"
        )];
        for (key, n) in &counts {
            match allow.get(key) {
                Some(&a) if a == *n => {}
                Some(&a) => lines.push(format!("  {key}: found {n}, allowlisted {a}\n")),
                None => lines.push(format!("  {key}: found {n}, not allowlisted\n")),
            }
        }
        for (key, a) in &allow {
            if !counts.contains_key(key) {
                lines.push(format!(
                    "  {key}: allowlisted {a}, no longer found (shrink EXPECTED_MAX)\n"
                ));
            }
        }
        lines.push("first violation lines:\n".to_string());
        for (pattern, file, line) in violations.iter().take(40) {
            lines.push(format!("  {pattern} {file}:{line}\n"));
        }
        panic!("{}", lines.concat());
    }
}
