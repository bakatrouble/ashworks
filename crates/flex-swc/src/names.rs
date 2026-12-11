//! Qualified-name helpers — port of `flex2.compiler.util.NameFormatter`
//! (`toDot`/`toColon`/`retrievePackageName`) plus the `QName` split used by
//! `CompilerSwcContext.def2script` (`new QName("ns:local")`).

/// Convert `p.q:C` to `p.q.C`. Idempotent (no `:` → unchanged).
/// Mirrors `NameFormatter.toDot(String)`.
#[must_use]
pub fn to_dot(n: &str) -> String {
    n.replace(':', ".")
}

/// Convert `p.q.C` to `p.q:C` (last `.` becomes `:`). Idempotent when the
/// last segment already holds a `:`.
///
/// Mirrors `NameFormatter.toColon(String)` minus the `__AS3__.vec.Vector`
/// special-case (no vectorized defs occur in any real catalog: the 142-SWC
/// corpus plus the full binary frameworks tree contain zero `__AS3__` defs).
#[must_use]
pub fn to_colon(n: &str) -> String {
    if let Some(i) = n.rfind(':') {
        // Already colon-form if the colon sits after the last dot.
        if n.rfind('.').is_none_or(|d| d < i) {
            return n.to_string();
        }
    }
    match n.rfind('.') {
        Some(i) if i > 0 => format!("{}:{}", &n[..i], &n[i + 1..]),
        _ => n.to_string(),
    }
}

/// Package part of a qualified name (`mx.controls` for
/// `mx.controls:Button`). Mirrors `NameFormatter.retrievePackageName`.
#[must_use]
pub fn package_of(def: &str) -> &str {
    let dotted = to_dot(def);
    match dotted.rfind('.') {
        Some(i) => {
            // Map back into `def`: colon-form and dot-form differ only at
            // the last separator, which always lies after the package.
            let cut = i.min(def.len());
            // `to_dot` never changes length, so indices carry over.
            &def[..cut]
        }
        None => "",
    }
}

/// Split a definition id into `(namespace, localPart)` like `new QName(def)`
/// does: `mx.controls:Button` → `("mx.controls", "Button")`; a bare
/// dot-form `mx.controls.Button` splits on the last `.`; a top-level name
/// has an empty namespace.
#[must_use]
pub fn split_qname(def: &str) -> (&str, &str) {
    if let Some(i) = def.rfind(':') {
        (&def[..i], &def[i + 1..])
    } else if let Some(i) = def.rfind('.') {
        (&def[..i], &def[i + 1..])
    } else {
        ("", def)
    }
}

/// Normalize a definition id for map lookup: `SwcLibrary.getSymbol` rewrites
/// `:` to `.`, so `mx.controls:Button` and `mx.controls.Button` are the
/// same key.
#[must_use]
pub fn normalize_def(def: &str) -> String {
    to_dot(def)
}
