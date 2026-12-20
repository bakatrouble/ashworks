//! Semantics: member-initializer double-evaluation duplication
//! (`ConstantEvaluator.java:2636` binding evaluation plus `:3611`
//! instance-initializer evaluation), grouped per
//! `VariableDefinitionNode`.
//!
//! Ranges are keyed by node identity: a [`MemberInitRange`] carries
//! the initializer expression's and the enclosing `var` statement's
//! [`NodeId`]s in one file. Already-emitted diagnostics are
//! span-addressed, so at finish the initializer spans are resolved
//! from those node ids against the retained programs — spans are a
//! derived payload here, never the stored key.

use super::core::Resolver;
use super::symbols::{Diagnostic, Severity};
use ash_asc_parser::NodeId;
use ash_asc_parser::ast::{Expr, UNNUMBERED_NODE};
use ash_asc_parser::diag::AscCode;
use ash_asc_parser::lexer::Span;
use ash_asc_parser::visit::{Visit, walk_expr};
use std::collections::{HashMap, HashSet};

/// One class-member initializer: the `var` statement node grouping
/// its duplicated diagnostics, and the initializer expression node
/// whose span bounds them.
#[derive(Clone, Debug)]
pub(crate) struct MemberInitRange {
    pub(crate) file: usize,
    pub(crate) stmt: NodeId,
    pub(crate) init: NodeId,
}

/// Collects spans for the initializer nodes one duplication pass
/// references, keyed by `(file, NodeId)`.
struct SpanCollector<'a> {
    file: usize,
    wanted: &'a HashSet<NodeId>,
    spans: &'a mut HashMap<(usize, NodeId), Span>,
}

impl<'ast> Visit<'ast> for SpanCollector<'_> {
    fn visit_expr(&mut self, node: &'ast Expr) {
        if self.wanted.contains(&node.id) {
            self.spans.insert((self.file, node.id), node.span);
        }
        walk_expr(self, node);
    }
}

impl Resolver {
    /// Record an initializer node whose diagnostics the
    /// instance-initializer evaluation does not re-emit.
    pub(crate) fn note_no_dup_init(&mut self, file: usize, node: NodeId) {
        // Never key synthetic nodes: id 0 is shared per file.
        if node != UNNUMBERED_NODE {
            self.no_dup_inits.insert((file, node));
        }
    }

    /// Resolve the spans of every referenced initializer node from
    /// the retained programs: `(file, NodeId) -> span`.
    fn init_spans(&self, wanted: &HashSet<(usize, NodeId)>) -> HashMap<(usize, NodeId), Span> {
        let mut spans = HashMap::new();
        for (file, program) in self.programs.iter().enumerate() {
            let nodes: HashSet<NodeId> = wanted
                .iter()
                .filter(|(f, _)| *f == file)
                .map(|(_, node)| *node)
                .collect();
            if nodes.is_empty() {
                continue;
            }
            let mut collector = SpanCollector {
                file,
                wanted: &nodes,
                spans: &mut spans,
            };
            collector.visit_program(program);
        }
        spans
    }

    /// Duplicate error diagnostics raised inside class-member
    /// initializers: the reference evaluates each member initializer
    /// twice (`ConstantEvaluator.java:2636` binding evaluation and
    /// `:3611` instance-initializer evaluation). The binding
    /// evaluation's `IncompatibleDefaultValue` and its paired
    /// instance-init coercion (recorded in `no_dup_inits`) emit once.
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
        let mut wanted: HashSet<(usize, NodeId)> = self.no_dup_inits.clone();
        wanted.extend(ranges.iter().map(|r| (r.file, r.init)));
        let spans = self.init_spans(&wanted);
        // Resolved initializer ranges: `(file, start, end, stmt node)`.
        // A range whose node no longer resolves in the retained
        // program (solely synthetic ids, excluded at record time)
        // contributes nothing.
        let resolved: Vec<(usize, usize, usize, NodeId)> = ranges
            .iter()
            .filter_map(|r| {
                spans
                    .get(&(r.file, r.init))
                    .map(|span| (r.file, span.offset, span.end(), r.stmt))
            })
            .collect();
        if resolved.is_empty() {
            return;
        }
        // Spans whose diagnostics never duplicate (file-blind, as
        // recorded: the recorded sites are per-initializer spans).
        let no_dup: Vec<Span> = self
            .no_dup_inits
            .iter()
            .filter_map(|key| spans.get(key).copied())
            .collect();
        let files = self.files.clone();
        // Group key (file, statement node) per eligible diagnostic,
        // in original order; copies grouped by key, inserted after
        // the key's last original diagnostic.
        let mut group_of: Vec<Option<(usize, NodeId)>> = Vec::with_capacity(self.diagnostics.len());
        let mut copies_by_group: HashMap<(usize, NodeId), Vec<Diagnostic>> = HashMap::new();
        let mut last_of_group: HashMap<(usize, NodeId), usize> = HashMap::new();
        for (index, d) in self.diagnostics.iter().enumerate() {
            let key = (d.severity == Severity::Error
                && d.code != AscCode::IncompatibleDefaultValue
                && !no_dup.contains(&d.span))
            .then(|| {
                let file = files.iter().position(|p| p == &d.path)?;
                resolved.iter().find_map(|(range_file, start, end, stmt)| {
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
