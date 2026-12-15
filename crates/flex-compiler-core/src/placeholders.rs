//! Forward-reference census: which classes the reference joint compile
//! leaves as placeholder package slots (script slot `0`, runtime
//! self-lookup via `findpropstrict`) instead of normally defined classes
//! (allocated slot, `getscopeobject 0`).
//!
//! The Java decision is in `CodeGenerator.evaluate(SetExpressionNode)`
//! (`modules/asc/src/java/macromedia/asc/semantics/CodeGenerator.java:1321-1336`):
//!
//! ```java
//! int varIndex = slot.getVarIndex();
//! if (slot.declaredBy != cx.scope(0)) { varIndex = -1; }
//! if (slot.getMethodID() >= 0 || varIndex < 0)  // placeholder
//!     FindProperty(node.ref.name, ...);
//! else if (is_const)                            // global-scope definition
//!     GetBaseObject(0);
//! ```
//!
//! The load counterpart is `CodeGenerator.evaluate(MemberExpressionNode)`
//! (`CodeGenerator.java:1855-1871`): `varIndex >= 0` -> `LoadGlobal(varIndex)`,
//! else `FindProperty` + `GetProperty`. The multiname side is
//! `ActionBlockEmitter.FindProperty`
//! (`modules/asc/src/java/macromedia/asc/embedding/avmplus/ActionBlockEmitter.java:3725-3750`):
//! one qualified namespace -> `QName`, otherwise a namespace set +
//! `Multiname`, then `findpropstrict`/`findproperty` by strictness.
//!
//! A class whose definition ASC registers in the global scope during
//! parse1 (`slot.declaredBy == cx.scope(0)`) therefore keeps its allocated
//! slot and publishes through `getscopeobject 0`. The MXML and FXG
//! compilers emit a dependency's generated ActionScript while the
//! referencing document is still in parse/analyze, so those classes are
//! already in scope 0 when the generated body is emitted.
//!
//! A class reaches the reference before its definition is in scope 0 —
//! `varIndex < 0`, placeholder — when its source is staged *after* the
//! referencing unit: plain `.as` dependencies, the `preloader=` root
//! attribute, and late `[Embed]` asset registrations. `text/xml`
//! embeds are the exception: the reference defines those normally.
//! The `runtimeDPIProvider=` attribute is not late-staged: the
//! reference publishes that class normally (allocated slot,
//! `getscopeobject 0`) — `DocumentBuilder` only validates its name
//! (`DocumentBuilder.java:1147-1156`) and `PreLink` imports it into
//! the generated loader like any other dependency
//! (`PreLink.java:2074-2078`), unlike `preloader=`, which the
//! document records for the loader round (`DocumentBuilder.java:1132-1143`).

use asc_frontend::ast::Program;

use crate::CompilationUnit;

/// Fill the parse-1/generate-time census for a lowering unit. The program
/// walk records defined classes and identifier-like references; metadata
/// strings never appear there. Config-only root attributes are read from
/// `unit.context` directly by [`placeholder_holders`], so they no longer
/// need to be folded into `referenced_names`.
pub fn record_generate_census(unit: &mut CompilationUnit, program: &Program) {
    unit.defined_classes = abc::emitter::refs::defined_classes(program);
    unit.referenced_names = abc::emitter::refs::referenced_names(program);
    unit.implements_interfaces = crate::implements::implements_interfaces(program);
    unit.class_census = abc::emitter::class_census(program);
}

/// Config root attributes whose classes the reference stages in the same
/// PreLink round as the generated loader/SystemManager unit (i.e. after
/// that unit already references them). ASC then resolves them as forward
/// references: `slot.declaredBy != cx.scope(0)`, `varIndex < 0`
/// (`CodeGenerator.java:1322-1325`), taking the `FindProperty` path at
/// `CodeGenerator.java:1328-1336`. Only `preloader=` qualifies: the
/// `runtimeDPIProvider=` class publishes normally in the reference
/// (allocated slot), so it must not be treated as a forward reference.
fn late_staged_reference(other: &CompilationUnit, short: &str) -> bool {
    ["mxml.preloader"].iter().any(|key| {
        other
            .context
            .get(key)
            .and_then(|value| value.rsplit(['.', ':']).next())
            == Some(short)
    })
}

