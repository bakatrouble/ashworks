use std::collections::HashSet;

/// Qualify a still-bare report id through the SWC context's package index:
/// when exactly one package owns `<package>.<bare>`, return its
/// colon-folded form. Deterministic (sorted packages, unique hit only —
/// ambiguity keeps the bare id rather than inventing an edge). When several
/// packages own the name, a unique extern-linkage (player API) hit wins, and
/// several extern hits (cross-player-version collisions) resolve to the
/// shallowest package: a bare source-level name the driver failed to qualify
/// is far more likely a wildcard-imported player class (`flash.text.*`)
/// than a library class (sources import those explicitly, which the
/// driver's import scope already pairs above). This is the last-resort
/// scope after the driver's own imports and the linked set; it mirrors
/// Java's import-scope qualification where our driver recorded only the
/// bare name and the ABC carries no package either.
pub(crate) fn probe_package_qualification(
    bare: &str,
    ctx: Option<&flex_swc::SwcContext>,
) -> Option<String> {
    let ctx = ctx?;
    let mut packages: Vec<&String> = ctx.packages().iter().collect();
    packages.sort();
    let mut hits: Vec<String> = Vec::new();
    for package in packages {
        if package.is_empty() {
            continue;
        }
        let candidate = format!("{package}.{bare}");
        if ctx.lookup_def(&candidate).is_some() {
            hits.push(candidate);
        }
    }
    if hits.len() == 1 {
        return Some(flex_linker::fold_qname(&hits[0]));
    }
    let mut externs: Vec<&String> = hits
        .iter()
        .filter(|candidate| {
            ctx.linkage_of(candidate)
                .is_some_and(flex_swc::Linkage::is_extern)
        })
        .collect();
    externs.sort();
    externs.dedup();
    if externs.len() == 1 {
        return Some(flex_linker::fold_qname(externs[0]));
    }
    // Several extern hits (cross-player-version collisions like
    // `com.adobe.tvsdk.mediacore:TextFormat` vs `flash.text:TextFormat` —
    // the whole-tree scan loads every player version while the reference
    // configures one): resolve to the shallowest package, deterministically
    // (fewest dots, then lexical). Non-extern ambiguity stays unresolved
    // rather than inventing an edge.
    if !externs.is_empty() {
        externs.sort_by_key(|hit| (hit.matches('.').count(), (*hit).clone()));
        return Some(flex_linker::fold_qname(externs[0]));
    }
    None
}

/// Java-faithful link-report (`flex2.linker.DependencyWalker.dump` shape)
/// over the real linked data: compiled units (real ABC sizes, driver defs,
/// recovered `pre` split, folded dep ids) plus the linked framework scripts
/// (catalog names / modtimes / typed `pre` / `dep` split, real
/// `library.swf` ABC sizes, `[ResourceBundle]` edges, dead-library pruning)
/// and the referenced externals (`ext` = referenced externs actually
/// depended on, `missing` = referenced but unresolvable — empty on a
/// successful link, mirroring `dump`). `optimizedsize` is the merged
/// single-frame size (`report_externs::optimized_size`, `abc::merge_abcs`
/// with debug stripped and peephole on), so it differs from `size` where the
/// optimizer shrinks a script. Theme-stylesheet units are staged link inputs but never
/// reference linkables (`dump` emits no `themes/` script), so
/// they are excluded here; local `pre` comes from the unit's own ABC
/// (`InstanceInfo` extends/implements, with bare-base/import pairing as
/// fallback) — see `docs/workflow/spike-linker.md`.
/// Shared inputs for [`emit_link_report`]: the linked units plus the
/// framework context, locale/theme inputs, and the traversal sets that
/// feed `external-defs`.
pub(crate) struct ReportRequest<'a> {
    pub input: &'a flex_compiler_core::LinkInput,
    pub framework: &'a [flex_linker::FrameworkScript],
    pub ctx: Option<&'a flex_swc::SwcContext>,
    pub locales: &'a [String],
    pub theme_sources: &'a HashSet<String>,
    pub reachable: &'a HashSet<String>,
    pub externs: &'a HashSet<String>,
    /// Configuration externs (`CssCompiler.preprocess` standard set):
    /// library-linkage defs the reference `LinkState.extdefs` holds as
    /// external for a CSS-module target.
    pub forced_externs: &'a HashSet<String>,
    pub inheritance_only: bool,
    /// `-compiler.debug`: `trace` survives as a dependency edge (the
    /// reference keeps the call, so the QName reaches `CULinkable`).
    pub debug: bool,
    /// Effective `-compiler.as3`: local units carry the implicit `AS3`
    /// dep edge only in AS3 mode (`-as3=false` drops it, measured).
    pub as3: bool,
    pub traversed: &'a HashSet<String>,
    pub extern_first: &'a HashSet<String>,
    /// Extern-seeding scripts `(modtime, defs)` for the Java
    /// `<ext>` dump-order chain (empty without framework inputs).
    pub extern_seed: &'a [(i64, Vec<String>)],
}

