//! Local link-report scripts: the compiled units the report lists, with
//! locale bundle names taken from the SWC catalog.

use std::collections::{HashMap, HashSet};

/// Local scripts plus their unit ABCs (index-aligned) for inheritance
/// recovery: version stamps fold into ProductInfo/Metadata, theme
/// inputs are never reference linkables, and unreachable units (theme
/// style modules, unused bundles — nothing traverses to them) never
/// export, mirroring `DependencyWalker.traverse`.
#[allow(
    clippy::type_complexity,
    reason = "index-aligned (scripts, ABCs, dep kinds) triple threaded to the report resolver"
)]
pub(crate) fn build_local_scripts(
    input: &flex_compiler_core::LinkInput,
    theme_sources: &HashSet<String>,
    reachable: &HashSet<String>,
    ctx: Option<&flex_swc::SwcContext>,
) -> (
    Vec<flex_linker::ReportScript>,
    Vec<Option<Vec<u8>>>,
    Vec<Vec<String>>,
    Vec<Vec<String>>,
) {
    let mut scripts = Vec::new();
    let mut local_abcs: Vec<Option<Vec<u8>>> = Vec::new();
    let mut local_kinds: Vec<Vec<String>> = Vec::new();
    let mut local_chain_bases: Vec<Vec<String>> = Vec::new();
    for unit in &input.units {
        if flex_linker::is_version_stamp(&unit.source_name, &unit.definitions) {
            continue; // folded into ProductInfo/Metadata, never linked
        }
        if theme_sources.contains(&unit.source_name) {
            continue; // staged theme input, never a reference linkable
        }
        if !reachable.contains(&unit.source_name) {
            continue; // unreachable unit, never exported
        }
        // Reference `CULinkable.getName()` is the absolute source path
        // (`Source.getName()`); relativize the runner's relative file
        // spec for display, like the output line. Generated names (no
        // file on disk) keep their bare form.
        let bundle_file = bundle_file_ref(&unit.source_name, ctx);
        let display_name = if let Some(file) = bundle_file {
            // Locale bundle: the SWC `<file>` entry that owns the `.properties`.
            format!("{}${}", file.swc_location, file.file_path)
        } else if let Some(extra) = unit.context.get("mxml.extra_source") {
            // Synthetic MXML renderer companion: the reference unit's
            // `Source.getName()` is the inline `host$Class` TextFile
            // name (`InterfaceCompiler.java:1436-1439`) or the real
            // `.mxml` path for a named renderer. Absolutize the host
            // (file) part exactly like a file source; the `$Class`
            // tail is not a path segment.
            let tail = unit
                .source_name
                .strip_suffix("-generated.as")
                .map_or_else(String::new, |stem| format!("${stem}"));
            let (head, tail) = if !tail.is_empty()
                && let Some(host) = extra.strip_suffix(&tail)
            {
                (host.to_string(), tail)
            } else {
                (extra.to_string(), String::new())
            };
            format!("{}{}", absolutize_display(&head), tail)
        } else {
            absolutize_display(&unit.source_name)
        };
        // `Source.getLastModified()` for file sources; staged/generated
        // names that never hit the filesystem fall back to 0 (harnesses
        // normalize `mod` anyway).
        let modtime = if let Some(file) = bundle_file {
            file.modtime
        } else {
            std::fs::metadata(&unit.source_name)
                .and_then(|meta| {
                    meta.modified()
                        .map_err(|_| std::io::Error::other("no mtime"))
                })
                .and_then(|time| {
                    time.duration_since(std::time::UNIX_EPOCH)
                        .map_err(|_| std::io::Error::other("pre-epoch mtime"))
                })
                .map_or(0, |age| i64::try_from(age.as_millis()).unwrap_or(i64::MAX))
        };
        // Real unit ABC bytes (`CompilationUnit.bytes` is the `abc_emit`
        // image, the same bytes `unit.bytes.size()` measures in Java).
        let size = unit.bytes.as_ref().map_or(0, Vec::len) as u64;
        // Reference `CULinkable` defs; the driver sometimes qualifies what
        // the reference leaves bare — see `report_def_name` (report surface
        // only).
        let defs: Vec<String> = unit
            .definitions
            .iter()
            .map(|def| flex_linker::report_def_name(&unit.source_name, def))
            .collect();
        let mut script = flex_linker::unit_script_report(
            &display_name,
            modtime,
            size,
            &defs,
            &unit.dependencies,
        );
        // `CULinkable` unions the resolved bundle definitions into
        // the deps (`CULinkable.java:47`, filled by
        // `CompilerAPI.checkResourceBundles`).
        script.deps.extend(unit.resource_bundles.iter().cloned());
        // Reference `Optimizer.optimize(bytes).size()`: re-encode the
        // script with debug info and every metadata entry stripped plus
        // the PostLink peephole — exactly the single-input frame merge,
        // so the merge doubles as the optimizer here.
        if let Some(bytes) = unit.bytes.as_ref() {
            script.optimized_size = super::report_externs::optimized_size(bytes);
        }
        // Inheritance split needs the full linked-def set; recovered
        // below once framework scripts are built.
        local_abcs.push(unit.bytes.clone());
        local_kinds.push(unit.dependency_kinds.clone());
        // Cross-unit base chains (same-compilation classes staged as
        // separate units) whose names the emitter interns for scope
        // pushes; they are not per-use dependency edges in Java.
        let bases: &HashMap<String, Option<String>> = &unit.external_classes.bases;
        let mut chain = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        // Only forward-referenced (placeholder) classes get their scope
        // chain spliced by the emitter; walk their bases, not every
        // externally-censed class (which would mask real per-use edges).
        for placeholder in &unit.placeholders {
            let dotted = placeholder.replace(':', ".");
            let mut cur = bases.get(&dotted).cloned().flatten();
            for _ in 0..64 {
                let Some(name) = cur else { break };
                if !seen.insert(name.clone()) {
                    break;
                }
                chain.push(name.clone());
                cur = bases.get(&name.replace(':', ".")).cloned().flatten();
            }
        }
        local_chain_bases.push(chain);
        scripts.push(script);
    }
    (scripts, local_abcs, local_kinds, local_chain_bases)
}

