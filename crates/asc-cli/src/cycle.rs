//! Circular type references (#1113): per-program inheritance
//! graph leftover detection, mirroring `FlowAnalyzer.sortClasses`
//! (`FlowAnalyzer.java:2820-2882`).

use asc_frontend::ast::{PackageItem, Program, Stmt};
use asc_frontend::lexer::Span;

/// One class/interface definition site within a single program,
/// for circular-reference detection (error #1113).
pub struct TypeDefSite {
    pub name: String,
    /// Name-token span (the reference anchors #1113 at the class
    /// definition position, `FlowAnalyzer.java:2875`).
    pub span: Span,
    package: String,
    /// Written base/interface names; a class with no explicit base
    /// and an interface with no bases depend on `Object` (their
    /// implicit base in the reference).
    deps: Vec<String>,
}

fn collect_sites(stmts: &[Stmt], package: &str, out: &mut Vec<TypeDefSite>) {
    for stmt in stmts {
        match stmt {
            Stmt::Class(def) => {
                let mut deps = match &def.base {
                    Some(base) => vec![base.base.clone()],
                    None => vec!["Object".to_string()],
                };
                deps.extend(def.interfaces.iter().map(|ty| ty.base.clone()));
                out.push(TypeDefSite {
                    name: def.name.clone(),
                    span: def.name_span.unwrap_or(def.span),
                    package: package.to_string(),
                    deps,
                });
            }
            Stmt::Interface(def) => {
                let deps = if def.bases.is_empty() {
                    vec!["Object".to_string()]
                } else {
                    def.bases.iter().map(|ty| ty.base.clone()).collect()
                };
                out.push(TypeDefSite {
                    name: def.name.clone(),
                    span: def.name_span.unwrap_or(def.span),
                    package: package.to_string(),
                    deps,
                });
            }
            Stmt::Block(inner) => collect_sites(inner, package, out),
            _ => {}
        }
    }
}

/// Resolve one written dependency to a site index in the same
/// program: dotted names match package+short name; short names
/// prefer the same package, then the global (empty) package, then
/// any site with that short name (the asc-alone flattening the
/// other checks here already use).
fn resolve_dep(sites: &[TypeDefSite], from_package: &str, dep: &str) -> Option<usize> {
    if let Some(dot) = dep.rfind('.') {
        let (pkg, short) = dep.split_at(dot);
        return sites
            .iter()
            .position(|s| s.package == pkg && s.name.as_str() == &short[1..]);
    }
    sites
        .iter()
        .position(|s| s.name == dep && s.package == from_package)
        .or_else(|| {
            sites
                .iter()
                .position(|s| s.name == dep && s.package.is_empty())
        })
        .or_else(|| sites.iter().position(|s| s.name == dep))
}

/// Definition sites in `program` whose inheritance chain never
/// terminates (they participate in, or depend on, a cycle):
/// exactly the nodes the reference's topological sort leaves
/// behind (`FlowAnalyzer.java:2820-2882`, error #1113,
/// `ErrorConstants.java:107,312`). Unresolved dependencies are
/// external leaves and do not block elimination.
#[must_use]
pub fn circular_sites(program: &Program) -> Vec<TypeDefSite> {
    let mut sites = Vec::new();
    collect_sites(&program.statements, "", &mut sites);
    for pkg in &program.packages {
        let package = pkg.name.as_deref().unwrap_or("");
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item {
                collect_sites(std::slice::from_ref(stmt.as_ref()), package, &mut sites);
            }
        }
    }
    // Source order across top-level statements and packages (the
    // reference collects `clsdefs` in program order; the helpers
    // above walk statements before packages).
    sites.sort_by_key(|site| site.span.offset);
    let edges: Vec<Vec<usize>> = sites
        .iter()
        .map(|site| {
            site.deps
                .iter()
                .filter_map(|dep| resolve_dep(&sites, &site.package, dep))
                .collect()
        })
        .collect();
    let mut alive = vec![true; sites.len()];
    loop {
        let mut eliminated = false;
        for (i, deps) in edges.iter().enumerate() {
            if alive[i] && deps.iter().all(|&d| !alive[d]) {
                alive[i] = false;
                eliminated = true;
            }
        }
        if !eliminated {
            break;
        }
    }
    sites
        .into_iter()
        .zip(alive)
        .filter_map(|(site, is_alive)| is_alive.then_some(site))
        .collect()
}
