// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.CallAVM2Item`
//! (bundled ECMA function evaluation landed via
//! the `ecma_script` port — parseInt/parseFloat/Number/
//! isNaN/int/uint + the URI family; the `Callable`
//! function branch has no port implementors yet, as
//! upstream only `RegExpAvm2Item` qualifies).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use super::get_lex_avm2_item::GetLexAvm2Item;
use super::get_property_avm2_item::GetPropertyAvm2Item;
use super::new_function_avm2_item::NewFunctionAvm2Item;

/// Bundled ECMA function names (Java `bundledFunctions`
/// keys in `CallAVM2Item`).
const BUNDLED_FUNCTION_NAMES: [&str; 12] = [
    "parseInt",
    "parseFloat",
    "Number",
    "isNaN",
    "int",
    "uint",
    "encodeURI",
    "decodeURI",
    "encodeURIComponent",
    "decodeURIComponent",
    "escape",
    "unescape",
];

/// Call item (Java `CallAVM2Item`).
#[derive(Debug)]
pub struct CallAvm2Item {
    avm2: Avm2ItemBase,
    /// Receiver (Java `receiver`).
    pub receiver: crate::graph::item_arena::ItemId,
    /// Function (Java `function`).
    pub function: crate::graph::item_arena::ItemId,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<crate::graph::item_arena::ItemId>,
}

impl CallAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            receiver: arena.copy_subtree(self.receiver),
            function: arena.copy_subtree(self.function),
            arguments: self
                .arguments
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl CallAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            receiver: self.receiver,
            function: self.function,
            arguments: self.arguments.clone(),
        }
    }
}

impl CallAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        receiver: crate::graph::item_arena::ItemId,
        function: crate::graph::item_arena::ItemId,
        arguments: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            receiver,
            function,
            arguments,
        }
    }

    /// Java `hashCode()` (`97`-based over receiver,
    /// function, arguments list hash; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 5;
        hash = 97 * hash
            + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.receiver)));
        hash = 97 * hash
            + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.function)));
        let args_hash: i32 = self.arguments.iter().fold(1, |acc, arg| {
            31 * acc + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(*arg)))
        });
        hash = 97 * hash + args_hash;
        hash
    }
}

