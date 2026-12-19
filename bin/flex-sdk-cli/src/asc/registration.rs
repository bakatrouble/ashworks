//! Registration + sort phases of the reference flow analysis
//! (`FlowAnalyzer` class registration and `sortClassDefinitions`,
//! `FlowAnalyzer.java:4462-4467,2793-2888`): per-program duplicate
//! definition errors (`#1018` class / `#1129` interface), then the
//! name-keyed topological sort whose leftover definitions are
//! `#1113` circular references. A duplicate *class* sets the
//! reference's `found_circular_or_duplicate_class_definition`
//! flag and skips the sort (and the whole main phase); a duplicate
//! *interface* does not, so its sort still runs and every
//! definition the name-collapsed graph leaves behind (all but the
//! last site of a duplicated name) reports `#1113`.

use std::collections::{HashMap, HashSet, VecDeque};

use asc_frontend::ast::{PackageItem, Program, Stmt};
use asc_frontend::lexer::Span;

use crate::asc::compile::source_line;
use crate::asc::report::DiagRow;
use asc_frontend::ast::StmtKind;

/// Whether a written base reference is a class base (`extends` on
/// a class) or an interface reference (class `implements`,
/// interface `extends`): the reference reports the two families
/// with different codes (`#1017` vs `#1045`, `FlowAnalyzer.java`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RefKind {
    Base,
    InterfaceRef,
}

/// One written base/interface reference of a definition.
#[derive(Clone)]
pub struct BaseRef {
    pub written: String,
    pub span: Span,
    pub kind: RefKind,
}

/// One class/interface definition site within a program (or, for
/// spliced `-in` includes, within the merged main program).
#[derive(Clone)]
pub struct DefSite {
    pub name: String,
    /// `package.name` (or bare `name` at top level): the key the
    /// reference graph and registration scope use.
    pub qualified: String,
    pub package: String,
    pub is_interface: bool,
    /// Name-token span (duplicate/circular errors anchor here).
    pub span: Span,
    /// Written base/interface references in source order.
    pub refs: Vec<BaseRef>,
    /// The reference synthesizes an implicit `Object` base for a
    /// baseless class and for every interface
    /// (`FlowAnalyzer.java:4535-4539`).
    pub synthetic_object: bool,
    /// Dependency names as written (implicit `Object` included),
    /// in graph-add order.
    deps: Vec<String>,
}

impl DefSite {
    /// Site for a type registered from an imported `.abc` image:
    /// resolvable by the main program, but carrying no written
    /// base references (ABC-internal registration already
    /// happened in the producing compile).
    #[must_use]
    pub fn external(package: &str, name: &str) -> Self {
        Self {
            qualified: qualified(package, name),
            name: name.to_string(),
            package: package.to_string(),
            is_interface: false,
            span: Span {
                offset: 0,
                len: 0,
                line: 1,
                column: 1,
            },
            refs: Vec::new(),
            synthetic_object: false,
            deps: Vec::new(),
        }
    }
}

fn qualified(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}.{name}")
    }
}

fn collect_sites(stmts: &[Stmt], package: &str, out: &mut Vec<DefSite>) {
    for stmt in stmts {
        match &stmt.kind {
            StmtKind::Class(def) => {
                let mut refs = Vec::new();
                let mut deps = match &def.base {
                    Some(base) => {
                        refs.push(BaseRef {
                            written: base.head(),
                            span: base.span,
                            kind: RefKind::Base,
                        });
                        vec![base.head()]
                    }
                    None => vec!["Object".to_string()],
                };
                for iface in &def.interfaces {
                    refs.push(BaseRef {
                        written: iface.head(),
                        span: iface.span,
                        kind: RefKind::InterfaceRef,
                    });
                    deps.push(iface.head());
                }
                out.push(DefSite {
                    qualified: qualified(package, &def.name),
                    name: def.name.to_string(),
                    package: package.to_string(),
                    is_interface: false,
                    span: def.name_span.unwrap_or(def.span),
                    refs,
                    synthetic_object: def.base.is_none(),
                    deps,
                });
            }
            StmtKind::Interface(def) => {
                let refs: Vec<BaseRef> = def
                    .bases
                    .iter()
                    .map(|base| BaseRef {
                        written: base.head(),
                        span: base.span,
                        kind: RefKind::InterfaceRef,
                    })
                    .collect();
                let deps = if def.bases.is_empty() {
                    vec!["Object".to_string()]
                } else {
                    def.bases
                        .iter()
                        .map(asc_frontend::ast::TypeRef::head)
                        .collect()
                };
                out.push(DefSite {
                    qualified: qualified(package, &def.name),
                    name: def.name.to_string(),
                    package: package.to_string(),
                    is_interface: true,
                    span: def.name_span.unwrap_or(def.span),
                    refs,
                    synthetic_object: true,
                    deps,
                });
            }
            StmtKind::Block(inner) => collect_sites(inner, package, out),
            _ => {}
        }
    }
}

