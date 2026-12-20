// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS3 script-level declaration payload types (FLEX-281):
//! the resolved pieces carried by the `Stmt::As3*` variants,
//! converted from the ABC structures by `decl_tokens` and
//! printed by `ir/tokens/as3.rs`.

use std::rc::Rc;

/// AS3 declaration kind for [`super::Stmt::As3Method`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum As3MethodKind {
    /// Plain function/method.
    Function,
    /// Getter.
    Getter,
    /// Setter.
    Setter,
}

/// One AS3 declaration parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct As3Param {
    /// Parameter name text.
    pub name: Rc<str>,
    /// Parameter type text.
    pub ty: Option<Rc<str>>,
    /// Default value text.
    pub default: Option<Rc<str>>,
}

/// One AS3 metadata entry (`[name(args...)]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct As3Metadata {
    /// Printed metadata name.
    pub name: Rc<str>,
    /// Rendered argument texts (`key="value"` or `"value"`).
    pub args: Vec<Rc<str>>,
}

/// Converted method body with the naming context its
/// printing needs (raw register names resolved at print
/// against `used_deobfuscations`, mirroring
/// `PrintCtx::from_local_data`).
#[derive(Debug, Clone, PartialEq)]
pub struct As3MethodBody {
    /// Converted body.
    pub body: super::Body,
    /// Raw local register names by index.
    pub reg_names: std::collections::HashMap<i32, String>,
    /// Used-deobfuscations base set for name resolution.
    pub used_deobfuscations: std::collections::HashSet<String>,
    /// Fully-qualified names adjusted for this body.
    pub fully_qualified_names: Vec<crate::graph::dotted_chain::DottedChain>,
    /// Parallel-prefetch rendered body tokens (batch path;
    /// `None` prints the IR body).
    pub rendered: Option<Rc<genco_as3::Tokens>>,
}

impl Default for As3MethodBody {
    fn default() -> Self {
        Self::empty()
    }
}

impl As3MethodBody {
    /// Empty body (no statements, no naming context).
    #[must_use]
    pub fn empty() -> Self {
        Self {
            body: super::Body::default_as3(),
            reg_names: std::collections::HashMap::new(),
            used_deobfuscations: std::collections::HashSet::new(),
            fully_qualified_names: Vec::new(),
            rendered: None,
        }
    }
}
