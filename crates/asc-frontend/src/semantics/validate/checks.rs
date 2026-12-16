use std::collections::HashMap;

use crate::ast::{FunctionDef, PackageItem, Program, Stmt};
use crate::lexer::Span;

use super::meta::find_metadata_spans;
use super::tables::{ClassInfo, Tables};
use super::walk::Walker;
use super::{CheckDiagnostic, DiagKind};

/// Per-file checks with shared tables.
pub(crate) struct FileChecks<'a> {
    pub(crate) tables: &'a Tables,
    pub(crate) file: usize,
    pub(crate) path: &'a str,
    pub(crate) text: &'a str,
    pub(crate) arrays: Vec<Span>,
    /// `compiler.strict` (`useStaticSemantics()`): arity/coercion
    /// errors fire only under it (see `check_sources`).
    pub(crate) strict: bool,
}

impl<'a> FileChecks<'a> {
    pub(crate) fn new(
        tables: &'a Tables,
        file: usize,
        path: &'a str,
        text: &'a str,
        strict: bool,
    ) -> Self {
        Self {
            tables,
            file,
            path,
            text,
            arrays: Vec::new(),
            strict,
        }
    }

    pub(crate) fn push(&self, span: Span, body: String, out: &mut Vec<CheckDiagnostic>) {
        self.push_kind(span, body, DiagKind::Error, out);
    }

    pub(crate) fn push_kind(
        &self,
        span: Span,
        body: String,
        kind: DiagKind,
        out: &mut Vec<CheckDiagnostic>,
    ) {
        let excerpt = self
            .text
            .lines()
            .nth(span.line.saturating_sub(1) as usize)
            .unwrap_or("")
            .to_string();
        out.push(CheckDiagnostic {
            path: self.path.to_string(),
            line: span.line,
            col: span.column,
            body,
            excerpt,
            kind,
        });
    }

    pub(crate) fn check_program(
        &mut self,
        program: &Program,
        out: &mut Vec<CheckDiagnostic>,
        warns: &mut Vec<CheckDiagnostic>,
    ) {
        self.check_duplicates(program, out);
        self.check_classes(program, out);
        self.walk_program(program, out, warns);
        self.check_metadata(out);
    }

    /// Duplicate function definitions (same name + accessor kind).
    fn check_duplicates(&self, program: &Program, out: &mut Vec<CheckDiagnostic>) {
        for pkg in &program.packages {
            for item in &pkg.items {
                if let PackageItem::Stmt(stmt) = item {
                    self.check_dup_scope(stmt, out);
                }
            }
        }
        // Script-level functions.
        let mut seen: HashMap<(String, bool, bool), Span> = HashMap::new();
        for stmt in &program.statements {
            if let Stmt::Function(f) = stmt {
                self.check_dup_one(&mut seen, f, out);
            }
        }
    }

    fn check_dup_scope(&self, stmt: &Stmt, out: &mut Vec<CheckDiagnostic>) {
        if let Stmt::Class(c) = stmt {
            let mut seen: HashMap<(String, bool, bool), Span> = HashMap::new();
            for m in &c.members {
                if let Stmt::Function(f) = m {
                    self.check_dup_one(&mut seen, f, out);
                }
            }
        }
    }

    fn check_dup_one(
        &self,
        seen: &mut HashMap<(String, bool, bool), Span>,
        f: &FunctionDef,
        out: &mut Vec<CheckDiagnostic>,
    ) {
        let Some(name) = &f.name else {
            return;
        };
        let key = (name.clone(), f.is_getter, f.is_setter);
        let span = f.name_span.unwrap_or(f.span);
        if let std::collections::hash_map::Entry::Vacant(e) = seen.entry(key) {
            e.insert(span);
        } else {
            self.push(span, "Duplicate function definition.".to_string(), out);
        }
    }

    /// Override + interface checks for classes in this file.
    fn check_classes(&self, program: &Program, out: &mut Vec<CheckDiagnostic>) {
        for pkg in &program.packages {
            let package = pkg.name.clone().unwrap_or_default();
            for item in &pkg.items {
                let PackageItem::Stmt(stmt) = item else {
                    continue;
                };
                let Stmt::Class(c) = stmt.as_ref() else {
                    continue;
                };
                let Some(info) = self
                    .tables
                    .classes
                    .iter()
                    .find(|i| i.file == self.file && i.name == c.name)
                else {
                    continue;
                };
                let info = info.clone();
                self.check_overrides(&info, out);
                self.check_interfaces(&package, &info, info.span, out);
                self.check_inheritance(&info, out);
            }
        }
    }