impl GraphTargetItem for CallAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.receiver);
        visitor.visit(self.function);
        for argument in &self.arguments {
            visitor.visit(*argument);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let function_toks = crate::graph::item_arena::with_item(self.function, |item| {
            item.tokens(local_data).render_as3()
        })
        .unwrap_or_default();
        let function_rc = crate::graph::unit_arena::must_rc(self.function);
        let function_any = function_rc.as_any();
        let callee: String =
            if crate::graph::item_arena::with_item(self.function, |item| item.get_precedence())
                .unwrap_or_default()
                > PRECEDENCE_PRIMARY
                || function_any.downcast_ref::<NewFunctionAvm2Item>().is_some()
            {
                format!("({function_toks})")
            } else {
                function_toks
            };
        let args_toks: Vec<String> = self
            .arguments
            .iter()
            .map(|argument| {
                crate::graph::item_arena::with_item(*argument, |item| {
                    item.tokens(local_data).render_as3()
                })
                .unwrap_or_default()
            })
            .collect();
        ItemTokens::literal_as3(&format!("{callee}({})", args_toks.join(",")))
    }

    fn get_result(&self) -> Option<crate::flash::EcmaValue> {
        // Java CallAVM2Item.getResult (:175-195): gated on
        // isCompileTime; a null argument result returns
        // Boolean.FALSE (upstream quirk, preserved).
        use crate::flash::EcmaValue;
        if !self.is_compile_time() {
            return None;
        }
        let mut oargs: Vec<EcmaValue> = Vec::new();
        for argument in &self.arguments {
            match crate::graph::item_arena::with_item(*argument, |item| item.get_result())
                .unwrap_or_default()
            {
                Some(result) => oargs.push(result),
                // Java: `if (r == null) return false;`
                None => return Some(EcmaValue::Bool(false)),
            }
        }
        if let Some(get_lex) = crate::graph::unit_arena::must_rc(self.function)
            .as_any()
            .downcast_ref::<GetLexAvm2Item>()
        {
            let prop_name = get_lex.get_raw_property_name();
            return bundled_call(&prop_name, &oargs);
        }
        // Callable-function branch (Java :192-194): no port
        // items implement Callable yet (RegExpAvm2Item.call
        // upstream; see module doc).
        None
    }

    fn is_compile_time(&self) -> bool {
        if !self.arguments.iter().all(|argument| {
            crate::graph::item_arena::with_item(*argument, |item| item.is_compile_time())
                .unwrap_or_default()
        }) {
            return false;
        }
        if let Some(get_lex) = crate::graph::unit_arena::must_rc(self.function)
            .as_any()
            .downcast_ref::<GetLexAvm2Item>()
        {
            return BUNDLED_FUNCTION_NAMES.contains(&get_lex.get_raw_property_name().as_str());
        }
        false
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        let function_rc = crate::graph::unit_arena::must_rc(self.function);
        let function_any = function_rc.as_any();
        if let Some(get_property) = function_any.downcast_ref::<GetPropertyAvm2Item>() {
            return get_property.call_type.unwrap_or_else(|| {
                crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
            });
        }
        if let Some(get_lex) = function_any.downcast_ref::<GetLexAvm2Item>() {
            return get_lex.call_type.unwrap_or_else(|| {
                crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
            });
        }
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<CallAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.receiver, other_item.receiver)
                    && objects_value_equals(self.function, other_item.function)
                    && self.arguments.len() == other_item.arguments.len()
                    && self
                        .arguments
                        .iter()
                        .zip(other_item.arguments.iter())
                        .all(|(arg, other_arg)| objects_value_equals(*arg, *other_arg))
            })
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

/// Java `bundledFunctions` dispatch (CallAVM2Item.java
/// :64-150): evaluates the named ECMA builtin over the
/// port domain. `args[0]` indexing mirrors the Java
/// `args.get(0)` (throws `IndexOutOfBoundsException` on
/// empty args upstream). The `parseInt` radix reads
/// `args.get(0)` again instead of `args.get(1)` when a
/// second argument is present (:70-72) — preserved
/// verbatim.
fn bundled_call(name: &str, args: &[crate::flash::EcmaValue]) -> Option<crate::flash::EcmaValue> {
    use crate::flash::EcmaValue;
    use crate::flash::ecma::ecma_script as es;
    use crate::flash::ecma::ecma_script_uri as uri;
    let result = match name {
        "parseInt" => {
            let zero = EcmaValue::Number(0.0);
            let radix = if args.len() > 1 { &args[0] } else { &zero };
            es::parse_int(&args[0], radix)
        }
        "parseFloat" => EcmaValue::Number(es::parse_float(&args[0])),
        "Number" => EcmaValue::Number(es::to_number(&args[0])),
        "isNaN" => EcmaValue::Bool(es::is_nan(&args[0])),
        "int" => EcmaValue::Number(f64::from(es::to_int32(&args[0]))),
        "uint" => EcmaValue::Number(f64::from(es::to_uint32(&args[0]))),
        "encodeURI" => EcmaValue::Str(uri::encode_uri(&args[0])),
        "decodeURI" => EcmaValue::Str(uri::decode_uri(&args[0])),
        "encodeURIComponent" => EcmaValue::Str(uri::encode_uri_component(&args[0])),
        "decodeURIComponent" => EcmaValue::Str(uri::decode_uri_component(&args[0])),
        "escape" => EcmaValue::Str(uri::escape(&args[0])),
        "unescape" => EcmaValue::Str(uri::unescape(&args[0])),
        _ => return None,
    };
    Some(result)
}

impl Avm2Item for CallAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for CallAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
