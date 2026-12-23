// SPDX-License-Identifier: LGPL-3.0-or-later
//! Precedence constants of `GraphTargetItem` (split of
//! `GraphTargetItem.java` at the constants seam; the
//! public paths under `graph_target_item` are unchanged
//! via re-export).

/// Primary precedence (Java `PRECEDENCE_PRIMARY`).
pub const PRECEDENCE_PRIMARY: i32 = 0;
/// Postfix precedence (Java `PRECEDENCE_POSTFIX`).
pub const PRECEDENCE_POSTFIX: i32 = 1;
/// Unary precedence (Java `PRECEDENCE_UNARY`).
pub const PRECEDENCE_UNARY: i32 = 2;
/// Multiplicative precedence (Java `PRECEDENCE_MULTIPLICATIVE`).
pub const PRECEDENCE_MULTIPLICATIVE: i32 = 3;
/// Additive precedence (Java `PRECEDENCE_ADDITIVE`).
pub const PRECEDENCE_ADDITIVE: i32 = 4;
/// Bitwise shift precedence (Java `PRECEDENCE_BITWISESHIFT`).
pub const PRECEDENCE_BITWISESHIFT: i32 = 5;
/// Relational precedence (Java `PRECEDENCE_RELATIONAL`).
pub const PRECEDENCE_RELATIONAL: i32 = 6;
/// Equality precedence (Java `PRECEDENCE_EQUALITY`).
pub const PRECEDENCE_EQUALITY: i32 = 7;
/// Bitwise AND precedence (Java `PRECEDENCE_BITWISEAND`).
pub const PRECEDENCE_BITWISEAND: i32 = 8;
/// Bitwise XOR precedence (Java `PRECEDENCE_BITWISEXOR`).
pub const PRECEDENCE_BITWISEXOR: i32 = 9;
/// Bitwise OR precedence (Java `PRECEDENCE_BITWISEOR`).
pub const PRECEDENCE_BITWISEOR: i32 = 10;
/// Logical AND precedence (Java `PRECEDENCE_LOGICALAND`).
pub const PRECEDENCE_LOGICALAND: i32 = 11;
/// Logical OR precedence (Java `PRECEDENCE_LOGICALOR`).
pub const PRECEDENCE_LOGICALOR: i32 = 12;
/// Null-coalesce precedence (Java `PRECEDENCE_NULLCOALESCE`).
pub const PRECEDENCE_NULLCOALESCE: i32 = 13;
/// Conditional precedence (Java `PRECEDENCE_CONDITIONAL`).
pub const PRECEDENCE_CONDITIONAL: i32 = 14;
/// Assignment precedence (Java `PRECEDENCE_ASSIGNMENT`).
pub const PRECEDENCE_ASSIGNMENT: i32 = 15;
/// Comma precedence (Java `PRECEDENCE_COMMA`).
pub const PRECEDENCE_COMMA: i32 = 16;
/// No precedence (Java `NOPRECEDENCE`).
pub const NOPRECEDENCE: i32 = 17;
