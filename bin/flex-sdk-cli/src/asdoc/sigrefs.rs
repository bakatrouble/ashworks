//! Signature and declaration type references: named-function
//! signatures, parameter defaults, literal signatures and the
//! declaration-position type walker (`type_refs`), split out of
//! `surface` for file size. Builtin name tables live here.

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{FunctionDef, FunctionSig, Param, TypeRef};

use crate::asdoc::resolve::candidates_for;
use crate::asdoc::surface::{ClassInfo, NewCtx, RefKind, RefStage, Surface, SurfaceRef};

/// Top-level playerglobal/builtins bound in the global scope
/// (`asc-frontend` `semantics::util::BUILTINS`, the type subset).
/// Qualified names are never builtins.
pub(crate) const BUILTINS: &[&str] = &[
    "Array",
    "Boolean",
    "Class",
    "Date",
    "Error",
    "ArgumentError",
    "DefinitionError",
    "EvalError",
    "RangeError",
    "ReferenceError",
    "SecurityError",
    "SyntaxError",
    "TypeError",
    "URIError",
    "VerifyError",
    "Function",
    "int",
    "uint",
    "Number",
    "Object",
    "RegExp",
    "String",
    "Vector",
    "XML",
    "XMLList",
    "Namespace",
    "QName",
    "Math",
];

/// Global value bindings (`trace`, ECMA conversion functions, the
/// constant globals) bound in the Flex compiler context. Shell
/// globals (`print`, `TEST`) are deliberately absent — probed:
/// `print(…)` is a compile error under `asdoc`.
pub(crate) const VALUE_BUILTINS: &[&str] = &[
    "trace",
    "undefined",
    "NaN",
    "Infinity",
    "parseInt",
    "parseFloat",
    "isNaN",
    "isFinite",
    "decodeURI",
    "encodeURI",
    "decodeURIComponent",
    "encodeURIComponent",
    "escape",
    "unescape",
];

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/class) threaded explicitly"
)]
pub(crate) fn sig_refs(
    src: &str,
    pkg: &str,
    imports: &[String],
    sig: &FunctionSig,
    class: Option<&ClassInfo>,
    name: &str,
    is_constructor: bool,
    surface: &mut Surface,
) {
    crate::asdoc::lint::sig_warnings(surface, sig, name, is_constructor);
    for param in &sig.params {
        param_refs(src, pkg, imports, sig, param, class, surface);
    }
    if let Some(ret) = &sig.return_type {
        type_refs(
            src,
            pkg,
            imports,
            ret,
            RefStage::Signature,
            RefKind::Type,
            surface,
        );
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/class) threaded explicitly"
)]
fn param_refs(
    src: &str,
    pkg: &str,
    imports: &[String],
    sig: &FunctionSig,
    param: &Param,
    class: Option<&ClassInfo>,
    surface: &mut Surface,
) {
    if let Some(ty) = &param.ty {
        type_refs(
            src,
            pkg,
            imports,
            ty,
            RefStage::Signature,
            RefKind::Type,
            surface,
        );
    }
    if let Some(default) = &param.default {
        let locals: HashSet<String> = sig.params.iter().map(|p| p.name.to_string()).collect();
        let local_types: HashMap<String, String> = sig
            .params
            .iter()
            .filter_map(|p| p.ty.as_ref().map(|ty| (p.name.to_string(), ty.qualified())))
            .collect();
        let scope = crate::asdoc::news::ExprScope {
            locals: &locals,
            local_types: &local_types,
            class,
            suppress_values: false,
            rest_collided: None,
        };
        crate::asdoc::paramdefault::collect_param_default(
            src,
            pkg,
            imports,
            default,
            NewCtx::ParamDefault {
                start: default.span.offset,
                stage: RefStage::Field,
            },
            &scope,
            surface,
            param.ty.as_ref(),
        );
    }
}

