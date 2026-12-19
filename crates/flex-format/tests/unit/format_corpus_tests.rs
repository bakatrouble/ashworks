//! Corpus-scale genco-only expectations over every committed
//! `.as` input in the repo (FLEX-74 follow-up 12 corpus proof,
//! converted to a recorded-expectation oracle in follow-up 5
//! when the legacy writer retired). Every file must either
//! format successfully and idempotently, or refuse with the
//! exact pinned error string in `REFUSED` (recorded from the
//! pre-retirement run: 1,243 files, 2,330 ok runs, 150 refused
//! runs over 75 files, 3 unreadable, 0 non-idempotent).
//! Paths derive from the runtime manifest-dir lookup
//! (`golden_harness::corpus::manifest_dir`, repo root two levels
//! up); the SDK source symlink and build targets are excluded.
//! New corpus files that refuse must be added to `REFUSED`;
//! a pinned entry whose file starts formatting (or vanishes)
//! fails the test so the set stays honest.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use flex_format::{FormatOptions, format_source};

/// Repo-relative path -> exact refusal error string, recorded
/// pre-retirement (identical under both option sets). Four entries
/// re-pinned under FLEX-237 (chumsky sole parser): As3ie4xbad00 and
/// MuAsE4xUnbal now refuse with their XML snippet diagnostics
/// instead of the var-init backtrack artifact, MuAsInjectRparen
/// with the reference stray-closer wording, and ConfigContainers
/// refuses (metadata no longer commits the definition-only path,
/// matching the hand parser: `CFG::` is not a registered config
/// namespace under the formatter's define-free parse).
#[rustfmt::skip]
static REFUSED: &[(&str, &str)] = &[
    ("test/fuzz/seeds/asc/unterminated-comment.as", "4:13: /* found without matching */ ."),
    ("test/fuzz/seeds/asc_parse/deep-binary.as", "1:59051: Syntax error: input nested too deeply."),
    ("test/fuzz/seeds/asc_parse/deep-parens.as", "1:100: Syntax error: input nested too deeply."),
    ("test/fuzz/seeds/asc_parse/deep-postfix.as", "1:576: Syntax error: input nested too deeply."),
    ("test/fuzz/seeds/asc_parse/legacy-unterminated-comment.as", "4:13: /* found without matching */ ."),
    ("test/fuzz/seeds/asc_tokenize/legacy-unterminated-comment.as", "4:13: /* found without matching */ ."),
    ("test/fuzz/seeds/asc_tokenize/unterminated-string.as", "1:70: Syntax error: input ended before reaching the closing quotation mark for a string literal."),
    ("tests/coverage/cases/asceval/include-directive/inc.as", "2:1: The private attribute may be used only on class property definitions."),
    ("tests/coverage/cases/asceval/include-directive/nested.as", "1:1: The private attribute may be used only on class property definitions."),
    ("tests/coverage/cases/asceval/config-containers/ConfigContainers.as", "4:12: Syntax error: expecting semicolon before public."),
    ("tests/coverage/cases/asceval/parser-recovery/ParseErrors.as", "4:15: Syntax error: expecting identifier before class."),
    ("tests/coverage/cases/avmplus/conditional-compile/Cond.as", "5:21: Access of undefined property DEBUG."),
    ("tests/coverage/cases/bigres/scanner-tricky/Tricky.as", "10:20: Syntax error."),
    ("tests/coverage/cases/binding/bd-err-globals/globals.as", "2:12: The public attribute can only be used inside a package."),
    ("tests/coverage/cases/css/log-included-source/Included.as", "2:1: The public attribute can only be used inside a package."),
    ("tests/coverage/cases/mxmlbuilder/mb-script-include/Included.as", "1:1: The private attribute may be used only on class property definitions."),
    ("tests/coverage/cases/mxmlgen/mg-include-as/Helpers.as", "1:1: The private attribute may be used only on class property definitions."),
    ("tests/coverage/cases/mxmlrep/mr-include-script/Helpers.as", "1:1: The public attribute can only be used inside a package."),
    ("tests/coverage/cases/persistence/inc-file-include/inc/part.as", "1:1: The public attribute can only be used inside a package."),
    ("tests/coverage/cases/realworld/diag-multi/Broken.as", "7:25: Syntax error: expecting identifier before semicolon."),
    ("tests/coverage/cases/realworld/lang-torture/util/LangTorture.as", "206:17: Access of undefined property DEBUG."),
    ("tests/coverage/cases/swcapi/mxmlc-file-includes/Frag.as", "1:1: The private attribute may be used only on class property definitions."),
    ("tests/coverage/cases/synth1/config-fold-errors/CfgFoldErr.as", "9:29: Access of undefined property NOPE."),
    ("tests/coverage/cases/synth1/config-fold/CfgFold.as", "14:34: Access of undefined property A."),
    ("tests/coverage/cases/synth1/flow-attr-errors/FlowAttrErrors.as", "11:10: Syntax error: expecting semicolon before public."),
    ("tests/coverage/cases/synth1/flow-interface-errors/IBad.as", "5:30: Syntax error: expecting semicolon before leftbrace."),
    ("tests/coverage/cases/synth1/flow-qualified/FlowQualified.as", "4:42: Syntax error: expecting rightparen before internal."),
    ("tests/coverage/cases/synth1/flow-script-toplevel/ScriptToplevel.as", "1:1: The public attribute can only be used inside a package."),
    ("tests/coverage/cases/synth1/parser-attrs/ParserAttrs.as", "4:11: Syntax error: expected a definition keyword (such as function) after attribute public, not semicolon."),
    ("tests/coverage/cases/synth1/parser-keyword-idents/ParserKeywordIdents.as", "3:16: Syntax error: expecting identifier before get."),
    ("tests/coverage/cases/synth1/parser-primary/ParserPrimary.as", "11:17: Syntax error: expecting semicolon before assign."),
    ("tests/coverage/cases/synth1/parser-super-new/ParserSuperNew.as", "12:20: Syntax error: expecting semicolon before dot."),
    ("tests/coverage/cases/synth1/scanner-identifiers/ScannerIdents.as", "4:13: Syntax error."),
    ("tests/coverage/cases/synth1/scanner-numbers/ScannerNumbers.as", "15:45: Syntax error: expecting semicolon before e."),
    ("tests/coverage/cases/synth1/scanner-regexp-flags/ScannerFlags.as", "4:38: Syntax error."),
    ("tests/coverage/cases/synth1/scanner-string-eof/ScannerEof.as", "3:41: Syntax error: input ended before reaching the closing quotation mark for a string literal."),
    ("tests/coverage/cases/synth1/scanner-strings/ScannerStrings.as", "6:41: Syntax error: A string literal must be terminated before the line break."),
    ("tests/coverage/cases/synth1/scanner-xml/ScannerXml.as", "16:16: expected string or `{expression}` for XML attribute value"),
    ("tests/fabricated/as3/cases/as3-i-e4x-bad-00/As3ie4xbad00.as", "5:13: Syntax error: XML does not have matching begin and end tags."),
    ("tests/fabricated/as3/cases/as3-i-regex-bad-00/As3iregexbad00.as", "5:17: Syntax error."),
    ("tests/fabricated/as3/cases/as3-i-syntax-brace-00/As3isyntaxbrace00.as", "8:1: Syntax error: expecting rightbrace before end of program."),
    ("tests/fabricated/as3/cases/as3-i-syntax-stray-00/As3isyntaxstray00.as", "10:2: Syntax error: expecting identifier before atsign."),
    ("tests/fabricated/as3/cases/as3-v-config-00/As3vconfig00.as", "5:9: Access of undefined property DEBUG."),
    ("tests/fabricated/as3/cases/as3-w-configx-01/As3wconfigx01.as", "5:14: Access of undefined property A."),
    ("tests/fabricated/as3/cases/as3-x-config-undef-00/As3xconfigundef00.as", "5:24: Access of undefined property NOPE200."),
    ("tests/fabricated/as3/cases/as3-z-trynaked-00/As3ztrynaked00.as", "8:1: Syntax error: expecting a catch or a finally clause."),
    ("tests/fabricated/mutation/cases/mu-as-badesc-trail/MuAsBadescTrail.as", "7:24: Syntax error: A string literal must be terminated before the line break."),
    ("tests/fabricated/mutation/cases/mu-as-e4x-unbal/MuAsE4xUnbal.as", "8:27: Syntax error: expecting identifier before var."),
    ("tests/fabricated/mutation/cases/mu-as-errburst/MuAsErrburst.as", "4:7: Syntax error: expecting semicolon before atsign."),
    ("tests/fabricated/mutation/cases/mu-as-include-bad/inc.as", "1:12: Syntax error: expecting semicolon before atsign."),
    ("tests/fabricated/mutation/cases/mu-as-include-missing/MuAsIncludeMissing.as", "14:1: Syntax error: extra characters found after end of program."),
    ("tests/fabricated/mutation/cases/mu-as-inject-lbrace/MuAsInjectLbrace.as", "5:27: Syntax error: expecting semicolon before leftbrace."),
    ("tests/fabricated/mutation/cases/mu-as-inject-lbrack/MuAsInjectLbrack.as", "6:34: Syntax error: in is not a valid type."),
    ("tests/fabricated/mutation/cases/mu-as-inject-lparen/MuAsInjectLparen.as", "6:20: Syntax error: expecting identifier before leftparen."),
    ("tests/fabricated/mutation/cases/mu-as-inject-rbrace/MuAsInjectRbrace.as", "13:1: Syntax error: extra characters found after end of program."),
    ("tests/fabricated/mutation/cases/mu-as-inject-rbrack/MuAsInjectRbrack.as", "6:56: Syntax error: missing left brace ({) before the function body."),
    ("tests/fabricated/mutation/cases/mu-as-inject-rparen/MuAsInjectRparen.as", "8:45: Syntax error: expecting identifier before rightparen."),
    ("tests/fabricated/mutation/cases/mu-as-inject-squote/MuAsInjectSquote.as", "5:14: Syntax error: A string literal must be terminated before the line break."),
    ("tests/fabricated/mutation/cases/mu-as-meta-broken/MuAsMetaBroken.as", "5:8: Syntax error: expecting rightparen before class."),
    ("tests/fabricated/mutation/cases/mu-as-regex-unterm/MuAsRegexUnterm.as", "7:29: Syntax error."),
    ("tests/fabricated/mutation/cases/mu-burst-toplevel/MuBurstToplevel.as", "7:1: Syntax error: A string literal must be terminated before the line break."),
    ("tests/fabricated/mutation/cases/mu-doc-err/MuDocErr.as", "38:62: Syntax error: expecting identifier before semicolon."),
    ("tests/fabricated/mutation/cases/mu-lx-catch-noparam/MuLxCatchNoparam.as", "4:22: Syntax error: expecting leftparen before leftbrace."),
    ("tests/fabricated/mutation/cases/mu-lx-each-typo/MuLxEachTypo.as", "4:13: Syntax error: expecting left parenthesis before the identifier."),
    ("tests/fabricated/mutation/cases/mu-lx-hex-bad/MuLxHexBad.as", "4:19: Syntax error."),
    ("tests/fabricated/mutation/cases/mu-lx-html-close/MuLxHtmlClose.as", "4:26: Syntax error: expecting identifier before greaterthan."),
    ("tests/fabricated/mutation/cases/mu-lx-html-open/MuLxHtmlOpen.as", "4:9: Syntax error."),
    ("tests/fabricated/mutation/cases/mu-lx-lone-finally/MuLxLoneFinally.as", "4:9: Syntax error: finally is unexpected."),
    ("tests/fabricated/mutation/cases/mu-lx-num-2dots/MuLxNum2dots.as", "4:27: Syntax error: expecting semicolon before .3."),
    ("tests/fabricated/mutation/cases/mu-lx-shebang/MuLxShebang.as", "4:9: Syntax error."),
    ("tests/fabricated/mutation/cases/mu-pos-eof/MuPosEof.as", "4:1: Syntax error: expecting identifier before end of program."),
    ("tests/fabricated/mutation/cases/mu-script-src/inc.as", "1:1: The public attribute can only be used inside a package."),
    ("tests/fabricated/optimizer/cases/opt-r4-include-on-00/inc.as", "1:1: The public attribute can only be used inside a package."),
];

