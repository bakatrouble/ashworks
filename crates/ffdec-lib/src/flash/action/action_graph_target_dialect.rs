// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.ActionGraphTargetDialect`:
//! the AS2 dialect singleton.
//!
//! Documented deviations:
//! - Java `valToItem` returns `null` for `null` and for
//!   unhandled types; the port trait takes the port
//!   `EcmaValue` domain (all handled) and returns a box.
//! - ECMA `ArrayType`/`ObjectType` values have no port
//!   `EcmaValue` variants yet, so the Java
//!   `InitArray`/`InitObject` arms are deferred until
//!   the ECMA object port lands (documented here).
//! - `writeTemporaryDeclaration` always writes the
//!   initializer (the port trait passes a non-null
//!   value where Java checks `value != null`).

use std::rc::Rc;

use ash_ast::as2::ast::{Declaration, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::flash::EcmaValue;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::item_enum::GraphItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::model::true_item::TrueItem;

use super::model::direct_value_action_item::DirectValueActionItem;
use super::model::init_array_action_item::InitArrayActionItem;
use super::model::init_object_action_item::InitObjectActionItem;
use crate::flash::abc::avm2::model::decimal_value_avm2_item::DecimalValueAvm2Item;
use crate::flash::abc::avm2::model::float4_value_avm2_item::Float4ValueAvm2Item;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::not_compile_time_item::NotCompileTimeItem;

/// AS2 dialect (Java `ActionGraphTargetDialect`).
#[derive(Debug)]
pub struct ActionGraphTargetDialect;

impl ActionGraphTargetDialect {
    /// Shared instance (Java `INSTANCE`).
    #[must_use]
    pub fn instance() -> Rc<dyn GraphTargetDialect> {
        Rc::new(Self)
    }

    fn dialect_ref() -> Rc<dyn GraphTargetDialect> {
        Self::instance()
    }
}

impl GraphTargetDialect for ActionGraphTargetDialect {
    fn get_name(&self) -> String {
        "Action".to_string()
    }

    fn val_to_item(&self, value: &EcmaValue) -> ItemId {
        alloc_current(match value {
            EcmaValue::Bool(true) => GraphItem::from(Box::new(TrueItem::new(
                Some(Self::dialect_ref()),
                None,
                None,
            ))),
            EcmaValue::Bool(false) => GraphItem::from(Box::new(FalseItem::new(
                Some(Self::dialect_ref()),
                None,
                None,
            ))),
            EcmaValue::Str(text) => GraphItem::from(Box::new(DirectValueActionItem::new_value(
                PushValue::Str(text.clone()),
            ))),
            EcmaValue::Number(number) => {
                // Java Long/Integer/Double arms all build
                // a DirectValueActionItem; the port number
                // is a double (integral values keep their
                // numeric result through getResult).
                GraphItem::from(Box::new(DirectValueActionItem::new_value(
                    PushValue::Double(*number),
                )))
            }
            EcmaValue::Null => {
                GraphItem::from(Box::new(DirectValueActionItem::new_value(PushValue::Null)))
            }
            EcmaValue::Undefined => GraphItem::from(Box::new(DirectValueActionItem::new_value(
                PushValue::Undefined,
            ))),
            // Java valToItem ArrayType/ObjectType arms
            // (ActionGraphTargetDialect.java:92-109).
            EcmaValue::Array(array) => GraphItem::from(Box::new(InitArrayActionItem::new(
                None,
                None,
                array.values().iter().map(|v| self.val_to_item(v)).collect(),
            ))),
            // Java valToItem has no Decimal128/Float4 arms
            // (returns null); item forms are stand-ins.
            EcmaValue::Decimal(decimal) => GraphItem::from(Box::new(DecimalValueAvm2Item::new(
                None,
                None,
                decimal.clone(),
            ))),
            EcmaValue::Float4(float4) => GraphItem::from(Box::new(Float4ValueAvm2Item::new(
                None,
                None,
                float4.values,
            ))),
            // Java valToItem returns null for NotCompileTime
            // (no instanceof arm matches); the item form is
            // the port stand-in (NCT unification).
            EcmaValue::NotCompileTime(_) => {
                GraphItem::from(Box::new(NotCompileTimeItem::new(None, None, None)))
            }
            EcmaValue::Object(object) => {
                let mut names = Vec::new();
                let mut values = Vec::new();
                for name in object.get_attribute_names() {
                    names.push(self.val_to_item(&EcmaValue::Str(name.clone())));
                    values.push(self.val_to_item(&object.get_attribute(name)));
                }
                GraphItem::from(Box::new(InitObjectActionItem::new(
                    None, None, names, values,
                )))
            }
        })
    }

    fn does_allow_multilevel_breaks(&self) -> bool {
        false
    }

    fn temporary_declaration_tokens(
        &self,
        shared: &SharedContext,
        state: &RenderState,
        suffix: &str,
        temp_index: i32,
        value: ItemId,
    ) -> ItemTokens {
        let value_expr = with_item(value, |item| {
            item.tokens_try_with(value, shared, state, "", false)
                .expr_as2()
        });
        let declaration = Declaration {
            name: As2Spanned::new(As2Span::default(), format!("_temp{suffix}_{temp_index}")),
            value: value_expr,
            type_name: None,
        };
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Declare(Box::new(As2Spanned::new(As2Span::default(), declaration))),
        ))
    }
}