    fn check_overrides(&self, info: &ClassInfo, out: &mut Vec<CheckDiagnostic>) {
        let Some(base_name) = &info.base else {
            return;
        };
        if self.tables.find_class(&info.package, base_name).is_none() {
            return;
        }
        let chain = self.tables.ancestors(info);
        for record in &info.methods {
            if !record.sig.is_override {
                continue;
            }
            let found = chain.iter().find_map(|base| {
                base.methods.iter().find(|m| {
                    m.name == record.name
                        && m.sig.is_getter == record.sig.is_getter
                        && m.sig.is_setter == record.sig.is_setter
                })
            });
            let Some(found) = found else {
                // `hasNames` found a slot of another kind (data or
                // accessor): the FlowAnalyzer/ConstantEvaluator
                // override checks report `Incompatible override.`
                // (`FlowAnalyzer.java:3885-3901` only fires
                // `OverrideNotFound` when no name matches at all).
                let trait_found = {
                    let search_set = record.sig.is_setter;
                    chain.iter().any(|base| {
                        base.fields.iter().any(|f| {
                            f.name == record.name
                                && f.info.vis != super::tables::Vis::Private
                                && (!search_set || !f.info.is_const)
                        }) || base.methods.iter().any(|m| {
                            m.name == record.name
                                && if search_set {
                                    m.sig.is_setter
                                } else {
                                    !m.sig.is_setter
                                }
                        })
                    })
                };
                self.push(
                    record.sig.span,
                    if trait_found {
                        "Incompatible override.".to_string()
                    } else {
                        "Method marked override must override another method.".to_string()
                    },
                    out,
                );
                continue;
            };
            if found.sig.is_final {
                self.push(
                    record.sig.span,
                    "Cannot redefine a final method.".to_string(),
                    out,
                );
                continue;
            }
            if found.sig.required != record.sig.required
                || found.sig.total != record.sig.total
                || found.sig.has_rest != record.sig.has_rest
                || found.sig.params != record.sig.params
            {
                self.push(record.sig.span, "Incompatible override.".to_string(), out);
            }
        }
    }

    fn check_interfaces(
        &self,
        package: &str,
        info: &ClassInfo,
        class_span: Span,
        out: &mut Vec<CheckDiagnostic>,
    ) {
        for iface_name in &info.interfaces {
            let Some(iface) = self.tables.find_iface(package, iface_name) else {
                continue;
            };
            let iface = iface.clone();
            let methods = self.tables.iface_methods(&iface);
            for method in methods {
                if self.has_method(info, &method) {
                    continue;
                }
                let (line, col) = self.class_name_pos(&info.name, class_span);
                let excerpt = self
                    .text
                    .lines()
                    .nth(line.saturating_sub(1) as usize)
                    .unwrap_or("")
                    .to_string();
                out.push(CheckDiagnostic {
                    path: self.path.to_string(),
                    line,
                    col,
                    body: format!(
                        "Interface method {method} in namespace {} not implemented by class {}.",
                        iface.name, info.name
                    ),
                    excerpt,
                    kind: DiagKind::Error,
                });
            }
        }
    }

    fn has_method(&self, info: &ClassInfo, name: &str) -> bool {
        if info.methods.iter().any(|m| m.name == *name) {
            return true;
        }
        self.tables
            .ancestors(info)
            .iter()
            .any(|a| a.methods.iter().any(|m| m.name == *name))
    }

    /// `class Name` position on/after the class span start line.
    fn class_name_pos(&self, name: &str, span: Span) -> (u32, u32) {
        let lines: Vec<&str> = self.text.lines().collect();
        let mut lineno = span.line;
        while usize::try_from(lineno).unwrap_or(usize::MAX) <= lines.len() && lineno < span.line + 8
        {
            if let Some(line) = lines.get(lineno.saturating_sub(1) as usize)
                && let Some(at) = find_class_name(line, name)
            {
                return (lineno, at);
            }
            lineno += 1;
        }
        (span.line, span.column)
    }

    // ---------- expression walk: calls + member access ----------

    fn walk_program(
        &mut self,
        program: &Program,
        out: &mut Vec<CheckDiagnostic>,
        warns: &mut Vec<CheckDiagnostic>,
    ) {
        let mut walker = Walker {
            checks: self,
            out,
            warns,
            class_stack: Vec::new(),
            locals_stack: vec![HashMap::new()],
            with_depth: 0,
            loop_depth: 0,
            switch_depth: 0,
            labels: Vec::new(),
        };
        for pkg in &program.packages {
            let package = pkg.name.clone().unwrap_or_default();
            for item in &pkg.items {
                if let PackageItem::Stmt(stmt) = item {
                    walker.stmt_package(&package, stmt);
                }
            }
        }
        for stmt in &program.statements {
            walker.stmt("", stmt);
        }
    }

    fn check_metadata(&self, out: &mut Vec<CheckDiagnostic>) {
        for hit in find_metadata_spans(self.text, &self.arrays) {
            let excerpt = self
                .text
                .lines()
                .nth(hit.line.saturating_sub(1) as usize)
                .unwrap_or("")
                .to_string();
            out.push(CheckDiagnostic {
                path: self.path.to_string(),
                line: hit.line,
                col: hit.col,
                body: "Invalid metadata.".to_string(),
                excerpt,
                kind: DiagKind::Error,
            });
        }
    }
}

/// `class\s+Name` column (1-based) on one line.
fn find_class_name(line: &str, name: &str) -> Option<u32> {
    let mut rest = line;
    let mut base = 0usize;
    while let Some(at) = rest.find("class") {
        let before_ok = at == 0
            || !rest[..at]
                .chars()
                .last()
                .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$');
        let mut tail = &rest[at + 5..];
        let mut skipped = 0usize;
        while tail.starts_with([' ', '\t']) {
            tail = &tail[1..];
            skipped += 1;
        }
        if before_ok
            && skipped > 0
            && tail.starts_with(name)
            && tail[name.len()..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric() && c != '_' && c != '$')
        {
            let col = base + at + 5 + skipped + 1;
            return u32::try_from(col).ok();
        }
        rest = &rest[at + 5..];
        base += at + 5;
    }
    None
}
