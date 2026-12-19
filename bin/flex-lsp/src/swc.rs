//! SWC-backed symbols: the `flex-swc` member tables of the
//! libraries the client configured at `initialize`.
//!
//! Configuration is `initializationOptions.swcPaths`: an array
//! of `.swc` paths (absolute, or relative to `rootUri`/`rootPath`
//! when the client sent one). Paths load once at `initialize`,
//! in order, through the public `flex-swc` harvests
//! (`member_tables_from_swc` split instance/static tables plus
//! catalog defs); unreadable paths are skipped silently — the
//! protocol channel carries no log, and a bad path must never
//! kill the session. Later paths never shadow earlier defs
//! (`merge_member_tables` first-wins, catalogs likewise).
//!
//! What SWC data can honestly back:
//!
//! - Member completion on receivers typed as SWC types
//!   (instance traits for instance receivers, static traits for
//!   class-name receivers), walking supers then interfaces.
//! - Hover signatures for imported SWC types and for member
//!   accesses on SWC-typed receivers, rendered from trait
//!   data only (kind, return/slot base type, namespace kind).
//!   ABC traits carry no parameter lists, so method details
//!   show no parameters rather than inventing them.
//!
//! What it cannot back: definition jumps — catalogs carry no
//! source file/line for a def, so definition stays at the
//! importing file's import statement (the pre-SWC behavior).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use flex_swc::{LibraryMember, LibraryMemberKind, LibraryMemberTables};
use serde_json::Value;

use crate::documents::uri_to_path;

/// One SWC member offered to completion/hover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwcMember {
    /// Member name.
    pub name: String,
    /// LSP `CompletionItemKind` (method 2, field 5, property 10).
    pub kind: u32,
    /// Signature-shaped detail from trait data.
    pub detail: String,
}

/// Merged member tables + catalog defs over the configured SWCs.
#[derive(Debug, Default)]
pub struct SwcIndex {
    tables: LibraryMemberTables,
    defs: HashMap<String, String>,
}

impl SwcIndex {
    /// Load the SWCs named by `initializationOptions.swcPaths`
    /// in `initialize` params (relative paths resolve against
    /// `rootUri`, else `rootPath`, else the process CWD).
    #[must_use]
    pub fn load(params: &Value) -> Self {
        let mut index = Self::default();
        let Some(paths) = params
            .get("initializationOptions")
            .and_then(|opts| opts.get("swcPaths"))
            .and_then(Value::as_array)
        else {
            return index;
        };
        let base = root_base(params);
        for entry in paths {
            let Some(raw) = entry.as_str() else {
                continue;
            };
            let path = resolve_path(raw, base.as_deref());
            index.load_one(&path);
        }
        index
    }

    /// Load one SWC (silently skipped when it cannot be read).
    fn load_one(&mut self, path: &Path) {
        if let Ok(archive) = flex_swc::SwcArchive::open(path)
            && let Ok(catalog) = archive.parse_catalog()
        {
            for library in catalog.libraries.values() {
                for script in &library.scripts {
                    for def in &script.defs {
                        self.defs
                            .entry(flex_ids::QName::parse_any(def).dotted().to_string())
                            .or_insert_with(|| path.to_string_lossy().into_owned());
                    }
                }
            }
        }
        if let Ok(tables) = flex_swc::member_tables_from_swc(path) {
            flex_swc::merge_member_tables(&mut self.tables, tables);
        }
    }

    /// Whether anything was loaded (any catalog def or trait).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty() && self.tables.instance.is_empty() && self.tables.statics.is_empty()
    }

    /// Whether `dotted` names a type this index knows (catalog
    /// def, or traits harvested under that name).
    #[must_use]
    pub fn has_type(&self, dotted: &str) -> bool {
        let dotted = flex_ids::QName::parse_any(dotted).dotted().to_string();
        self.defs.contains_key(&dotted)
            || self.tables.instance.contains_key(&dotted)
            || self.tables.statics.contains_key(&dotted)
            || self.tables.interface_types.contains(&dotted)
    }

    /// Hover signature for a type: `class a.b.C extends D
    /// implements I` from the harvested edges (interfaces keep
    /// the `interface` keyword; an `Object` superclass and
    /// unknown interface candidates are omitted, never guessed).
    #[must_use]
    pub fn class_signature(&self, dotted: &str) -> Option<String> {
        let dotted = flex_ids::QName::parse_any(dotted).dotted().to_string();
        if !self.has_type(&dotted) {
            return None;
        }
        let keyword = if self.tables.interface_types.contains(&dotted) {
            "interface"
        } else {
            "class"
        };
        let mut out = format!("{keyword} {dotted}");
        if let Some(super_name) = self.tables.supers.get(&dotted)
            && super_name != "Object"
        {
            let _ = write!(out, " extends {super_name}");
        }
        let known: Vec<&String> =
            self.tables
                .interfaces
                .get(&dotted)
                .map_or_else(Vec::new, |candidates| {
                    candidates
                        .iter()
                        .filter(|candidate| self.has_type(candidate))
                        .collect()
                });
        if !known.is_empty() {
            let joined = known
                .iter()
                .map(|candidate| candidate.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let keyword = if keyword == "interface" {
                "extends"
            } else {
                "implements"
            };
            let _ = write!(out, " {keyword} {joined}");
        }
        Some(out)
    }

    /// Members of `dotted` for completion: own traits first
    /// (names sorted), then the superclass chain, then
    /// interfaces — most-derived wins per name, `private`
    /// traits excluded (the cursor is never inside an SWC
    /// type), statics only when `statics` is set.
    #[must_use]
    pub fn members(&self, dotted: &str, statics: bool) -> Vec<SwcMember> {
        let mut out = Vec::new();
        let mut seen_names: HashSet<String> = HashSet::new();
        for class in self.chain(&flex_ids::QName::parse_any(dotted).dotted().to_string()) {
            let map = if statics {
                &self.tables.statics
            } else {
                &self.tables.instance
            };
            let Some(traits) = map.get(&class) else {
                continue;
            };
            let mut names: Vec<&String> = traits.keys().collect();
            names.sort();
            for name in names {
                if traits[name].namespace_kind == PRIVATE_NS || !seen_names.insert(name.clone()) {
                    continue;
                }
                out.push(render_member(name, &traits[name]));
            }
        }
        out
    }

    /// One member by name (hover), searched instance traits
    /// first, then static traits, along the same chain
    /// [`Self::members`] walks. Private traits resolve here
    /// too: hover explains the accessed symbol even where the
    /// access itself is an error.
    #[must_use]
    pub fn member(&self, dotted: &str, name: &str) -> Option<SwcMember> {
        for class in self.chain(&flex_ids::QName::parse_any(dotted).dotted().to_string()) {
            for map in [&self.tables.instance, &self.tables.statics] {
                if let Some(trait_) = map.get(&class).and_then(|traits| traits.get(name)) {
                    return Some(render_member(name, trait_));
                }
            }
        }
        None
    }

    /// `dotted`, its superclass chain (each followed by its
    /// interfaces, transitively, cycle-guarded) — the listing
    /// order member completion uses for open-document types.
    fn chain(&self, dotted: &str) -> Vec<String> {
        let mut order = Vec::new();
        let mut visited: HashSet<String> = HashSet::new();
        let mut stack: Vec<String> = vec![dotted.to_string()];
        while let Some(current) = stack.pop() {
            if !visited.insert(current.clone()) {
                continue;
            }
            order.push(current.clone());
            if let Some(ifaces) = self.tables.interfaces.get(&current) {
                for iface in ifaces.iter().rev() {
                    if !visited.contains(iface) {
                        stack.push(iface.clone());
                    }
                }
            }
            if let Some(super_name) = self.tables.supers.get(&current)
                && !visited.contains(super_name)
            {
                stack.push(super_name.clone());
            }
        }
        order
    }
}

