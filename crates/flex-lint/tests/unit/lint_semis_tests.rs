//! `missing-semicolon` (FLEX-21 follow-up 8): Royale's
//! grammar insertion sites reconstructed on AST+tokens.
//! Positives pin Royale's exact positions (inserted token
//! at the previous token's end); negatives pin the
//! never-fire contexts (for-header separators, explicit
//! semis anywhere after the statement). The corpus sweep
//! proves zero firings over every hand-written `.as` file
//! in the repo; the generated-code snapshots under
//! `crates/flex-mxml/tests/snapshots` are pinned at their
//! exact count (Adobe-generated semicolon-less style —
//! grammar-true findings, dispositioned in the FU8 doc).

use flex_lint::{Diagnostic, LintOptions, RuleId, lint_source};

fn lint_semis(src: &str) -> Vec<Diagnostic> {
    lint_source(src, &LintOptions::only(&[RuleId::MissingSemicolon])).unwrap()
}

fn the_only(src: &str) -> Diagnostic {
    let diags = lint_semis(src);
    assert_eq!(diags.len(), 1, "{src:?}: {diags:?}");
    diags.into_iter().next().unwrap()
}

fn assert_none(src: &str) {
    let diags = lint_semis(src);
    assert!(diags.is_empty(), "{src:?}: {diags:?}");
}

fn at(diag: &Diagnostic, line: u32, column: u32) {
    assert_eq!(
        (diag.line, diag.column),
        (line, column),
        "wrong position: {diag:?}"
    );
    assert_eq!(diag.message, "Semicolon is required");
}

#[test]
fn expression_and_var_sites() {
    // Expression statement at newline boundary: fires at
    // the closing paren end (Royale insertion point).
    let diag = the_only("function f():void {\nfoo()\nbar();\n}\n");
    at(&diag, 2, 6);
    // Block-final expression without semi also inserts in
    // Royale's grammar (matchOptionalSemicolon) — pinned.
    let diag = the_only("function f():void { foo() }\n");
    at(&diag, 1, 26);
    // Royale's own test case shape: var at EOF.
    let diag = the_only("var s:String");
    at(&diag, 1, 13);
    // Var at a newline boundary.
    assert_eq!(lint_semis("var x:int\nvar y:int;\n").len(), 1);
    // Class field without semi (newline-separated members).
    assert_eq!(
        lint_semis("package p { public class C {\nprivate var a:int\nprivate var b:int;\n} }\n")
            .len(),
        1
    );
    // Explicit semis always pass — same line, own line, or
    // immediately before `}`.
    assert_none("function f():void {\nfoo();\nbar();\n}\n");
    assert_none("function f():void {\nfoo()\n;\n}\n");
    assert_none("function f():void { foo(); }\n");
    assert_none("var s:String;\n");
    // for-header separators are not statement terminators
    // (Royale disables insertion inside the parens).
    assert_none(
        "function f():void {\nfor (var i:int = 0; i < 3; i++) {}\nfor (var k:String in obj) {}\n}\n",
    );
}

#[test]
fn restricted_production_sites() {
    // return with expression, missing semi.
    let diag = the_only("function f():int {\nreturn 5\n}\n");
    at(&diag, 2, 9);
    // Restricted return: newline splits the statement;
    // fires at the keyword end, the `5;` statement is clean.
    let diag = the_only("function f():int {\nreturn\n5;\n}\n");
    at(&diag, 2, 7);
    // Bare return before } inserts too (matchOptional).
    assert_eq!(lint_semis("function f():void {\nreturn\n}\n").len(), 1);
    assert_none("function f():int {\nreturn 5;\n}\n");
    assert_none("function f():void {\nreturn;\n}\n");
    // Break: restricted split fires at the keyword end;
    // the following labelled-break shape stays consistent.
    let diag = the_only("function f():void {\nwhile (x) {\nbreak\nfoo;\n}\n}\n");
    at(&diag, 3, 6);
    assert_none("function f():void {\nwhile (x) {\nbreak foo;\n}\n}\n");
    assert_eq!(
        lint_semis("function f():void {\nwhile (x) {\nbreak foo\n}\n}\n").len(),
        1,
        "labelled break without semi"
    );
    assert_none("function f():void {\nwhile (x) {\ncontinue foo;\n}\n}\n");
    // Throw: newline before the expression fires at the
    // keyword end (restricted insertion), plus the missing
    // terminator after the expression when also absent.
    let diag = the_only("function f():void {\nthrow\ne;\n}\n");
    at(&diag, 2, 6);
    assert_eq!(lint_semis("function f():void {\nthrow e\n}\n").len(), 1);
    assert_eq!(lint_semis("function f():void {\nthrow\ne\n}\n").len(), 2);
    assert_none("function f():void {\nthrow e;\n}\n");
}