/// Definition sites of one program in source order (the
/// reference collects `clsdefs` in program order).
#[must_use]
pub fn sites_of(program: &Program) -> Vec<DefSite> {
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
    sites.sort_by_key(|site| site.span.offset);
    sites
}

/// Resolve one written dependency to a site index: dotted names
/// match package+short name; short names prefer the same package,
/// then the global (empty) package, then any site with that short
/// name (the asc-alone flattening the other checks here use).
#[must_use]
pub fn resolve_site(sites: &[DefSite], from_package: &str, dep: &str) -> Option<usize> {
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

struct Graph {
    keys: Vec<String>,
    successors: Vec<Vec<usize>>,
    in_degree: Vec<usize>,
}

impl Graph {
    fn ensure(&mut self, index: &mut HashMap<String, usize>, key: &str) -> usize {
        if let Some(&i) = index.get(key) {
            return i;
        }
        let i = self.keys.len();
        index.insert(key.to_string(), i);
        self.keys.push(key.to_string());
        self.successors.push(Vec::new());
        self.in_degree.push(0);
        i
    }

    /// Kahn visit order (`Algorithms.topologicalSort`): degree-0
    /// vertices queued by vertex id (first-appearance order),
    /// successors dequeued in edge-add order.
    fn visit_order(&self) -> Vec<usize> {
        let mut in_degree = self.in_degree.clone();
        let mut queue: VecDeque<usize> = (0..self.keys.len())
            .filter(|&i| in_degree[i] == 0)
            .collect();
        let mut order = Vec::new();
        while let Some(v) = queue.pop_front() {
            order.push(v);
            for &succ in &self.successors[v] {
                in_degree[succ] -= 1;
                if in_degree[succ] == 0 {
                    queue.push_back(succ);
                }
            }
        }
        order
    }
}

fn build_graph(sites: &[DefSite]) -> Graph {
    let mut graph = Graph {
        keys: Vec::new(),
        successors: Vec::new(),
        in_degree: Vec::new(),
    };
    let mut index: HashMap<String, usize> = HashMap::new();
    for site in sites {
        let head = graph.ensure(&mut index, &site.qualified);
        for dep in &site.deps {
            let dep_key = resolve_site(sites, &site.package, dep)
                .map_or_else(|| dep.clone(), |i| sites[i].qualified.clone());
            let tail = graph.ensure(&mut index, &dep_key);
            graph.successors[tail].push(head);
            graph.in_degree[head] += 1;
        }
    }
    graph
}

/// Site indices in topological visit order (the reference
/// evaluates `clsdefs` in `tsort` order): the last site of each
/// visited qualified name, external vertices dropped.
#[must_use]
pub fn topo_order(sites: &[DefSite]) -> Vec<usize> {
    let graph = build_graph(sites);
    let mut last: HashMap<&str, usize> = HashMap::new();
    for (i, site) in sites.iter().enumerate() {
        last.insert(site.qualified.as_str(), i);
    }
    graph
        .visit_order()
        .into_iter()
        .filter_map(|v| last.get(graph.keys[v].as_str()).copied())
        .collect()
}

/// Registration (`#1018`/`#1129`) + sort (`#1113`) rows for one
/// program's sites, anchored in `file` (the merged main program
/// for spliced includes: the reference reports those from the
/// main file, `Compiler.java:165-183`).
#[must_use]
pub fn registration_rows(sites: &[DefSite], file: &str, text: &str) -> Vec<DiagRow> {
    let mut rows = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut class_dup = false;
    for site in sites {
        if seen.insert(site.qualified.as_str()) {
            continue;
        }
        if site.is_interface {
            rows.push(
                DiagRow::new(
                    Some(1129),
                    format!("Duplicate interface definition: {}.", site.name),
                    file,
                    site.span,
                    &source_line(text, site.span.line),
                )
                .with_arg1(&site.name),
            );
        } else {
            class_dup = true;
            rows.push(
                DiagRow::new(
                    Some(1018),
                    format!("Duplicate class definition: {}.", site.name),
                    file,
                    site.span,
                    &source_line(text, site.span.line),
                )
                .with_arg1(&site.name),
            );
        }
    }
    if class_dup {
        return rows;
    }
    // Name-collapsed sort: the graph map keeps the last site per
    // qualified name; every other site of a visited name, and
    // every site of an unvisited (cyclic) name, is leftover.
    let in_tsort: HashSet<usize> = topo_order(sites).into_iter().collect();
    for (i, site) in sites.iter().enumerate() {
        if !in_tsort.contains(&i) {
            rows.push(
                DiagRow::new(
                    Some(1113),
                    format!("Circular type reference was detected in {}.", site.name),
                    file,
                    site.span,
                    &source_line(text, site.span.line),
                )
                .with_arg1(&site.name),
            );
        }
    }
    rows
}
