// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.xfl.ComponentCollectionConverter`:
//! recognizes the collection-copy loop emitted by
//! Flash (DataProvider population) without executing
//! it, and serializes it back to the Inspector
//! collection string. IR form:
//! statement/expression pattern matching over the
//! structured tree instead of legacy item downcasts;
//! multiname identity ports by resolved name/display.
//!
//! Documented deviations: numeric `data` cell
//! rendering uses ECMA number-to-string (Java
//! `String.valueOf(Number)` — see
//! `initializer_analysis` module doc).

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::xfl::component_definition::ComponentParameter;
use crate::flash::xfl::initializer_analysis::{
    is_number_value_item, stmt_assign_parts, stmt_set_local_parts, uncoerced,
};
use crate::ir::query;
use crate::ir::{BinOp, ExprKind, ExprRef, Lit, Stmt, UnOp};

/// Recognized collection construction (Java
/// `Result`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComponentCollectionResult {
    /// DataProvider class (Java `providerClass`).
    pub provider_class: Option<String>,
    /// Item class (Java `itemClass`).
    pub item_class: Option<String>,
    /// Rows as ordered name/value pairs (Java
    /// `rows` LinkedHashMaps).
    pub rows: Vec<Vec<(String, String)>>,
}

impl ComponentCollectionResult {
    /// Serializes to the Inspector collection string
    /// (Java `Result.serialize`).
    #[must_use]
    pub fn serialize(&self, schema: &ComponentParameter) -> Option<String> {
        if schema.parameter_type != "Collection" {
            return None;
        }
        let header: Vec<&str> = schema.default_value.split(", ").collect();
        if header.len() != 5
            || self.provider_class.as_deref() != Some(header[0])
            || self.item_class.as_deref() != Some(header[1])
        {
            return None;
        }
        if self.rows.is_empty() {
            return Some(schema.default_value.clone());
        }
        let columns: Vec<String> = self.rows[0].iter().map(|(name, _)| name.clone()).collect();
        let mut values: Vec<String> = vec![
            header[0].to_string(),
            header[1].to_string(),
            header[2].to_string(),
            columns.len().to_string(),
        ];
        for column in &columns {
            values.push(column.clone());
            values.push("5".to_string()); // CS6 String column
            values.push(String::new());
            values.push(String::new());
        }
        values.push(self.rows.len().to_string());
        for row in &self.rows {
            let row_keys: Vec<&str> = row.iter().map(|(name, _)| name.as_str()).collect();
            let first_keys: Vec<&str> =
                self.rows[0].iter().map(|(name, _)| name.as_str()).collect();
            if row_keys.len() != first_keys.len()
                || row_keys.iter().any(|key| !first_keys.contains(key))
            {
                return None;
            }
            for column in &columns {
                let value = row
                    .iter()
                    .find(|(name, _)| name == column)
                    .map_or("", |(_, value)| value.as_str());
                // Keep unsupported multiline values in
                // the original AS initializer.
                if value.contains('\n') || value.contains('\r') {
                    return None;
                }
                values.push(escape_collection_value(value));
            }
        }
        Some(values.join(", "))
    }