#[test]
fn directive_and_signature_sites() {
    // do-while requires the terminator after the paren.
    let diag = the_only("function f():void {\ndo {\nfoo();\n} while (x)\nbar();\n}\n");
    at(&diag, 4, 12);
    assert_none("function f():void {\ndo {\nfoo();\n} while (x);\n}\n");
    // Imports, namespace definitions, use-namespace, and
    // default-xml-namespace are grammar sites too.
    assert_eq!(
        lint_semis("package p {\nimport flash.display.Sprite\npublic class C {}\n}\n").len(),
        1
    );
    assert_none("package p {\nimport flash.display.Sprite;\npublic class C {}\n}\n");
    assert_eq!(
        lint_semis("package p {\nimport flash.display.*\npublic class C {}\n}\n").len(),
        1
    );
    assert_eq!(lint_semis("package p {\nnamespace foo\n}\n").len(), 1);
    assert_eq!(
        lint_semis("package p {\nnamespace foo = \"urn:x\"\n}\n").len(),
        1
    );
    assert_eq!(lint_semis("package p {\nuse namespace foo\n}\n").len(), 1);
    assert_eq!(
        lint_semis("function f():void {\ndefault xml namespace = \"urn:x\"\n}\n").len(),
        1
    );
    // Body-less signatures: interface methods and native
    // declarations insert after the signature.
    assert_eq!(
        lint_semis("package p { interface I { function m():void\nfunction n():void; } }\n").len(),
        1
    );
    assert_none("package p { interface I { function m():void; } }\n");
    assert_eq!(
        lint_semis("package p { public class C { public native function m():void\n} }\n").len(),
        1
    );
    // super() call statement.
    assert_eq!(
        lint_semis(
            "package p { public class C extends B { public function C() {\nsuper()\nfoo();\n} } }\n"
        )
        .len(),
        1
    );
    assert_none("package p { public class C extends B { public function C() {\nsuper();\n} } }\n");
}

#[test]
fn defaults_and_suppression() {
    // Default-off: none of the firing shapes appear under
    // the default options.
    for src in [
        "function f():void {\nfoo()\nbar();\n}\n",
        "var s:String",
        "package p {\nimport flash.display.Sprite\npublic class C {}\n}\n",
    ] {
        assert!(
            lint_source(src, &LintOptions::default())
                .unwrap()
                .is_empty(),
            "{src:?}"
        );
    }
    // Suppression silences the finding.
    assert_none("// @linter:off\nfunction f():void {\nfoo()\nbar();\n}\n");
    assert_none("// @linter:off\nvar s:String");
}

#[test]
fn corpus_sweep_zero_on_handwritten_exact_on_generated() {
    let root = golden_harness::corpus::manifest_dir()
        .join("../..")
        .canonicalize()
        .unwrap();
    let opts = LintOptions::only(&[RuleId::MissingSemicolon]);
    // Same walk contract as format_corpus_tests: never descend
    // into build output, VCS internals, or root-anchored
    // `.gitignore`d trees (matched by root-relative path), nor
    // into the `flex-as2` fixture tree — AS2 dialect sources
    // are not AS3 corpus (their `.as` extension is upstream
    // Rascal naming; AS2-only syntax legitimately fires here).
    let mut skip_rels: Vec<String> = Vec::new();
    if let Ok(ignore) = std::fs::read_to_string(root.join(".gitignore")) {
        for line in ignore.lines() {
            let line = line.trim();
            let Some(rest) = line.strip_prefix('/') else {
                continue;
            };
            let rel = rest.strip_suffix('/').unwrap_or(rest);
            if !rel.is_empty() && !rel.contains('*') && !skip_rels.iter().any(|r| r == rel) {
                skip_rels.push(rel.to_string());
            }
        }
    }
    skip_rels.push("crates/flex-as2/tests/fixtures".to_string());
    let mut files = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                let rel = path.strip_prefix(&root).map_or_else(
                    |_| String::new(),
                    |r| r.to_string_lossy().replace('\\', "/"),
                );
                if name == "target" || name == ".git" || skip_rels.iter().any(|s| s == &rel) {
                    continue;
                }
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "as") {
                files.push(path);
            }
        }
    }
    files.sort();
    assert!(
        files.len() > 1000,
        "corpus enumeration collapsed: {}",
        files.len()
    );
    let generated_prefix = root.join("crates/flex-mxml/tests/snapshots");
    let mut generated_findings = 0usize;
    let mut handwritten_findings = 0usize;
    for file in &files {
        let Ok(src) = std::fs::read_to_string(file) else {
            continue;
        };
        let Ok(diags) = lint_source(&src, &opts) else {
            continue;
        };
        if file.starts_with(&generated_prefix) {
            generated_findings += diags.len();
        } else {
            handwritten_findings += diags.len();
        }
    }
    assert_eq!(handwritten_findings, 0, "hand-written corpus must be clean");
    // Pin history: 939 -> 940 at the a22286b8 rebase (master's
    // halo-image.as rebless dropped a `[...]` wrapper around
    // `source`, +1 grammar-site finding). 940 -> 1036 at the
    // d5ef77a2 rebase: train2 admitted 24 composite skins
    // (corpus 234 -> 258, 31897338; colon-spacing rebless
    // 2325e88c) — 48 new snapshot files contributing exactly
    // +96 missing-semicolon findings (per-file decomposition
    // verified: admitted files sum to 96, pre-existing corpus
    // still totals 940). No formatter behavior change.
    // 1036 -> 1187 at the FLEX-35 slice-8 admissions
    // (21edecb0c): 40 theme skins admitted (corpus 258 -> 298)
    // — 80 new snapshot files contributing exactly +151
    // missing-semicolon findings (per-file decomposition
    // verified via aslint rule-only counts: admitted files sum
    // to 151, pre-existing corpus still totals 1036, and the
    // slice-E AddItems import removals net 0 drift over the 123
    // modified snapshot files). No formatter behavior change.
    assert_eq!(generated_findings, 1187, "generated-code snapshot pin");
}
