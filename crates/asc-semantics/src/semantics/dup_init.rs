//! Semantics: member-initializer double-evaluation duplication
//! (`ConstantEvaluator.java:2636` binding evaluation plus `:3611`
//! instance-initializer evaluation), grouped per
//! `VariableDefinitionNode`.

use super::core::Resolver;
use super::symbols::{Diagnostic, Severity};
use asc_parser::diag::AscCode;
use std::collections::HashMap;

impl Resolver {
    /// Duplicate error diagnostics raised inside class-member
    /// initializers: the reference evaluates each member initializer
    /// twice (`ConstantEvaluator.java:2636` binding evaluation and
    /// `:3611` instance-initializer evaluation). The binding
    /// evaluation's `IncompatibleDefaultValue` and its paired
    /// instance-init coercion (recorded in `no_dup_spans`) emit once.
    ///
    /// Copies land per `VariableDefinitionNode`, immediately after
    /// that statement's own diagnostics: the second evaluation
    /// re-emits one definition statement at a time
    /// (`ConstantEvaluator.java:2580-2587` + `:3611`), so a comma
    /// list (`var a = u1, b = u2;`) repeats as a block (`u1, u2,
    /// u1, u2`) while two same-line statements (`var a = u1; var b =
    /// u2;`) repeat per statement (`u1, u1, u2, u2`) and the MXML
    /// log adapter's last-message-per-line dedup
    /// (`AbstractSyntaxTreeLogAdapter.java:88-119`) collapses each
    /// statement's repeat to one report.
    pub(crate) fn duplicate_member_init_diagnostics(&mut self) {
        if self.member_init_ranges.is_empty() {
            return;
        }
        let ranges = self.member_init_ranges.clone();
        let no_dup = self.no_dup_spans.clone();
        let files = self.files.clone();
        // Group key (file, statement offset) per eligible diagnostic,
        // in original order; copies grouped by key, inserted after
        // the key's last original diagnostic.
        let mut group_of: Vec<Option<(usize, usize)>> = Vec::with_capacity(self.diagnostics.len());
        let mut copies_by_group: HashMap<(usize, usize), Vec<Diagnostic>> = HashMap::new();
        let mut last_of_group: HashMap<(usize, usize), usize> = HashMap::new();
        for (index, d) in self.diagnostics.iter().enumerate() {
            let key = (d.severity == Severity::Error
                && d.code != AscCode::IncompatibleDefaultValue
                && !no_dup.contains(&d.span))
            .then(|| {
                let file = files.iter().position(|p| p == &d.path)?;
                ranges.iter().find_map(|(range_file, start, end, stmt)| {
                    (*range_file == file && d.span.offset >= *start && d.span.offset < *end)
                        .then_some((file, *stmt))
                })
            })
            .flatten();
            if let Some(key) = key {
                copies_by_group.entry(key).or_default().push(d.clone());
                last_of_group.insert(key, index);
            }
            group_of.push(key);
        }
        if copies_by_group.is_empty() {
            return;
        }
        let mut out: Vec<Diagnostic> = Vec::with_capacity(self.diagnostics.len() * 2);
        for (index, d) in std::mem::take(&mut self.diagnostics)
            .into_iter()
            .enumerate()
        {
            let key = group_of[index];
            out.push(d);
            if let Some(key) = key
                && last_of_group.get(&key) == Some(&index)
                && let Some(copies) = copies_by_group.get(&key)
            {
                out.extend(copies.iter().cloned());
            }
        }
        self.diagnostics = out;
    }
}
