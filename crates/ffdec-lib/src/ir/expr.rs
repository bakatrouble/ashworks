// SPDX-License-Identifier: LGPL-3.0-or-later
//! Expression types of the FLEX-275 IR (see `ir/mod.rs`).

use std::rc::Rc;

use super::ExprRef;
use super::ops::{BinOp, UnOp};

/// Literal values, pre-parsed at conversion (Java items
/// re-parsed numbers on every `getResult`).
#[derive(Debug, Clone)]
pub enum Lit {
    /// `null`.
    Null,
    /// `undefined`.
    Undefined,
    /// Boolean literal.
    Bool(bool),
    /// Integer literal (Java formatted text; bool =
    /// smart-format MULTIPLICATIVE precedence).
    Int(i32, Rc<str>, bool),
    /// Double literal (display via `number_to_string`).
    Number(f64),
    /// Float literal (`f` suffix when finite).
    Float(f32),
    /// Decimal literal (display pre-rendered).
    Decimal(Rc<str>),
    /// String literal (raw value; escaping at print).
    Str(Rc<str>),
    /// `NaN` (Number flavour).
    NaN,
    /// `NaN` (Decimal flavour, prints `NaN`).
    DecimalNaN,
    /// `float4(a,b,c,d)`.
    Float4([f32; 4]),
}

/// Rendered type name (`None` = unbounded); `is_type_item`
/// mirrors the Java `TypeItem` downcast (set_type_ins.rs).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TypeExpr {
    /// Rendered type name.
    pub name: Rc<str>,
    /// Backed by a Java `TypeItem` (vs other type items).
    pub is_type_item: bool,
    /// `TypeItem` identity key (`type_eq`: ns + chain);
    /// `Some` iff `is_type_item` (rendered names alone
    /// are not equality).
    pub key: Option<Rc<str>>,
}

impl TypeExpr {
    /// Wraps a rendered type name (non-`TypeItem` source).
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: Rc::from(name),
            is_type_item: false,
            key: None,
        }
    }

    /// Wraps a `TypeItem`-backed type name with its
    /// identity key.
    #[must_use]
    pub fn type_item(name: &str, key: Rc<str>) -> Self {
        Self {
            name: Rc::from(name),
            is_type_item: true,
            key: Some(key),
        }
    }

    /// The rendered name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.name
    }
}

/// Object-literal pair.
#[derive(Debug)]
pub struct ObjectPair {
    /// Name expression.
    pub name: ExprRef,
    /// Parenthesize the name (Java `NameValuePair` rule).
    pub name_paren: bool,
    /// Value expression.
    pub value: ExprRef,
}

