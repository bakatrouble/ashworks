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
use flex_ids::{QName, Symbol};

use crate::CompilationUnit;

/// Fill the parse-1/generate-time census for a lowering unit. The program
/// walk records defined classes and identifier-like references; metadata
/// strings never appear there. Config-only root attributes are read from
/// `unit.context` directly by [`placeholder_holders`], so they no longer
/// need to be folded into `referenced_names`.
pub fn record_generate_census(unit: &mut CompilationUnit, program: &Program) {
    unit.defined_classes = abc::emitter::refs::defined_classes(program);
    unit.deps.referenced = abc::emitter::refs::referenced_names(program);
    unit.deps.implements = crate::implements::implements_interfaces(program);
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

/// Per-unit contribution sets for [`PlaceholderIndex`]: the short
/// names this unit contributes to each holder clause of
/// [`placeholder_holders`] (program references, late-staged
/// preloader, non-text/xml embeds, embed classes).
#[derive(Default)]
struct Contributions {
    refs: std::collections::HashSet<Symbol>,
    late: std::collections::HashSet<Symbol>,
    embeds: std::collections::HashSet<Symbol>,
    embed_classes: std::collections::HashSet<Symbol>,
}

fn contributions_of(unit: &CompilationUnit) -> Contributions {
    let mut out = Contributions {
        refs: unit
            .deps
            .referenced
            .iter()
            .map(flex_ids::QName::local)
            .collect(),
        ..Contributions::default()
    };
    if let Some(short) = unit
        .context
        .get("mxml.preloader")
        .and_then(|value| value.rsplit(['.', ':']).next())
    {
        out.late.insert(Symbol::intern(short));
    }
    let mut text_xml_shorts = std::collections::HashSet::new();
    for embed in &unit.embeds {
        let short = QName::parse_any(&embed.class_name).local();
        let is_text_xml = embed
            .args
            .iter()
            .any(|(k, v)| k == "mimeType" && v == "text/xml");
        if is_text_xml {
            text_xml_shorts.insert(short);
        } else {
            out.embeds.insert(short);
        }
    }
    for row in &unit.embed_classes {
        let short = QName::parse_any(&row.qname).local();
        if !text_xml_shorts.contains(&short) {
            out.embed_classes.insert(short);
        }
    }
    out
}

fn add_counts(
    counts: &mut std::collections::HashMap<Symbol, usize>,
    set: &std::collections::HashSet<Symbol>,
    delta: isize,
) {
    for short in set {
        let entry = counts.entry(*short).or_default();
        if delta > 0 {
            *entry += 1;
        } else if *entry <= 1 {
            counts.remove(short);
        } else {
            *entry -= 1;
        }
    }
}

/// Incremental [`placeholder_holders`] index for the generate
/// replay (slice 14): refcounts per clause over all units,
/// synced per unit after its records/restore land, so a
/// holder query is O(own definitions) instead of
/// O(own definitions × all units). Semantics match the
/// direct scan exactly (clause conditions and own-unit
/// exclusion replicated in [`PlaceholderIndex::holders_for`]).
pub(crate) struct PlaceholderIndex {
    refs: std::collections::HashMap<Symbol, usize>,
    late: std::collections::HashMap<Symbol, usize>,
    embeds: std::collections::HashMap<Symbol, usize>,
    embed_classes: std::collections::HashMap<Symbol, usize>,
    synced: Vec<Contributions>,
}

impl PlaceholderIndex {
    /// Build from every unit's current contribution state.
    pub(crate) fn build(units: &[CompilationUnit]) -> Self {
        let mut index = Self {
            refs: std::collections::HashMap::new(),
            late: std::collections::HashMap::new(),
            embeds: std::collections::HashMap::new(),
            embed_classes: std::collections::HashMap::new(),
            synced: Vec::with_capacity(units.len()),
        };
        for unit in units {
            let contrib = contributions_of(unit);
            index.apply(&contrib, 1);
            index.synced.push(contrib);
        }
        index
    }

    fn apply(&mut self, contrib: &Contributions, delta: isize) {
        add_counts(&mut self.refs, &contrib.refs, delta);
        add_counts(&mut self.late, &contrib.late, delta);
        add_counts(&mut self.embeds, &contrib.embeds, delta);
        add_counts(&mut self.embed_classes, &contrib.embed_classes, delta);
    }

    /// Re-sync unit `idx` after its records/restore landed:
    /// remove its previously synced contributions, add the
    /// unit's current ones.
    pub(crate) fn sync_unit(&mut self, idx: usize, unit: &CompilationUnit) {
        let old = std::mem::take(&mut self.synced[idx]);
        self.apply(&old, -1);
        let new = contributions_of(unit);
        self.apply(&new, 1);
        self.synced[idx] = new;
    }

    /// [`placeholder_holders`] for `units[idx]` from the
    /// refcounts (own synced contributions subtracted).
    #[must_use]
    pub(crate) fn holders_for(&self, units: &[CompilationUnit], idx: usize) -> Vec<QName> {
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
        let own = &self.synced[idx];
        let early = early_generated_class(&units[idx]);
        let seen_by = |counts: &std::collections::HashMap<Symbol, usize>,
                       own_set: &std::collections::HashSet<Symbol>,
                       short: &Symbol| {
            counts.get(short).copied().unwrap_or(0) > usize::from(own_set.contains(short))
        };
        let mut holders = Vec::new();
        for (pkg, short) in &defined {
            let short_symbol = Symbol::intern(short);
            let seen = (!early && seen_by(&self.refs, &own.refs, &short_symbol))
                || seen_by(&self.late, &own.late, &short_symbol)
                || seen_by(&self.embeds, &own.embeds, &short_symbol)
                || seen_by(&self.embed_classes, &own.embed_classes, &short_symbol);
            if seen {
                holders.push(QName::from_parts(pkg, short));
            }
        }
        holders
    }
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
pub fn placeholder_holders(units: &[CompilationUnit], idx: usize) -> Vec<QName> {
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
        let short_symbol = Symbol::intern(short);
        let seen = units.iter().enumerate().any(|(j, other)| {
            j != idx
                && ((other
                    .deps
                    .referenced
                    .iter()
                    .any(|qname| qname.local() == short_symbol)
                    && !early_generated_class(&units[idx]))
                    || late_staged_reference(other, short)
                    || other.embeds.iter().any(|e| {
                        QName::parse_any(&e.class_name).local() == short_symbol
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
                        QName::parse_any(&c.qname).local() == short_symbol
                            // `XMLTranscoder` classes are normal (slot-1)
                            // definitions, not forward references.
                            && !other.embeds.iter().any(|e| {
                                QName::parse_any(&e.class_name).local() == short_symbol
                                    && e.args.iter().any(|(k, v)| {
                                        k == "mimeType" && v == "text/xml"
                                    })
                            })
                    }))
        });
        if seen {
            holders.push(QName::from_parts(pkg, short));
        }
    }
    holders
}