/// AVM2 namespace kind byte of a `private` trait name.
const PRIVATE_NS: u8 = 0x05;

/// Render one harvested trait as a completion/hover member.
fn render_member(name: &str, member: &LibraryMember) -> SwcMember {
    let vis = visibility_prefix(member);
    let ret = (member.return_type != "*").then(|| format!(": {}", member.return_type));
    let ret = ret.as_deref().unwrap_or_default();
    let (kind, detail) = match member.kind {
        LibraryMemberKind::Method => (2, format!("{vis}function {name}(){ret}")),
        LibraryMemberKind::Getter => (10, format!("{vis}get {name}{ret}")),
        LibraryMemberKind::Setter => (10, format!("{vis}set {name}")),
        LibraryMemberKind::Field => (5, format!("{vis}var {name}{ret}")),
    };
    SwcMember {
        name: name.to_string(),
        kind,
        detail,
    }
}

/// Access prefix from a trait name's namespace kind byte
/// (`0x16` public package, `0x18` protected, `0x17` internal,
/// `0x05` private, custom namespaces by their URI). Trait
/// return types are base names only; nothing else is printed.
fn visibility_prefix(member: &LibraryMember) -> String {
    match member.namespace_kind {
        0x16 => "public ".to_string(),
        0x18 => "protected ".to_string(),
        PRIVATE_NS => "private ".to_string(),
        0x17 => "internal ".to_string(),
        _ if !member.namespace_uri.is_empty() => format!("{} ", member.namespace_uri),
        _ => String::new(),
    }
}

/// Dotted candidates for a printed/source type name in
/// `program`'s context, most specific first: the qualified
/// form as written, then exact imports of the short name,
/// then wildcard-imported packages, then the bare short name
/// (top-level types such as `String`). Callers pick the first
/// candidate [`SwcIndex::has_type`] knows.
#[must_use]
pub fn type_candidates(declared: &str, program: &asc_frontend::ast::Program) -> Vec<String> {
    let declared = declared.trim_end_matches('?');
    let short = declared.rsplit(['.', ':']).next().unwrap_or(declared);
    let mut out: Vec<String> = Vec::new();
    let mut push = |candidate: String| {
        if !out.contains(&candidate) {
            out.push(candidate);
        }
    };
    if declared.contains(['.', ':']) {
        push(declared.replace(':', "."));
    }
    let mut wildcards: Vec<String> = Vec::new();
    for package in &program.packages {
        for item in &package.items {
            let asc_frontend::ast::PackageItem::Import(import) = item else {
                continue;
            };
            if let Some(pkg) = import.path.wildcard_package() {
                wildcards.push(pkg.as_str().to_string());
            } else if import.path.name().map_or(false, |n| n.as_str() == short) {
                push(import.path.to_string());
            }
        }
    }
    for pkg in wildcards {
        push(format!("{pkg}.{short}"));
    }
    push(short.to_string());
    out
}

/// Directory relative `swcPaths` entries resolve against.
/// `pub(crate)` so project source paths resolve the same way.
pub(crate) fn root_base(params: &Value) -> Option<PathBuf> {
    if let Some(uri) = params.get("rootUri").and_then(Value::as_str) {
        let path = uri_to_path(uri);
        if !path.is_empty() && path != uri {
            return Some(PathBuf::from(path));
        }
    }
    params
        .get("rootPath")
        .and_then(Value::as_str)
        .map(PathBuf::from)
}

pub(crate) fn resolve_path(raw: &str, base: Option<&Path>) -> PathBuf {
    let path = Path::new(raw);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.map_or_else(|| path.to_path_buf(), |base| base.join(path))
    }
}