/// Directories the corpus walk never descends into: build
/// output and VCS internals (by name, any depth), plus every
/// root-anchored directory in the repo's `.gitignore` matched
/// by root-relative path (e.g. a locally vendored tree such as
/// `vendor/ruffle` in the main checkout — untracked content is
/// not committed corpus, and its `.as` dialect legitimately
/// refuses here), plus the `flex-as2` fixture tree: AS2 dialect
/// sources are not AS3 corpus (the `.as` extension is upstream
/// Rascal naming there, and the AS3 formatter legitimately
/// refuses AS2-only syntax). Directory-level rule, mirroring
/// the lint corpus sweep (`lint_semis_tests`).
fn skipped_rel_paths(root: &Path) -> Vec<String> {
    let mut rels: Vec<String> = Vec::new();
    if let Ok(ignore) = std::fs::read_to_string(root.join(".gitignore")) {
        for line in ignore.lines() {
            let line = line.trim();
            let Some(rest) = line.strip_prefix('/') else {
                continue;
            };
            let rel = rest.strip_suffix('/').unwrap_or(rest);
            if !rel.is_empty() && !rel.contains('*') && !rels.iter().any(|r| r == rel) {
                rels.push(rel.to_string());
            }
        }
    }
    rels.push("crates/flex-as2/tests/fixtures".to_string());
    rels
}

