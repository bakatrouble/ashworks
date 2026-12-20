//!  R4 first slice: fabricated-corpus dual-run sweep for
//! the symbolic `Instr` IR (split from `instr_ir.rs` for the
//! 400-line layout gate; shared helpers live there).

use super::instr_ir::{expr, manifest_dir, old_body};
use ash_abc_emit::instr_ir::{encode, lower_leaf};
use ash_asc_parser::ast as A;
use std::path::PathBuf;

struct Collector<'ast> {
    hits: Vec<&'ast A::Expr>,
}

impl<'ast> ash_asc_parser::visit::Visit<'ast> for Collector<'ast> {
    fn visit_expr(&mut self, node: &'ast A::Expr) {
        if matches!(
            node.kind,
            A::ExprKind::Null
                | A::ExprKind::Bool(_)
                | A::ExprKind::Number(_)
                | A::ExprKind::Str(_)
                | A::ExprKind::This
        ) {
            self.hits.push(node);
        }
        ash_asc_parser::visit::walk_expr(self, node);
    }
}

struct Finder {
    kind: Option<A::ExprKind>,
}

impl ash_asc_parser::visit::Visit<'_> for Finder {
    fn visit_expr(&mut self, node: &A::Expr) {
        if self.kind.is_none()
            && matches!(
                node.kind,
                A::ExprKind::Null
                    | A::ExprKind::Bool(_)
                    | A::ExprKind::Number(_)
                    | A::ExprKind::Str(_)
                    | A::ExprKind::This
            )
        {
            self.kind = Some(node.kind.clone());
            return;
        }
        ash_asc_parser::visit::walk_expr(self, node);
    }
}

fn collect_as_files(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("read fabricated dir")
        .filter_map(std::result::Result::ok)
        .collect();
    entries.sort_by_key(std::fs::DirEntry::path);
    for e in entries {
        let p = e.path();
        if p.is_dir() {
            collect_as_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "as") {
            out.push(p);
        }
    }
}

/// Fabricated-corpus sweep: every distinct leaf-literal snippet
/// (numbers, strings, bool/null/`this`) appearing in
/// `tests/fabricated/**/*.as` (capped) must dual-run byte- and
/// symbolically-identical in `return` position. This is the R4
/// acceptance bar ("dual-run green on the chosen subtree's
/// fabricated cases") beyond the authored ladder-edge table.
#[test]
fn dual_run_fabricated_corpus_leaves() {
    use ash_asc_parser::visit::Visit;
    use std::collections::BTreeSet;

    let root = manifest_dir()
        .parent()
        .expect("crate dir parent")
        .parent()
        .expect("workspace root")
        .join("tests/fabricated");
    let mut files = Vec::new();
    collect_as_files(&root, &mut files);
    assert!(
        !files.is_empty(),
        "fabricated corpus empty at {}",
        root.display()
    );

    let mut snippets: BTreeSet<String> = BTreeSet::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let Ok(prog) = ash_asc_parser::parser::parse(&text) else {
            continue;
        };
        let mut col = Collector { hits: Vec::new() };
        col.visit_program(&prog);
        for node in col.hits {
            let (start, end) = (node.span.offset, node.span.end());
            if end <= text.len() {
                snippets.insert(text[start..end].to_string());
            }
        }
        if snippets.len() >= 250 {
            break;
        }
    }
    let taken: Vec<String> = snippets.into_iter().take(250).collect();
    assert!(
        taken.len() >= 100,
        "corpus sweep found only {} distinct leaf snippets",
        taken.len()
    );
    for snippet in &taken {
        let (pool, old_code) = old_body(snippet);
        // Reparse the snippet in return position to get its leaf AST
        // (same construction the authored table uses, corpus-driven).
        let Some(kind) = parse_leaf_kind_snippet(snippet) else {
            continue;
        };
        let instrs = lower_leaf(&expr(kind))
            .unwrap_or_else(|e| panic!("corpus {snippet:?}: lower failed: {e}"));
        let mut pool2 = pool.clone();
        let ir_code = encode(&instrs, &mut pool2)
            .unwrap_or_else(|e| panic!("corpus {snippet:?}: encode failed: {e}"));
        let mut expect = vec![0xd0u8, 0x30];
        expect.extend_from_slice(&ir_code);
        expect.push(0x48);
        assert_eq!(old_code, expect, "corpus {snippet:?}: byte divergence");
        assert_eq!(pool, pool2, "corpus {snippet:?}: pool divergence");
    }
}

/// Parse `return <snippet>;` and return the leaf kind of its value.
fn parse_leaf_kind_snippet(snippet: &str) -> Option<A::ExprKind> {
    use ash_asc_parser::visit::Visit;
    let src = format!(
        "package {{ public class Main {{ public function f():* {{ return {snippet}; }} }} }}"
    );
    let prog = ash_asc_parser::parser::parse(&src).ok()?;
    let mut f = Finder { kind: None };
    f.visit_program(&prog);
    f.kind
}
