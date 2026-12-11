//! `link_report::names`: split from `link_report.rs`.

/// Java `QName.toString()` presentation: the package separator is `:`
/// (`flash.display:Sprite`), not the source-level `.` the driver records
/// (`flash.display.Sprite`). Fold the LAST `.` to `:`; ids already
/// containing `:` (catalog form, `__AS3__` paths) and bare top-level names
/// (`AS3`, `Object`) pass through unchanged.
#[must_use]
pub fn fold_qname(id: &str) -> String {
    if id.contains(':') {
        return id.to_string();
    }
    match id.rfind('.') {
        Some(dot) => {
            let mut out = id.to_string();
            out.replace_range(dot..=dot, ":");
            out
        }
        None => id.to_string(),
    }
}

/// Simple name of a dotted or colon-folded QName (`flash.display.Sprite` →
/// `Sprite`, `mx.core:UIComponent` → `UIComponent`); import specs keep
/// their trailing `*` trimmed.
#[must_use]
pub fn simple_name(id: &str) -> &str {
    id.rsplit(['.', ':'])
        .next()
        .unwrap_or(id)
        .trim_end_matches('*')
}

/// Qualify a bare (separator-less) report id through the linked-definition
/// set: when exactly one linked def shares the simple name, return its
/// colon-folded form (`IStyleModule` → `mx.styles:IStyleModule`, the
/// reference's `QName` presentation); otherwise return the id unchanged.
///
/// This repairs the driver's bare-base recordings where Java's ASC
/// analysis records qualified edges (CSS `IStyleModule`/`ModuleBase`
/// pres, `MovieClip` without a paired import). Ambiguous or unresolvable
/// bare ids stay bare rather than inventing an edge.
#[must_use]
pub fn qualify_bare_id<S: std::hash::BuildHasher>(
    id: &str,
    linked: &std::collections::HashSet<String, S>,
) -> String {
    if id.contains(['.', ':', '$', '*']) || id.is_empty() {
        return id.to_string();
    }
    let mut hits: Vec<String> = linked
        .iter()
        .filter(|def| simple_name(&def.replace(':', ".")) == id)
        .map(|def| fold_qname(def))
        .collect();
    hits.sort();
    hits.dedup();
    if hits.len() == 1 {
        hits.pop().unwrap_or_default()
    } else {
        id.to_string()
    }
}

/// Report-visible definition name for one compiled unit.
///
/// Two driver namings diverge from the reference `CULinkable` defs, both
/// repaired here (report surface only — linkage still uses driver names):
///
/// - CSS modules: the driver names the unit `<Base>_StyleModule` while the
///   reference CSS compiler names it `<Base>` (`BasicTests.css` →
///   `BasicTests`).
/// - Staged single-file MXML/AS: the driver derives a `tmp.…` package from
///   the scratch staging directory (`tmp.mxmlc_lr_parity_x_y:Foo`), while
///   the reference compiles the same sourceless-package unit into the
///   default package (`Foo`). The package is stripped only when it is a
///   `tmp` staging artifact AND the simple name matches the source file
///   stem (a real declared package is never touched).
#[must_use]
pub fn report_def_name(source_name: &str, def: &str) -> String {
    let stem = source_name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(source_name)
        .rsplit_once('.')
        .map_or(source_name, |(stem, _)| stem);
    let is_css = std::path::Path::new(source_name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("css"));
    if stem.is_empty() {
        return def.to_string();
    }
    if is_css && def == format!("{stem}_StyleModule") {
        return stem.to_string();
    }
    let simple = simple_name(def);
    if simple == stem {
        let package = def
            .strip_suffix(simple)
            .unwrap_or("")
            .trim_end_matches(['.', ':']);
        let root = package.split(['.', ':']).next().unwrap_or("");
        if root == "tmp" {
            return stem.to_string();
        }
    }
    // Packaged classes print in the reference `pkg:Name` form (`fxg.views:x0`,
    // `mx.core:Foo`); the driver keeps `pkg.Name`.
    match def.rsplit_once('.') {
        Some((package, name)) if !def.contains(':') && !package.is_empty() => {
            format!("{package}:{name}")
        }
        _ => def.to_string(),
    }
}