    /// Recognizes the collection-copy loop starting
    /// at `start` (Java static `read`).
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
    )]
    #[must_use]
    pub fn read(
        _pool: &Avm2ConstantPool,
        items: &[Stmt],
        start: usize,
    ) -> Option<ComponentCollectionResult> {
        if start + 4 >= items.len() {
            return None;
        }
        let (provider_reg, provider_value) = stmt_set_local_parts(&items[start])?;
        let (array_reg, array_value) = stmt_set_local_parts(&items[start + 1])?;
        let (index_reg, index_value) = stmt_set_local_parts(&items[start + 2])?;
        let array_value = array_value?;
        if !matches!(uncoerced(&array_value).kind, ExprKind::ArrayLit(_)) {
            return None;
        }
        let index_value = index_value?;
        if !matches!(&index_value.kind, ExprKind::Lit(Lit::Int(0, _, _))) {
            return None;
        }
        let Stmt::While { cond, body, .. } = &items[start + 3] else {
            return None;
        };
        let (final_target, final_value, _) = stmt_assign_parts(&items[start + 4])?;
        if cond.len() != 1 {
            return None;
        }
        let ExprKind::Binary {
            op: BinOp::Lt,
            left: cond_left,
            right: cond_right,
            ..
        } = &cond[0].kind
        else {
            return None;
        };
        if body.len() != 5 {
            return None;
        }
        let (item_reg, item_value) = stmt_set_local_parts(&body[0])?;
        let (object_reg, object_value) = stmt_set_local_parts(&body[1])?;
        if register(cond_left) != index_reg
            || !property(cond_right, array_reg, -1, Some("length"))
            || !property(object_value.as_ref()?, array_reg, index_reg, None)
        {
            return None;
        }
        let Stmt::ForIn {
            expr,
            body: copy_body,
            ..
        } = &body[2]
        else {
            return None;
        };
        let ExprKind::Binary {
            op: BinOp::In,
            left: key_expr,
            right: collection_expr,
            ..
        } = &expr.kind
        else {
            return None;
        };
        // addItem call statement.
        let Stmt::Expr(add_expr) = &body[3] else {
            return None;
        };
        let (add_receiver, add_name, add_args) = query::call_parts(add_expr)?;
        // Increment statement.
        let inc_reg = match &body[4] {
            Stmt::Expr(e) => match &e.kind {
                ExprKind::Unary {
                    op: UnOp::PostInc | UnOp::PreInc,
                    operand,
                    ..
                } => register(operand),
                _ => return None,
            },
            _ => return None,
        };
        if inc_reg != index_reg {
            return None;
        }
        let key = register(key_expr);
        if register(collection_expr) != object_reg || copy_body.len() != 1 {
            return None;
        }
        let (assign_target, assign_value, _) = stmt_assign_parts(&copy_body[0])?;
        let registers = [
            provider_reg,
            array_reg,
            index_reg,
            item_reg,
            object_reg,
            key,
        ];
        let distinct = registers
            .iter()
            .enumerate()
            .all(|(i, reg)| !registers[..i].contains(reg));
        if !distinct
            || registers.iter().any(|reg| *reg <= 0)
            || register_of_member_base(&assign_target) != item_reg
            || !property_name(&assign_target, key, None)
            || !property(assign_value.as_ref()?, object_reg, key, None)
            || register(add_receiver) != provider_reg
            || add_name.as_deref() != Some("addItem")
            || add_args.len() != 1
            || register(&add_args[0]) != item_reg
            || register(final_value.as_ref()?) != provider_reg
            || !matches!(&final_target.kind, ExprKind::Member { .. })
        {
            return None;
        }
        let mut result = ComponentCollectionResult {
            provider_class: construction(provider_value.as_ref()?),
            item_class: construction(item_value.as_ref()?),
            rows: Vec::new(),
        };
        if result.provider_class.as_deref() != Some("fl.data.DataProvider")
            || !matches!(
                result.item_class.as_deref(),
                Some("fl.data.SimpleCollectionItem" | "fl.data.TileListCollectionItem")
            )
        {
            return None;
        }
        let ExprKind::ArrayLit(rows) = &uncoerced(&array_value).kind else {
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
                    || if result.item_class.as_deref() == Some("fl.data.SimpleCollectionItem") {
                        name == "data"
                    } else {
                        name == "source"
                    };
                if !valid_name || values.iter().any(|(existing, _)| existing == &name) {
                    return None;
                }
                values.push((name, value));
            }
            result.rows.push(values);
        }
        Some(result)
    }
}

/// Register index of an expression after uncoercing
/// (Java `register`); -1 when not a local read.
fn register(expr: &ExprRef) -> i32 {
    match &uncoerced(expr).kind {
        ExprKind::Local { reg, .. } => *reg,
        _ => -1,
    }
}

/// Register of a member target's base (Java
/// `register(assignment.object)`).
fn register_of_member_base(target: &ExprRef) -> i32 {
    match &target.kind {
        ExprKind::Member {
            base: Some(base), ..
        } => register(base),
        _ => -1,
    }
}

/// Constructed class qualified name (Java
/// `construction`): findproperty `new` with no args;
/// the retained member display ports the qualified
/// multiname (`::` reads as `.`).
fn construction(value: &ExprRef) -> Option<String> {
    let ExprKind::New { callee, args } = &uncoerced(value).kind else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    let ExprKind::Member {
        base: None,
        display,
        eval_name: Some(_),
        name,
        namespace,
        ..
    } = &callee.kind
    else {
        return None;
    };
    if name.is_some() || namespace.is_some() {
        return None;
    }
    Some(display.replace("::", "."))
}

/// `object.name`/`object[<reg>]` match (Java
/// `property`).
fn property(item: &ExprRef, object_reg: i32, index: i32, name: Option<&str>) -> bool {
    let ExprKind::Member { base, .. } = &uncoerced(item).kind else {
        return false;
    };
    let Some(base) = base else {
        return false;
    };
    register(base) == object_reg && property_name(item, index, name)
}

/// Multiname shape match (Java `propertyName`).
fn property_name(item: &ExprRef, index: i32, name: Option<&str>) -> bool {
    let ExprKind::Member {
        eval_name,
        name: runtime_name,
        namespace,
        ..
    } = &uncoerced(item).kind
    else {
        return false;
    };
    if namespace.is_some() {
        return false;
    }
    match name {
        None => runtime_name
            .as_ref()
            .is_some_and(|runtime| register(runtime) == index),
        Some(expected) => runtime_name.is_none() && eval_name.as_deref() == Some(expected),
    }
}

/// Collection cell escaping (Java chained replaces;
/// evaluation order preserved — `&` first, `,` last
/// producing `&amp;#2C`).
fn escape_collection_value(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace(',', "&amp;#2C")
}
