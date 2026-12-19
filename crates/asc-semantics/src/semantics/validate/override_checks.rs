//! Validate-path override tails (`validate/checks.rs` split):
//! search-kind slot handling for kind-crossing marked overrides
//! (`FlowAnalyzer.java:3742-3801`, `:3885-3901`) and accessor-pair
//! agreement against inherited opposite slots
//! (`ConstantEvaluator.java:2696-2717`).

use super::CheckDiagnostic;
use super::checks::FileChecks;
use super::tables::{ClassInfo, MethodSigRecord, Vis};

/// Final-redefinition message shape by definition kind
/// (`FlowAnalyzer.java:3797-3800`).
pub(crate) fn final_message(record: &MethodSigRecord) -> &'static str {
    if record.sig.is_getter || record.sig.is_setter {
        "Cannot override a final accessor."
    } else {
        "Cannot redefine a final method."
    }
}

impl FileChecks<'_> {
    /// No same-kind slot: the `hasNames` search slot (another kind)
    /// reports `Incompatible override.`, then its final check; only
    /// a completely missing name is `OverrideNotFound`. A data slot
    /// defines both GET and SET names (`Builder.java:319-320`).
    pub(crate) fn check_override_search(
        &self,
        chain: &[&ClassInfo],
        record: &MethodSigRecord,
        out: &mut Vec<CheckDiagnostic>,
    ) {
        let search_set = record.sig.is_setter;
        let search_hit = chain.iter().find_map(|base| {
            base.methods.iter().find(|m| {
                m.name == record.name
                    && if search_set {
                        m.sig.is_setter
                    } else {
                        !m.sig.is_setter
                    }
            })
        });
        let field_found = chain.iter().any(|base| {
            base.fields
                .iter()
                .any(|f| f.name == record.name && f.info.vis != Vis::Private)
        });
        if search_hit.is_none() && !field_found {
            self.push(
                record.sig.span,
                "Method marked override must override another method.".to_string(),
                out,
            );
        } else {
            self.push(record.sig.span, "Incompatible override.".to_string(), out);
            if search_hit.is_some_and(|m| m.sig.is_final) {
                self.push(record.sig.span, final_message(record).to_string(), out);
            }
        }
    }

    /// Accessor-pair agreement against the inherited opposite slot,
    /// evaluated after the signature check (the FunctionCommonNode
    /// pass runs inside the definition evaluation first).
    pub(crate) fn check_override_pairing(
        &self,
        chain: &[&ClassInfo],
        record: &MethodSigRecord,
        out: &mut Vec<CheckDiagnostic>,
    ) {
        if !record.sig.is_getter && !record.sig.is_setter {
            return;
        }
        let opposite = chain.iter().find_map(|base| {
            base.methods.iter().find(|m| {
                m.name == record.name
                    && if record.sig.is_getter {
                        m.sig.is_setter
                    } else {
                        m.sig.is_getter
                    }
            })
        });
        if let Some(other) = opposite {
            let (def_ty, other_ty) = if record.sig.is_getter {
                (
                    record.sig.ret.as_str(),
                    other.sig.params.first().map_or("*", String::as_str),
                )
            } else {
                (
                    record.sig.params.first().map_or("*", String::as_str),
                    other.sig.ret.as_str(),
                )
            };
            if def_ty != "*" && other_ty != "*" && def_ty != other_ty {
                self.push(
                    record.sig.pair_span,
                    "Accessor types must match.".to_string(),
                    out,
                );
            }
        }
    }
}
