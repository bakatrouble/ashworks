//! Forward-reference census: which non-main classes the reference joint
//! compile leaves as placeholder package slots (script slot 0 with a
//! runtime self-lookup) instead of normally defined classes.

use asc_frontend::ast::Program;

use crate::CompilationUnit;

/// Fill the parse-1/generate-time reference census for a lowering unit.
///
/// The driver reads `referenced_names` to mark other units' classes as
/// placeholders before their `generate` runs. `referenced_names` is
/// identifier-like only — metadata strings never appear — so a custom
/// `preloader="pkg.Class"` root attribute (harvested into
/// `unit.context["mxml.preloader"]` by the mxml adapter) is added here by
/// short name: the reference treats that class as a forward reference too.
pub fn record_generate_census(unit: &mut CompilationUnit, program: &Program) {
    unit.defined_classes = abc::emitter::refs::defined_classes(program);
    unit.referenced_names = abc::emitter::refs::referenced_names(program);
    unit.implements_interfaces = crate::implements::implements_interfaces(program);
    if let Some(preloader) = unit.context.get("mxml.preloader")
        && let Some(short) = preloader.rsplit(['.', ':']).next()
    {
        unit.referenced_names.insert(short.to_string());
    }
    unit.class_census = abc::emitter::class_census(program);
}

/// Forward-reference placeholder holders for `units[idx]`: defined
/// classes that some other unit reaches before their definition. The
/// driver fills `CompilationUnit::placeholders` from this at generate
/// time; the emitter then publishes those classes in slot 0 with a
/// runtime self-lookup instead of an allocated slot.
///
/// A reference is either an identifier-like name
/// (`CompilationUnit::referenced_names`, which excludes metadata) or an
/// `[Embed]` asset registration. Text/XML embed assets are excluded:
/// the reference defines that generated class normally (allocated
/// slot, scope-0 publish) even though its owner registers the asset —
/// unlike image/byte assets, which stay placeholders. CSS-generated
/// embed assets (`_class_embed_css_*`) keep the placeholder path.
#[must_use]
pub fn placeholder_holders(units: &[CompilationUnit], idx: usize) -> Vec<String> {
    let defined: Vec<(String, String)> = if units[idx].defined_classes.is_empty() {
        units[idx]
            .definitions
            .iter()
            .filter(|def| !def.contains(':'))
            .map(|def| match def.rfind('.') {
                Some(dot) => (def[..dot].to_string(), def[dot + 1..].to_string()),
                None => (String::new(), def.clone()),
            })
            .collect()
    } else {
        units[idx].defined_classes.clone()
    };
    let mut holders = Vec::new();
    for (pkg, short) in &defined {
        let seen = units.iter().enumerate().any(|(j, other)| {
            j != idx
                && (other.referenced_names.contains(short)
                    || other.embeds.iter().any(|e| {
                        e.class_name.rsplit(['.', ':']).next() == Some(short.as_str())
                            // `text/xml` assets are generated as normal
                            // classes in the reference joint compile.
                            && !e.args
                                .iter()
                                .any(|(k, v)| k == "mimeType" && v == "text/xml")
                    }))
        });
        if seen {
            holders.push(if pkg.is_empty() {
                short.clone()
            } else {
                format!("{pkg}.{short}")
            });
        }
    }
    holders
}
