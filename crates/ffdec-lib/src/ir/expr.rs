// SPDX-License-Identifier: LGPL-3.0-or-later
//! Expression types of the FLEX-275 IR (see `ir/mod.rs`).

use std::rc::Rc;

use super::ExprRef;
use super::ops::{BinOp, UnOp};

pub use super::expr_types::{As2ClassMember, As2ClassMemberKind, Lit, ObjectPair, TypeExpr};

/// Expression kinds.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    /// Literal.
    Lit(Lit),
    /// Local register read.
    Local {
        reg: i32,
        computed: Option<ExprRef>,
        ty: Option<TypeExpr>,
        /// Declaration type (prints `var name:ty`).
        declared_ty: Option<TypeExpr>,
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
        display: Rc<str>,
        slot_index: i32,
        slot_name_index: i32,
        scope: Option<ExprRef>,
        /// Slot object item (traversal only).
        slot_object: Option<ExprRef>,
        ty: Option<TypeExpr>,
        /// Declaration type (prints `var name:ty`).
        declared_ty: Option<TypeExpr>,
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
        name: Option<ExprRef>,
        namespace: Option<ExprRef>,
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
        /// Legacy call receiver (traversal only).
        receiver: Option<ExprRef>,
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
        target: ExprRef,
        value: Option<ExprRef>,
        /// Compound operator text (without `=`).
        compound: Option<Rc<str>>,
        /// Declared type (set-coerce elision).
        ty: Option<TypeExpr>,
        /// Declaration type (prints `var name:ty = value`).
        declared_ty: Option<TypeExpr>,
        init_property: bool,
    },
    /// Set-local expression form.
    AssignLocal {
        reg: i32,
        value: Option<ExprRef>,
        compound_op: Option<Rc<str>>,
        /// Compound value.
        compound_value: Option<ExprRef>,
        /// Declared type.
        ty: Option<TypeExpr>,
        /// Hide-value flag (prints the name only).
        hide_value: bool,
        /// Declaration type (prints `var name:ty = value`).
        declared_ty: Option<TypeExpr>,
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
        /// Function name at capture (promote may rename).
        name: Rc<str>,
        /// Method index in the ABC.
        method_index: i32,
        /// Script index.
        script_index: i32,
        /// Class index.
        class_index: i32,
        /// Static flag.
        is_static: bool,
        /// Source path label.
        path: Rc<str>,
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
    /// Exception item (`ExceptionAVM2Item`); indices feed the final-process finally-exception checks.
    Exception {
        variable_name: i32,
        type_name: i32,
        catch_all: bool,
        display: Rc<str>,
    },
    /// `§§checkfilter(object)`.
    CheckFilter {
        /// Object expression.
        object: ExprRef,
    },
    /// Temp reference (`_temp_N`) / duplicate (`§§dup`).
    Temp {
        index: i32,
        value: Option<ExprRef>,
        dup_src: bool,
        dup: bool,
        /// Set-temporary flavour (`SetTemporaryItem` expr).
        set: bool,
        /// Declaration form (own flag or handle-pass mark).
        declaration: bool,
    },
    /// AS2 variable read (name item prints bare).
    GetVariable {
        /// Variable name expression.
        name: ExprRef,
        /// Computed value feeding eval.
        computed: Option<ExprRef>,
    },
    /// Explicit parentheses (ParenthesisItem.java; produced by structuring, prints unconditionally).
    Paren(ExprRef),
    /// `§§swap()` (eval yields `null`, SwapItem.java).
    Swap,
    /// `§§pop()`/resolved (PopItem.java; `order` = retained creation order).
    Pop(Option<ExprRef>, i64),
    /// Increment/decrement amount (`value + 1` print form, IncrementAvm2Item/DecrementAvm2Item.java).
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
    /// AS2 register store / definition (Java `StoreRegisterActionItem`).
    As2Store {
        /// Register name (already identifier-printed).
        name: Rc<str>,
        /// `var ` prefix.
        define: bool,
        /// Temporary form prints the value only.
        temporary: bool,
        /// Value hidden (undefined direct literal).
        hide_value: bool,
        /// Assigned value (or temporary value).
        value: Option<ExprRef>,
        /// Compound operator text.
        compound: Option<Rc<str>>,
        /// Compound right side.
        compound_value: Option<ExprRef>,
    },
    /// AS2 `var Name [= value]` (Java `DefineLocalActionItem`).
    As2VarDecl {
        /// Name expression (raw identifier or expression).
        name: ExprRef,
        /// Optional initializer.
        value: Option<ExprRef>,
    },
    /// AS2 function definition (Java `FunctionActionItem`).
    As2Function {
        /// Printed function name (`None` anonymous).
        name: Option<Rc<str>>,
        /// Getter form.
        getter: bool,
        /// Setter form.
        setter: bool,
        /// Parameter names.
        params: Vec<Rc<str>>,
        /// Body statements.
        body: Vec<super::Stmt>,
    },
    /// AS2 class definition (Java `ClassActionItem`).
    As2Class {
        /// Class name expression.
        name: ExprRef,
        /// Extends clause.
        extends: Option<ExprRef>,
        /// Implements list.
        implements: Vec<ExprRef>,
        /// Members in print order.
        members: Vec<As2ClassMember>,
        /// Uninitialized var lines.
        uninitialized: Vec<Rc<str>>,
    },
    /// AS2 interface definition (Java `InterfaceActionItem`).
    As2Interface {
        /// Interface name expression.
        name: ExprRef,
        /// Super-interface list.
        supers: Vec<ExprRef>,
    },
    /// AS2 strict mode marker (Java `StrictModeActionItem`).
    As2StrictMode {
        /// Mode flag.
        mode: i32,
    },
}