/// Expression kinds.
#[derive(Debug)]
pub enum ExprKind {
    /// Literal.
    Lit(Lit),
    /// Local register read.
    Local {
        /// Register index.
        reg: i32,
        /// Computed value feeding eval.
        computed: Option<ExprRef>,
        /// Declared type.
        ty: Option<TypeExpr>,
    },
    /// `this` (display resolved by the naming pass).
    This {
        /// Rendered text (`this` or `<Class>.this`).
        display: Rc<str>,
        /// Class-name last segment (basic-object eval).
        class_last: Option<Rc<str>>,
        /// Basic-object flag.
        basic_object: bool,
        /// Return type.
        ty: Option<TypeExpr>,
    },
    /// `global`.
    Global,
    /// Scope read (display resolved at naming).
    GetLex {
        display: Rc<str>,
        raw: Rc<str>,
        ty: Option<TypeExpr>,
        call_type: Option<TypeExpr>,
    },
    /// Slot read; display resolved at naming.
    Slot {
        /// Rendered slot name.
        display: Rc<str>,
        /// Scope item (traversal only).
        scope: Option<ExprRef>,
        /// Slot type.
        ty: Option<TypeExpr>,
    },
    /// Member read (`base: None` = empty base).
    Member {
        base: Option<ExprRef>,
        display: Rc<str>,
        dot: bool,
        null_cond: bool,
        eval_name: Option<Rc<str>>,
        ty: Option<TypeExpr>,
        call_type: Option<TypeExpr>,
    },
    /// Computed member `base[index]`.
    Index {
        /// Base expression.
        base: ExprRef,
        /// Index expression.
        index: ExprRef,
    },
    /// Call `callee(args)`.
    Call {
        /// Callee expression.
        callee: ExprRef,
        /// Arguments.
        args: Vec<ExprRef>,
    },
    /// Method call `receiver.name(args)`.
    CallMethod {
        /// Receiver expression.
        receiver: ExprRef,
        /// Method name text.
        method: Rc<str>,
        /// Arguments.
        args: Vec<ExprRef>,
    },
    /// `new callee(args)`.
    New {
        /// Callee expression.
        callee: ExprRef,
        /// Arguments.
        args: Vec<ExprRef>,
    },
    /// `(getDefinitionByName("ns."+name))` construct callee.
    GetDefByName {
        /// Fully-qualified `flash.utils.` prefix.
        qualified: bool,
        /// Namespace prefix text (without quotes/`+`).
        ns_prefix: Option<Rc<str>>,
        /// Runtime name expression.
        name: ExprRef,
    },
    /// `super.name` read.
    SuperMember {
        /// Receiver prefix (absent for `this`/findproperty).
        prefix: Option<ExprRef>,
        /// Name expression.
        name: ExprRef,
    },
    /// `super.name(args)` call.
    SuperCall {
        /// Receiver prefix.
        prefix: Option<ExprRef>,
        /// Name expression.
        name: ExprRef,
        /// Arguments.
        args: Vec<ExprRef>,
    },
    /// `super(args)` constructor call.
    SuperConstruct {
        /// Receiver prefix.
        prefix: Option<ExprRef>,
        /// Arguments.
        args: Vec<ExprRef>,
    },
    /// Standalone multiname (rendered at naming).
    NameExpr {
        /// Rendered text.
        text: Rc<str>,
        /// Runtime name child (traversal).
        name: Option<ExprRef>,
        /// Namespace child (traversal).
        namespace: Option<ExprRef>,
    },
    /// `§§findproperty(name)`.
    FindProperty {
        /// Property name expression.
        name: ExprRef,
    },
    /// Binary operation.
    Binary {
        /// Operator.
        op: BinOp,
        /// Left operand.
        left: ExprRef,
        /// Right operand.
        right: ExprRef,
        /// Left coerce (simplify only).
        coerce_left: Option<Rc<str>>,
        /// Right coerce (simplify only).
        coerce_right: Option<Rc<str>>,
    },
    /// Unary operation.
    Unary {
        /// Operator.
        op: UnOp,
        /// Operand.
        operand: ExprRef,
        /// Declared type (pre/post inc/dec items).
        ty: Option<TypeExpr>,
    },
    /// Assignment expression (setproperty form).
    Assign {
        /// Target expression.
        target: ExprRef,
        /// Assigned value.
        value: Option<ExprRef>,
        /// Compound operator text (without `=`).
        compound: Option<Rc<str>>,
        /// Declared type (set-coerce elision).
        ty: Option<TypeExpr>,
    },
    /// Set-local expression form.
    AssignLocal {
        /// Register index.
        reg: i32,
        /// Assigned value.
        value: Option<ExprRef>,
        /// Compound operator text.
        compound_op: Option<Rc<str>>,
        /// Compound value.
        compound_value: Option<ExprRef>,
        /// Declared type.
        ty: Option<TypeExpr>,
        /// Hide-value flag (prints the name only).
        hide_value: bool,
    },
    /// Ternary conditional.
    Conditional {
        /// Condition.
        cond: ExprRef,
        /// True branch.
        then_: ExprRef,
        /// False branch.
        else_: ExprRef,
    },
    /// Comma expression (prints parenthesized).
    Comma(Vec<ExprRef>),
    /// `Type(value)` coerce (Java `CoerceAVM2Item`).
    Coerce {
        /// Wrapped value.
        value: ExprRef,
        /// Target type.
        ty: TypeExpr,
        /// Downcast display decision (naming pass).
        display_downcast: bool,
    },
    /// `Type(value)` convert (Java `ConvertAVM2Item`).
    Convert {
        /// Wrapped value.
        value: ExprRef,
        /// Target type.
        ty: TypeExpr,
    },
    /// Array literal `[a,b]`.
    ArrayLit(Vec<ExprRef>),
    /// Object literal `{k:v}` pairs.
    ObjectLit(Vec<ObjectPair>),
    /// Function reference (rendered at naming).
    FunctionRef {
        /// Rendered text.
        display: Rc<str>,
    },
    /// `delete target`.
    Delete {
        /// Target expression.
        target: ExprRef,
    },
    /// `object.<params>` apply-type.
    ApplyType {
        /// Base object.
        object: ExprRef,
        /// Type parameters.
        params: Vec<ExprRef>,
    },
    /// `object..name` descendants.
    Descendants {
        /// Base object.
        object: ExprRef,
        /// Name expression.
        name: ExprRef,
    },
    /// `§§nextname/nextvalue(index,obj)` (or the local reg).
    Next {
        /// `true` = nextvalue.
        value: bool,
        /// Index expression.
        index: ExprRef,
        /// Object expression.
        obj: ExprRef,
        /// Local-reg form when present.
        local_reg: Option<ExprRef>,
    },
    /// `§§hasnext(obj,index)`.
    HasNext {
        /// Object expression.
        obj: Option<ExprRef>,
        /// Index expression.
        index: Option<ExprRef>,
    },
    /// `§§checkfilter(object)`.
    CheckFilter {
        /// Object expression.
        object: ExprRef,
    },
    /// Temp reference (`_temp_N`) / duplicate (`§§dup`).
    Temp {
        /// Temp index.
        index: i32,
        /// Wrapped value (eval/traversal).
        value: Option<ExprRef>,
        /// Duplicate-source flavour (`§§dupsrc` at index 0).
        dup_src: bool,
        /// Plain duplicate flavour.
        dup: bool,
    },
    /// AS2 variable read (name item prints bare).
    GetVariable {
        /// Variable name expression.
        name: ExprRef,
        /// Computed value feeding eval.
        computed: Option<ExprRef>,
    },
    /// Explicit parentheses (ParenthesisItem.java;
    /// produced by structuring, prints unconditionally).
    Paren(ExprRef),
    /// `§§swap()` (eval yields `null`, SwapItem.java).
    Swap,
    /// `§§pop()` / resolved pop value (PopItem.java).
    Pop(Option<ExprRef>),
    /// Increment/decrement amount (`value + 1` print form,
    /// IncrementAvm2Item/DecrementAvm2Item.java).
    IncAmt {
        /// Base value.
        value: ExprRef,
        /// `+1` when true, `-1` when false.
        increment: bool,
        /// `increment_i` integer flavour.
        integer: bool,
        /// Value return type is already `int`.
        value_is_int: bool,
    },
    /// `default` switch-case marker.
    Default,
    /// Empty-render marker (finddef, empty command as expr).
    Empty,
    /// Rendered-text escape hatch (counted).
    Opaque {
        /// Java item type name.
        name: Rc<str>,
        /// Rendered text captured at conversion.
        rendered: Rc<str>,
        /// Old item precedence (Java `getPrecedence`).
        prec: i32,
    },
}
