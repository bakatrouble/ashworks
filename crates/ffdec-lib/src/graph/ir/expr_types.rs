// SPDX-License-Identifier: LGPL-3.0-or-later
//! Literal, type and AS2-member types used by the expression IR.

use std::rc::Rc;

use super::ExprRef;

/// Literal values, pre-parsed at conversion (Java items
/// re-parsed numbers on every `getResult`).
#[derive(Debug, Clone, PartialEq)]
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
    /// The unbounded (`*`) type.
    #[must_use]
    pub fn unbounded() -> Self {
        Self::new("*")
    }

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
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPair {
    /// Name expression.
    pub name: ExprRef,
    /// Parenthesize the name (Java `NameValuePair` rule).
    pub name_paren: bool,
    /// Value expression.
    pub value: ExprRef,
}

/// One AS2 class member (function or var line).
#[derive(Debug, Clone, PartialEq)]
pub struct As2ClassMember {
    /// `static` prefix.
    pub static_: bool,
    /// Member kind.
    pub kind: As2ClassMemberKind,
}

/// AS2 class member kind.
#[derive(Debug, Clone, PartialEq)]
pub enum As2ClassMemberKind {
    /// Function definition (printed via `As2Function` expr).
    Function(ExprRef),
    /// Bare `var <name>;` trait line.
    Var(Rc<str>),
}
