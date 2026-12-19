//! Program loading helpers: per-file AST→HIR loading and the
//! `static main` entry-point call synthesis.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/program.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): extracted from
//! `program.rs` for the 400-line layout gate; parsing via
//! `parser::parse_tokens` with structured diagnostics.

use super::{CompileOptions, ErrorSet};
use crate::hir;
use crate::hir::constant_folder::fold_constants;
use crate::lexer::Lexer;
use crate::provider::SourceProvider;
use crate::resolver::resolve_hir;
use crate::sources::SourceSet;
use crate::span::Span;
use indexmap::IndexSet;

#[expect(
    clippy::too_many_arguments,
    reason = "upstream load_actionscript plumbing signature"
)]
pub(crate) fn load_actionscript<P: SourceProvider>(
    provider: &P,
    errors: &mut ErrorSet,
    loaded_classes: &mut IndexSet<String>,
    pending_classes: &mut Vec<String>,
    path: &str,
    type_name: &str,
    is_script: bool,
    known_script_paths: &IndexSet<String>,
    compile_options: &CompileOptions,
    source_set: &mut SourceSet,
) -> Option<hir::Document> {
    let source = match source_set.get_or_load(path.to_owned(), provider) {
        Ok(source) => source,
        Err(e) => {
            errors.add_io_error(path, e);
            return None;
        }
    };
    let tokens = Lexer::new(&source.source, source.file_id).into_vec();
    let ast = match crate::parser::parse_tokens(
        &source.source,
        &tokens,
        source.file_id,
        Some(path.to_owned()),
    ) {
        Ok(ast) => ast,
        Err(diags) => {
            for diag in diags {
                errors.add_parsing_error(diag.into());
            }
            return None;
        }
    };
    let (mut hir, hir_errors, dependencies) = resolve_hir(
        provider,
        source_set,
        &ast,
        is_script,
        type_name,
        known_script_paths,
    );
    for error in hir_errors {
        errors.add_parsing_error(error);
    }
    for name in dependencies {
        if loaded_classes.insert(name.clone()) {
            pending_classes.push(name);
        }
    }
    if compile_options.optimizations.fold_constants() {
        while fold_constants(&mut hir) {
            // Keep going until nothing changed
        }
    }
    Some(hir)
}

pub(crate) fn call_main_method(class: &str) -> hir::StatementKind {
    let mut path = class.split('.').collect::<Vec<&str>>();
    path.push("main");
    let path: Vec<String> = path
        .into_iter()
        .map(std::borrow::ToOwned::to_owned)
        .collect();

    let mut name = None;
    for part in path {
        if let Some(prev) = name.take() {
            name = Some(hir::Expr::new(
                Span::default(),
                hir::ExprKind::Field(
                    Box::new(prev),
                    Box::new(hir::Expr::new(
                        Span::default(),
                        hir::ExprKind::Constant(hir::ConstantKind::String(part)),
                    )),
                ),
            ));
        } else {
            name = Some(hir::Expr::new(
                Span::default(),
                hir::ExprKind::Constant(hir::ConstantKind::Identifier(part)),
            ));
        }
    }
    // Name has to be something, as we always added 'main' to the path
    let name = name.unwrap_or_else(|| {
        hir::Expr::new(
            Span::default(),
            hir::ExprKind::Constant(hir::ConstantKind::Identifier("main".to_owned())),
        )
    });

    hir::StatementKind::Expr(hir::Expr::new(
        Span::default(),
        hir::ExprKind::Call {
            name: Box::new(name),
            args: vec![hir::Expr::new(
                Span::default(),
                hir::ExprKind::Constant(hir::ConstantKind::Identifier("this".to_owned())),
            )],
        },
    ))
}