/// [`literal_sig_refs`] for a function literal/declaration:
/// unnamed literals warn as `anonymous` (`NoTypeDecl`).
pub(crate) fn literal_sig_refs_fun(
    src: &str,
    pkg: &str,
    imports: &[String],
    fun: &FunctionDef,
    surface: &mut Surface,
) {
    let name = fun.name.as_deref().unwrap_or("anonymous");
    literal_sig_refs(src, pkg, imports, &fun.sig, name, surface);
}

/// Signature references of a function literal or nested function
/// declaration: stage `LiteralSig`, parameter types once, the
/// result type twice (probed duplicate).
pub(crate) fn literal_sig_refs(
    src: &str,
    pkg: &str,
    imports: &[String],
    sig: &FunctionSig,
    name: &str,
    surface: &mut Surface,
) {
    crate::asdoc::lint::sig_warnings(surface, sig, name, false);
    for param in &sig.params {
        if let Some(ty) = &param.ty {
            type_refs(
                src,
                pkg,
                imports,
                ty,
                RefStage::LiteralSig,
                RefKind::Type,
                surface,
            );
        }
    }
    if let Some(ret) = &sig.return_type {
        let before = surface.refs.len();
        type_refs(
            src,
            pkg,
            imports,
            ret,
            RefStage::LiteralSig,
            RefKind::Type,
            surface,
        );
        let duplicated: Vec<SurfaceRef> = surface.refs[before..].to_vec();
        surface.refs.extend(duplicated);
    }
}

pub(crate) fn push_definition(
    surface: &mut Surface,
    pkg: &str,
    name: &str,
    attrs: &asc_frontend::ast::Attrs,
) {
    if attrs.has_modifier(asc_frontend::ast::Modifiers::PRIVATE) {
        return;
    }
    let qualified = if pkg.is_empty() {
        name.to_string()
    } else {
        format!("{pkg}:{name}")
    };
    if !surface.definitions.contains(&qualified) {
        surface.definitions.push(qualified);
    }
}

pub(crate) fn type_refs(
    src: &str,
    pkg: &str,
    imports: &[String],
    ty: &TypeRef,
    stage: RefStage,
    kind: RefKind,
    surface: &mut Surface,
) {
    type_refs_at(src, pkg, imports, ty, stage, kind, None, surface);
}

/// `anchor` is the outermost type's leaf offset: generic argument
/// errors report at the outer type's position (probed:
/// `Vector.<MissingElem>` anchors at `Vector`).
#[allow(
    clippy::too_many_arguments,
    reason = "anchor-threaded recursive type walk keeps the shared context explicit"
)]
fn type_refs_at(
    src: &str,
    pkg: &str,
    imports: &[String],
    ty: &TypeRef,
    stage: RefStage,
    kind: RefKind,
    anchor: Option<usize>,
    surface: &mut Surface,
) {
    let _ = src;
    let base_owned = ty.head();
    let base = &base_owned;
    let (leaf, leaf_off) = leaf_of(base);
    let anchor = anchor.unwrap_or_else(|| ty.span.offset + leaf_off);
    let unqualified = !base.contains('.') && !base.contains(':');
    if base != "*" && base != "void" && !(unqualified && BUILTINS.contains(&base.as_str())) {
        let body = match kind {
            RefKind::BaseClass => format!("The definition of base class {leaf} was not found."),
            RefKind::Interface => format!("Interface {leaf} was not found."),
            RefKind::Type => {
                format!("Type was not found or was not a compile-time constant: {leaf}.")
            }
        };
        surface.refs.push(SurfaceRef::new(
            stage,
            candidates_for(pkg, imports, base),
            vec![(anchor, body)],
        ));
    }
    for arg in ty.args() {
        type_refs_at(
            src,
            pkg,
            imports,
            arg,
            stage,
            RefKind::Type,
            Some(anchor),
            surface,
        );
    }
}

/// `(leaf name, byte offset of the leaf within `base`)`.
pub(crate) fn leaf_of(base: &str) -> (&str, usize) {
    let mut cut = 0;
    if let Some(pos) = base.rfind('.') {
        cut = pos + 1;
    }
    if let Some(pos) = base.rfind("::") {
        cut = cut.max(pos + 2);
    }
    (&base[cut..], cut)
}