pub(crate) fn emit_link_report(req: &ReportRequest<'_>) -> String {
    // Extern test for report purposes: top-level builtins (`AS3`,
    // `Error`, ...) plus extern-linkage SWC defs (playerglobal/airglobal
    // are loaded as `External`, so every player/framework-external id
    // resolves through the context — exactly `LinkState.extdefs`). No
    // bare-prefix fallback when a context exists: a dotted id that
    // resolves to nothing (member-use junk like `flash.display.addChild`,
    // dead-library edges) is pruned, not externalized — the reference
    // carries no such edge anywhere. Hermetic configs (no context) keep
    // the prefix rule so reports still round-trip.
    let is_extern = |id: &str| {
        if req.forced_externs.contains(&flex_linker::fold_qname(id)) {
            return true;
        }
        if !id.contains(['.', ':', '$']) {
            return true;
        }
        match req.ctx.and_then(|ctx| ctx.lookup_def(id)) {
            Some(hit) => hit.linkage.is_extern(),
            None => req.ctx.is_none() && flex_compiler_core::is_external_qname(id),
        }
    };
    // Unit ABCs parallel to the local scripts (index-aligned) for the
    // inheritance recovery below.
    let (scripts, local_abcs, local_kinds, local_chain_bases) =
        super::report_local::build_local_scripts(
            req.input,
            req.theme_sources,
            req.reachable,
            req.ctx,
        );
    let framework_scripts = super::report_parts::build_framework_scripts(
        req.framework,
        req.ctx,
        req.locales,
        req.externs,
    );
    let mut report = flex_linker::LinkReport {
        scripts,
        ..Default::default()
    };
    report.scripts.extend(framework_scripts);
    // Linked-definition set (both folds) for the pairing and prune.
    let linked = super::report_parts::collect_linked(&report.scripts);
    // Local inheritance split + dead-edge prune (framework `pre` too:
    // every reference edge resolves to a linked def or an extern).
    // Locals are the first scripts (pushed before the framework loop
    // above); the abc iterator below re-derives that boundary exactly.
    let mut local_abcs = local_abcs.into_iter();
    let mut local_kinds = local_kinds.into_iter();
    let mut local_chain_bases = local_chain_bases.into_iter();
    let mut resolved: Vec<flex_linker::ReportScript> = Vec::with_capacity(report.scripts.len());
    for mut script in report.scripts {
        if let Some(abc) = local_abcs.next() {
            let kinds = local_kinds.next().unwrap_or_default();
            let chain_bases = local_chain_bases.next().unwrap_or_default();
            super::report_parts::resolve_local_script(
                &mut script,
                abc.as_deref(),
                &kinds,
                &linked,
                &is_extern,
                req.ctx,
                req.debug,
                req.as3,
                &chain_bases,
            );
        } else {
            super::report_local::resolve_framework_script(&mut script, &linked, &is_extern);
        }
        resolved.push(script);
    }
    report.scripts = resolved;
    let forced_ordered: Vec<String> = flex_compiler_core::STANDARD_EXTERNS
        .iter()
        .filter(|def| req.forced_externs.contains(**def))
        .map(std::string::ToString::to_string)
        .collect();
    super::report_externs::collect_externals(
        &mut report,
        &linked,
        &is_extern,
        req.inheritance_only,
        req.traversed,
        req.extern_first,
        req.extern_seed,
        &forced_ordered,
        // `LinkState.extdefs` holds the player/RSL externs plus the
        // configuration externs (`CssCompiler.preprocess` standard set),
        // so the set size — and with it the JDK8 bucket table — grows.
        req.ctx
            .map(|ctx| ctx.externs().len() + req.forced_externs.len()),
    );
    flex_linker::render_link_report(&report)
}

/// [`emit_link_report`] for RSL builds: the reference `LinkerAPI`
/// writes only the link report and the bundle list — no `<rsls>` block
/// ever lands in the report — so the RSL links only feed the movie, and
/// the report path stays identical with or without them.
pub(crate) fn emit_link_report_with_rsls(
    req: &ReportRequest<'_>,
    _rsl_links: &[flex_linker::RslLink],
) -> String {
    emit_link_report(req)
}