/// Resolve one bare id against qualified driver candidates, returning the
/// consumed raw spec plus the qualified folded id.
///
/// Explicit imports win over wildcard packages (Java import scope), then
/// deterministic order; the first candidate resolving to a linked def or
/// an extern wins. Returns `None` when nothing resolves, so callers never
/// invent an edge.
pub fn resolve_bare_pair<S: std::hash::BuildHasher>(
    bare: &str,
    candidates: &[String],
    linked: &std::collections::HashSet<String, S>,
    is_extern: &dyn Fn(&str) -> bool,
) -> Option<(String, String)> {
    let mut sorted: Vec<&String> = candidates.iter().collect();
    sorted.sort();
    // (priority, raw spec, qualified candidate): explicit imports win
    // over wildcard-derived ones (Java import scope), then
    // deterministic order. First resolving candidate takes the edge.
    let mut hits: Vec<(u8, String, String)> = Vec::new();
    for candidate in sorted {
        if candidate.ends_with(".*") || candidate.ends_with(":*") {
            let package = candidate
                .trim_end_matches(['*'])
                .trim_end_matches(['.', ':']);
            if package.is_empty() {
                continue;
            }
            let qualified = format!("{package}.{bare}");
            hits.push((1, (*candidate).clone(), qualified));
        } else if simple_name(candidate) == bare
            && candidate.contains(['.', ':'])
            && !candidate.contains('*')
        {
            hits.push((0, (*candidate).clone(), (*candidate).clone()));
        }
    }
    hits.sort();
    hits.dedup();
    for (_, raw, qualified) in hits {
        let folded = fold_qname(&qualified);
        if linked.contains(&qualified)
            || linked.contains(&folded)
            || is_extern(&qualified)
            || is_extern(&folded)
        {
            return Some((raw, folded));
        }
    }
    None
}

/// Split a compiled unit's flat driver dependencies into Java
/// `CULinkable` shape: `unit.inheritance` (superclass + interfaces) →
/// prerequisites, everything else → dependencies.
///
/// The driver records import specs and bare base names where Java's ASC
/// analysis records qualified inheritance edges, so the split is
/// recovered by pairing: a bare dep `B` (no `.`/`:`/`$`, no `*`) pairs
/// with a qualified dep `Q` naming the same simple name — an explicit
/// import (`mx.preloaders.DownloadProgressBar`) or a wildcard package
/// (`flash.display.*` → `flash.display.MovieClip`) — and `Q` moves to
/// `pres` while both the bare name and the pairing import leave `deps`
/// (the reference carries the edge in `pre` only). A candidate counts
/// only when it resolves to a linked definition or an extern (see
/// [`is_reportable_dep`]); anything else stays a plain dependency rather
/// than inventing a bad edge. Returns `(pres, deps)`, folded to
/// [`fold_qname`] form, sorted and deduped.
///
/// Example: `{DownloadProgressBar, flash.system.ApplicationDomain,
/// mx.preloaders.DownloadProgressBar}` → pres
/// `{mx.preloaders:DownloadProgressBar}`, deps
/// `{flash.system:ApplicationDomain}` — the reference `BasicTestsPreloader`
/// shape modulo the method-level per-use gap (`AS3`, `Error`).
pub fn split_inheritance<S: std::hash::BuildHasher>(
    deps: &[String],
    linked: &std::collections::HashSet<String, S>,
    is_extern: &dyn Fn(&str) -> bool,
) -> (Vec<String>, Vec<String>) {
    // Deterministic pairing order: sorted candidates, first resolving one.
    let mut sorted: Vec<&String> = deps.iter().collect();
    sorted.sort();
    let owned: Vec<String> = sorted.iter().map(|s| (*s).clone()).collect();
    let mut pres = Vec::new();
    let mut consumed: std::collections::HashSet<String> = std::collections::HashSet::new();
    for dep in &sorted {
        if dep.contains(['.', ':', '$', '*']) || dep.is_empty() {
            continue;
        }
        let bare: &str = dep;
        if let Some((raw, qualified)) = resolve_bare_pair(bare, &owned, linked, is_extern) {
            pres.push(qualified);
            consumed.insert((*dep).clone());
            consumed.insert(raw);
        }
    }
    let mut rest = Vec::new();
    for dep in &sorted {
        if !consumed.contains(dep.as_str()) {
            rest.push(fold_qname(dep));
        }
    }
    pres.sort();
    pres.dedup();
    rest.sort();
    rest.dedup();
    (pres, rest)
}

/// `true` when a dep/pre id belongs in the report: defined by a linked
/// script, an extern, or a compiled resource-bundle class (which links via
/// the `I18n` driver slot — open gap — while its edges are already
/// recorded; see `resource_bundles`). Everything else is a dead-library
/// edge the reference never carries: `AbcCompiler` re-analysis only
/// records names its world resolves, so catalog deps into a missing SWC
/// (e.g. `org.osmf.*` — `osmf.swc` is absent from `frameworks/libs`)
/// vanish from the reference report entirely (no script, no edge, no
/// `<missing/>`) instead of surfacing.
pub fn is_reportable_dep<S: std::hash::BuildHasher>(
    id: &str,
    linked: &std::collections::HashSet<String, S>,
    is_extern: &dyn Fn(&str) -> bool,
) -> bool {
    if crate::resource_bundles::is_resource_bundle_id(id) {
        return true;
    }
    linked.contains(id) || is_extern(id)
}
