// SPDX-License-Identifier: LGPL-3.0-or-later
//! Statement types of the IR (see `ir/mod.rs`).

use std::rc::Rc;

use ash_abc_core::structured::Trait;

use crate::graph::graph_part::GraphPartRef;

use super::as3_decl::{As3Metadata, As3MethodKind, As3Param, ConvertedAs3Method};
use super::{Catch, ExprRef, SwitchCase, TypeExpr};
use crate::graph::dotted_chain::DottedChain;

/// Statement kinds.
#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    /// Expression statement (always `;`-terminated).
    Expr(ExprRef),
    /// Local assignment statement.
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
        /// Hide-value flag.
        hide_value: bool,
        /// Declaration form (`var name:ty = value`; set by
        /// the inject-declarations port).
        declared: bool,
    },
    /// Property/slot/super assignment statement.
    Assign {
        /// Target expression.
        target: ExprRef,
        /// Assigned value.
        value: Option<ExprRef>,
        /// Compound operator text.
        compound: Option<Rc<str>>,
        /// Declared type.
        ty: Option<TypeExpr>,
        /// Declaration form (`var name:ty = value`; set by
        /// the inject-declarations port).
        declared: bool,
    },
    /// Temp declaration `var _temp_N… = value`.
    TempDecl {
        /// Temp index (Java `SetTemporaryItem.tempIndex`).
        index: i32,
        /// Header text (`var _temp_N:* = ` AS3).
        header: Rc<str>,
        /// Assigned value.
        value: ExprRef,
    },
    /// Temp assignment `_temp_N = value`.
    TempAssign {
        /// Temp index.
        index: i32,
        /// Assigned value.
        value: Option<ExprRef>,
    },
    /// If statement (branches shape-normalized at conversion).
    If {
        /// Condition.
        cond: ExprRef,
        /// Then branch.
        then_: Vec<Stmt>,
        /// Else branch.
        els: Vec<Stmt>,
        /// Decision part (Java `IfItem.decisionPart`).
        decision_part: Option<GraphPartRef>,
        /// On-true part (Java `IfItem.onTruePart`).
        on_true_part: Option<GraphPartRef>,
        /// On-false part (Java `IfItem.onFalsePart`).
        on_false_part: Option<GraphPartRef>,
    },
    /// While loop; `label` pre-assigned (naming pass).
    While {
        /// Condition items (comma sequence).
        cond: Vec<ExprRef>,
        /// Loop body.
        body: Vec<Stmt>,
        /// Pre-assigned loop label (`loop<id>`).
        label: Option<i64>,
        /// Source line (Java `getLine()`; 0 when absent).
        line: i32,
        /// Retained loop id (Java `Loop.id`).
        loop_id: i64,
    },
    /// `while (true)` universal loop from CFG structuring
    /// (`UniversalLoopItem`); kept distinct from `While`
    /// because its legacy `visitNoBlock` descends into the
    /// body (no override, unlike `WhileItem`).
    UniversalLoop {
        /// Condition items (usually the literal `true`).
        cond: Vec<ExprRef>,
        /// Loop body.
        body: Vec<Stmt>,
        /// Pre-assigned loop label (`loop<id>`).
        label: Option<i64>,
        /// Retained loop id (Java `Loop.id`; identity for
        /// break-target checks in tail structuring).
        loop_id: i64,
        /// Source line (Java `getLine()`; 0 when absent).
        line: i32,
    },
    /// Do-while loop.
    DoWhile {
        /// Loop body.
        body: Vec<Stmt>,
        /// Condition items.
        cond: Vec<ExprRef>,
        /// Pre-assigned loop label.
        label: Option<i64>,
        /// Source line (Java `getLine()`; 0 when absent).
        line: i32,
        /// Retained loop id (Java `Loop.id`).
        loop_id: i64,
    },
    /// For loop.
    For {
        /// Init items.
        init: Vec<ExprRef>,
        /// Condition.
        cond: ExprRef,
        /// Step items.
        step: Vec<ExprRef>,
        /// Loop body.
        body: Vec<Stmt>,
        /// Pre-assigned loop label.
        label: Option<i64>,
        /// Source line (Java `getLine()`; 0 when absent).
        line: i32,
        /// Retained loop id (Java `Loop.id`).
        loop_id: i64,
    },
    /// For-increment loop (`for (expr)`, expr is `in`).
    ForIn {
        /// `for each` when true.
        each: bool,
        /// The `in` expression.
        expr: ExprRef,
        /// Loop body.
        body: Vec<Stmt>,
        /// Pre-assigned loop label.
        label: Option<i64>,
        /// Retained loop id (Java `Loop.id`).
        loop_id: i64,
    },
    /// Switch statement.
    Switch {
        /// Scrutinee.
        scrutinee: ExprRef,
        /// Cases in print order.
        cases: Vec<SwitchCase>,
        /// Pre-assigned loop label.
        label: Option<i64>,
        /// Retained loop id (Java `Loop.id`).
        loop_id: i64,
        /// Additional-default value index into the flattened
        /// case values (Java `additionalDefaultPosition`;
        /// -1 when absent). Consumed by the switch-merge
        /// final-process segment; ignored by tokens.
        additional_default_position: i32,
        /// Additional default values (Java
        /// `additionalDefaultValues`), retained for the
        /// switch-merge segment.
        additional_default_values: Vec<ExprRef>,
    },
    /// Try/catch/finally.
    Try {
        /// Try body.
        body: Vec<Stmt>,
        /// Catch clauses.
        catches: Vec<Catch>,
        /// Finally body.
        finally: Option<Vec<Stmt>>,
    },
    /// With statement.
    With {
        /// Scope expression.
        target: ExprRef,
        /// Blocked items.
        body: Vec<Stmt>,
    },
    /// `return [value]`.
    Return(Option<ExprRef>),
    /// `throw value`.
    Throw(ExprRef),
    /// `break [loopN]` or script-end `return`.
    Break {
        /// Pre-assigned label (naming pass).
        label: Option<i64>,
        /// Script-end return form.
        script_end_return: bool,
        /// Retained target loop id (Java `BreakItem.loopId`).
        loop_id: i64,
    },
    /// `continue [loopN]`.
    Continue {
        /// Pre-assigned label.
        label: Option<i64>,
        /// Retained target loop id (Java `ContinueItem.loopId`).
        loop_id: i64,
    },
    /// `name:` label line.
    Label(Rc<str>),
    /// Bare block.
    Block(Vec<Stmt>),
    /// Empty statement.
    Empty,
    /// Trailing `//comment` line (command comments).
    Comment(Rc<str>),
    /// Captured statement text; bool = old `needsSemicolon`.
    Text(Rc<str>, bool),
    /// Script-end marker (`ScriptEndItem.java`; prints its
    /// rendered text, `return;`). Kept distinct from `Text` so
    /// unconditional-transfer checks see the exit item.
    ScriptEnd(Rc<str>),
    /// Captured declaration statement (`DeclarationAvm2Item`
    /// rendered text) with the temp indices read/defined in
    /// its assignment subtree (retained for the final-pass
    /// walks; the subtree itself is not modelled).
    CapturedDecl {
        /// Rendered declaration text.
        text: Rc<str>,
        /// Old `needsSemicolon` flag.
        semi: bool,
        /// Temp indices read in the subtree.
        reads: Rc<[i32]>,
        /// Set-temporary indices defined in the subtree.
        defs: Rc<[i32]>,
    },
    /// `goto` with an inlined target body.
    Goto {
        /// Label name.
        label: Option<Rc<str>>,
        /// Target commands.
        body: Option<Vec<Stmt>>,
    },
    /// `§§push(value)` / push-as-comment.
    Push {
        /// Pushed value.
        value: Option<ExprRef>,
        /// Comment form.
        as_comment: bool,
    },
    /// Pop statement (resolved value or `§§pop()`;
    /// `order` = retained legacy creation order).
    Pop(Option<ExprRef>, i64),
    /// AS3 `import` directive (script-pack form).
    As3Import(Rc<str>),
    /// AS3 `use namespace` directive (script-pack form).
    As3UseNamespace(Rc<str>),
    /// AS3 `use` pragma directive (script-pack form).
    As3UsePragma(Rc<str>),
    /// AS3 `include` directive (script-pack form).
    As3Include(Rc<str>),
    /// AS3 script package with import directives (script-pack
    /// form; distinct from the finish-pass `Package`).
    As3Package {
        /// Package name text.
        name: Rc<str>,
        /// Import directive names.
        imports: Vec<Rc<str>>,
        /// `use namespace` names.
        use_names: Vec<Rc<str>>,
        /// `use` pragma text.
        pragma: Option<Rc<str>>,
        /// Grouped declarations.
        body: Vec<Stmt>,
    },
    /// AS3 class declaration (script-pack form).
    As3Class {
        /// Header modifiers text.
        modifiers: Rc<str>,
        /// Class name text.
        name: Rc<str>,
        /// Superclass name text.
        extends: Option<Rc<str>>,
        /// Implemented interface names.
        interfaces: Vec<Rc<str>>,
        /// Member statements (traits, inline bodies, ctor).
        members: Vec<Stmt>,
        /// Metadata entries wrapping the declaration.
        metadata: Vec<As3Metadata>,
        /// Raw lines printed before the declaration.
        prefix_lines: Vec<Rc<str>>,
    },
    /// AS3 interface declaration (script-pack form).
    As3Interface {
        /// Header modifiers text.
        modifiers: Rc<str>,
        /// Interface name text.
        name: Rc<str>,
        /// Extended interface names.
        supers: Vec<Rc<str>>,
        /// Member statements.
        members: Vec<Stmt>,
        /// Metadata entries wrapping the declaration.
        metadata: Vec<As3Metadata>,
        /// Raw lines printed before the declaration.
        prefix_lines: Vec<Rc<str>>,
    },
    /// AS3 method/getter/setter/function declaration
    /// (script-pack form).
    As3Method {
        /// Modifiers text.
        modifiers: Rc<str>,
        /// Method name text (no `get `/`set ` prefix).
        name: Rc<str>,
        /// Declaration kind.
        kind: As3MethodKind,
        /// Parameters.
        parameters: Vec<As3Param>,
        /// Return type text.
        return_type: Option<Rc<str>>,
        /// Body (`None` prints the signature-only form).
        body: Option<Box<ConvertedAs3Method>>,
        /// Metadata entries wrapping the declaration.
        metadata: Vec<As3Metadata>,
    },
    /// Inline converted body spliced among declarations
    /// (class/script initializer bodies).
    As3InlineBody(Box<ConvertedAs3Method>),
    /// Trait slot/const declaration (finish-pass form of
    /// legacy `TraitSlotConstAvm2Item`; prints through the
    /// slot/const token builder from the IR value).
    TraitSlotConst {
        /// Trait declaration.
        trait_: Trait,
        /// Assigned initializer value.
        value: Option<ExprRef>,
        /// Static flag.
        is_static: bool,
        /// Script index.
        script_index: i32,
        /// Class index.
        class_index: i32,
        /// Initializer type.
        initializer: i32,
        /// Method index.
        method_index: i32,
        /// Trait index within its trait list.
        trait_index: i32,
        /// Fully-qualified-names snapshot for declaration
        /// printing (script-pack conversion; `None` falls
        /// back to the print context).
        fqn_snapshot: Option<Rc<Vec<DottedChain>>>,
    },
    /// Package grouping block (script finish pass form of
    /// legacy `PackageAvm2Item`).
    Package {
        /// Package name text.
        name: Rc<str>,
        /// Grouped declarations.
        body: Vec<Stmt>,
    },
    /// AS2 `for(var x in obj)` loop.
    As2ForIn {
        /// `var ` prefix (define register).
        define: bool,
        /// Loop variable expression (`None` when no set-type
        /// object printed).
        variable: Option<ExprRef>,
        /// Enumerated object.
        obj: ExprRef,
        /// Loop body.
        body: Vec<Stmt>,
        /// Pre-assigned loop label.
        label: Option<i64>,
    },
    /// AS2 `ifFrameLoaded(frame){...}`.
    As2IfFrameLoaded {
        /// Frame operand.
        frame: ExprRef,
        /// Body statements.
        body: Vec<Stmt>,
        /// Wait-action store size (`ActionWaitForFrame`
        /// `getStoreSize()`; frame-loaded triple check).
        store_size: Option<i32>,
    },
    /// AS2 `tellTarget(target){...}`.
    As2TellTarget {
        /// Target operand.
        target: ExprRef,
        /// Body statements.
        body: Vec<Stmt>,
    },
}