/// Reference `CULinkable.getName()` display form for a file source:
/// absolute sources verbatim; relative sources absolutized against
/// the cwd when the file exists there (dropping `.` segments the
/// source-path join leaves, `/cwd/./fxg/x.fxg` → `/cwd/fxg/x.fxg`);
/// generated names with no file on disk keep their bare form.
fn absolutize_display(source_name: &str) -> String {
    let path = std::path::Path::new(source_name);
    if path.is_absolute() {
        return source_name.to_string();
    }
    if let Ok(cwd) = std::env::current_dir() {
        let abs = cwd.join(path);
        if abs.is_file() {
            return abs
                .components()
                .filter(|part| !matches!(part, std::path::Component::CurDir))
                .collect::<std::path::PathBuf>()
                .to_string_lossy()
                .into_owned();
        }
    }
    source_name.to_string()
}

/// The SWC `<file>` entry for a locale `.properties` unit
/// (`…/frameworks/locale/en_US/components.properties`), if the SWC context
/// owns that file.
fn bundle_file_ref<'a>(
    source: &str,
    ctx: Option<&'a flex_swc::SwcContext>,
) -> Option<&'a flex_swc::FileRef> {
    // Staged bundles are named by their SWC key (`locale/en_US/x.properties`).
    let key = if source.starts_with("locale/") {
        source
    } else {
        let at = source.rfind("/locale/")?;
        &source[at + 1..]
    };
    if !key.ends_with(".properties") {
        return None;
    }
    ctx?.files().get(key)
}

/// Resolve one framework script's `pre`/`deps` (folded). The reference
/// `DependencyWalker.dump` lists every catalog edge of a visited script,
/// linked or not (an unlinked dep under `-include-inheritance-
/// dependencies-only` still prints) — so unlike local units, framework
/// edges are never pruned here.
pub(crate) fn resolve_framework_script(
    script: &mut flex_linker::ReportScript,
    linked: &HashSet<String>,
    is_extern: &dyn Fn(&str) -> bool,
) {
    let _ = (linked, is_extern);
    for slots in [&mut script.pres, &mut script.deps] {
        *slots = std::mem::take(slots)
            .into_iter()
            .map(|id| flex_linker::fold_qname(&id))
            .filter(|id| flex_linker::is_link_id(id))
            .collect();
    }
}

/// Ancestor names of placeholder classes' emitted scope chains. A
/// generated subclass' scope pushes intern library base names that are
/// not per-use link edges (the reference records only the `pre`).
pub(crate) fn chain_ancestors(chain_bases: &[String]) -> HashSet<String> {
    use abc::emitter::ClassChainSource;
    let mut out = HashSet::new();
    for base in chain_bases {
        out.insert(base.clone());
        out.insert(base.replace(':', "."));
        let mut dotted = base.replace(':', ".");
        if !dotted.contains('.')
            && let Some(c) = flex_compiler_core::abc_emit::playerglobal_chains()
                .and_then(|chains| chains.library_type_candidates(&dotted).into_iter().next())
        {
            dotted = c;
        }
        out.extend(flex_compiler_core::abc_emit::playerglobal_ancestors(
            &dotted,
        ));
    }
    out
}