fn corpus_files(root: &Path) -> Vec<PathBuf> {
    let skip_rels = skipped_rel_paths(root);
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                let rel = path.strip_prefix(root).map_or_else(
                    |_| String::new(),
                    |r| r.to_string_lossy().replace('\\', "/"),
                );
                if name == "target" || name == ".git" || skip_rels.iter().any(|s| s == &rel) {
                    continue;
                }
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "as") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn corpus_option_sets() -> [(&'static str, FormatOptions); 2] {
    [
        ("default", FormatOptions::default()),
        (
            "spaces4",
            FormatOptions {
                use_spaces: true,
                tab_size: 4,
                ..FormatOptions::default()
            },
        ),
    ]
}

#[test]
fn genco_corpus_matches_recorded_expectations() {
    let manifest = golden_harness::corpus::manifest_dir();
    let root = manifest.join("../..").canonicalize().expect("repo root");
    let files = corpus_files(&root);
    // Enumeration sanity: the committed corpus held ~1.2k .as
    // files at adoption time; a collapse means the walk broke.
    assert!(
        files.len() >= 1000,
        "corpus enumeration collapsed: {} files",
        files.len()
    );
    let expected: BTreeMap<&str, &str> = REFUSED.iter().copied().collect();
    let option_sets = corpus_option_sets();
    let mut compared = 0usize;
    let mut refused_seen = 0usize;
    let mut refused_files: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut unreadable = 0usize;
    let mut problems: Vec<String> = Vec::new();
    for file in &files {
        let Ok(src) = std::fs::read_to_string(file) else {
            unreadable += 1;
            continue;
        };
        let rel = file
            .strip_prefix(&root)
            .expect("corpus file under root")
            .to_string_lossy()
            .replace('\\', "/");
        for (tag, opts) in &option_sets {
            match format_source(&src, opts) {
                Ok(rendered) => {
                    compared += 1;
                    if expected.contains_key(rel.as_str()) {
                        problems.push(format!(
                            "{} [{tag}] formats but REFUSED pins a refusal",
                            file.display()
                        ));
                        continue;
                    }
                    match format_source(&rendered, opts) {
                        Ok(again) if again == rendered => {}
                        Ok(_) => {
                            problems.push(format!("{} [{tag}] not idempotent", file.display()));
                        }
                        Err(e) => problems
                            .push(format!("{} [{tag}] reformat refused: {e}", file.display())),
                    }
                }
                Err(e) => {
                    refused_seen += 1;
                    refused_files.insert(rel.clone());
                    match expected.get(rel.as_str()) {
                        Some(pin) if *pin == e.to_string() => {}
                        Some(pin) => problems.push(format!(
                            "{} [{tag}] refusal string drifted: {e} != pinned {pin}",
                            file.display()
                        )),
                        None => problems.push(format!(
                            "{} [{tag}] unexpected refusal: {e}",
                            file.display()
                        )),
                    }
                }
            }
        }
    }
    // Every pinned refusal must still refuse in the corpus.
    for path in expected.keys() {
        if !refused_files.contains(*path) {
            problems.push(format!("pinned REFUSED entry no longer refuses: {path}"));
        }
    }
    eprintln!(
        "corpus: {} files, {} formatted-ok, {} refused-pinned, {} unreadable, {} problems",
        files.len(),
        compared,
        refused_seen,
        unreadable,
        problems.len()
    );
    assert!(
        problems.is_empty(),
        "{} problems ({} formatted ok, {} refused-pinned, {} unreadable, {} files):\n{}",
        problems.len(),
        compared,
        refused_seen,
        unreadable,
        files.len(),
        problems
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
