// SPDX-License-Identifier: LGPL-3.0-or-later
//! Row name/value extraction of
//! `ComponentCollectionResult::read` (split of
//! `read.rs` for the layout limit).

use crate::xfl::initializer_analysis::{is_number_value_item, uncoerced};
use ffdec_graph::ir::query;
use ffdec_graph::ir::{ExprKind, ExprRef, Lit};

/// Row name/value extraction of [`ComponentCollectionResult::read`].
pub(crate) fn read_rows(
    array_value: &ExprRef,
    item_class: Option<&str>,
) -> Option<Vec<Vec<(String, String)>>> {
    let mut rows_out: Vec<Vec<(String, String)>> = Vec::new();
    let ExprKind::ArrayLit(rows) = &uncoerced(array_value).kind else {
        return None;
    };
    for row in rows {
        let ExprKind::ObjectLit(pairs) = &row.kind else {
            return None;
        };
        let mut values: Vec<(String, String)> = Vec::new();
        for pair in pairs {
            let (name_expr, pair_value) = (&pair.name, &pair.value);
            let ExprKind::Lit(Lit::Str(name)) = &name_expr.kind else {
                return None;
            };
            let name = name.to_string();
            let value = if let ExprKind::Lit(Lit::Str(text)) = &pair_value.kind {
                text.to_string()
            } else if name == "data"
                && (is_number_value_item(pair_value)
                    || matches!(pair_value.kind, ExprKind::Lit(Lit::Bool(_)))
                    || matches!(pair_value.kind, ExprKind::Lit(Lit::Null)))
            {
                if matches!(pair_value.kind, ExprKind::Lit(Lit::Null)) {
                    "null".to_string()
                } else {
                    query::const_ecma_value(pair_value)?.to_string_value()
                }
            } else {
                return None;
            };
            let valid_name = name == "label"
                || if item_class == Some("fl.data.SimpleCollectionItem") {
                    name == "data"
                } else {
                    name == "source"
                };
            if !valid_name || values.iter().any(|(existing, _)| existing == &name) {
                return None;
            }
            values.push((name, value));
        }
        rows_out.push(values);
    }

    Some(rows_out)
}