/// True when the class is produced by the MXML or FXG compiler's own
/// generated-AS3 phase. Those compilers emit the dependency's ActionScript
/// while the referencing document is still in parse/analyze, so ASC has
/// the class registered in the global scope (`slot.declaredBy ==
/// cx.scope(0)`, `CodeGenerator.java:1322-1325`) before any generated body
/// is emitted: an allocated slot and `getscopeobject 0`
/// (`CodeGenerator.java:1334-1335`), never a self-`Multiname` lookup.
///
/// Plain `.as` sources are staged as ordinary dependencies and compiled
/// after the main source, so a program reference to them keeps Java's
/// `varIndex < 0` placeholder path. That includes plain `.as`
/// referrers: same-dir probes show the reference publishing the
/// defined class in placeholder form for root `.as` → `.as`,
/// root `.as` → `.as` → `.as`, and root `.mxml` → `.as` → `.as`
/// chains alike (defined-class ABC +5 bytes vs its standalone
/// compile in each case).
///
/// A named-renderer companion unit (`{Class}-generated.as`, compiled
/// from the host's generated AS instead of its own `.mxml` unit) is
/// the same case: in Java it is a real MXML unit staged at
/// `resolveInheritance` (`CompilerAPI.java:278`), so the driver flags
/// it `mxml.extra_early` before generate. Inline `<fx:Component>`
/// companions are *not* early: `InterfaceCompiler` adds them as
/// generated sources of the host (`InterfaceCompiler.java:1473`),
/// and their `outerDocument` host reference forward-registers the
/// host instead (see `renderer_units::record`).
fn early_generated_class(unit: &CompilationUnit) -> bool {
    unit.context.get("fxg.class").is_some()
        || unit.context.get("mxml.class").is_some()
        || unit.context.get("mxml.extra_early").is_some()
}

/// Placeholder holders for `units[idx]`: defined classes that some other
/// unit reaches before their definition is in the global scope. The driver
/// fills `CompilationUnit::placeholders` from this at generate time; the
/// emitter then publishes those classes with a runtime self-lookup instead
/// of an allocated slot (see `emitter/scripts/mod.rs`, script-init dance).
///
/// A reference is either an identifier-like name
/// (`CompilationUnit::referenced_names`, which excludes metadata), a
/// late-staged config attribute, or an `[Embed]` asset registration.
/// MXML/FXG-generated classes are excluded from the program-reference
/// case (they are already in scope 0, see [`early_generated_class`]).
/// `text/xml` embed assets are excluded too: the reference defines those
/// generated classes normally, unlike image/byte and CSS-generated assets.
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
                && ((other.referenced_names.contains(short) && !early_generated_class(&units[idx]))
                    || late_staged_reference(other, short)
                    || other.embeds.iter().any(|e| {
                        e.class_name.rsplit(['.', ':']).next() == Some(short.as_str())
                            // `text/xml` assets are generated as normal
                            // classes in the reference joint compile.
                            && !e.args
                                .iter()
                                .any(|(k, v)| k == "mimeType" && v == "text/xml")
                    })
                    // Sourceless `[Embed(skinClass)]` generated subclasses
                    // ride `embed_classes` with no `UnitEmbed` asset row;
                    // their defining unit still sees them as forward refs.
                    || other.embed_classes.iter().any(|c| {
                        c.qname.rsplit(['.', ':']).next() == Some(short.as_str())
                            // `XMLTranscoder` classes are normal (slot-1)
                            // definitions, not forward references.
                            && !other.embeds.iter().any(|e| {
                                e.class_name.rsplit(['.', ':']).next()
                                    == Some(short.as_str())
                                    && e.args.iter().any(|(k, v)| {
                                        k == "mimeType" && v == "text/xml"
                                    })
                            })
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
