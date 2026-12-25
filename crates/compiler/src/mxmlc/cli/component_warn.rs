//! `PreLink.CompiledAsAComponent` warning
//! (`flex2/tools/PreLink.java:281-300`, `checkForModuleOrApplication`).

use std::collections::HashMap;
use std::hash::BuildHasher;

use ash_asc_parser::ast::{PackageItem, Program, StmtKind};

/// Canonical QNames of the three triggers, from the Java `StandardDefs`:
/// `CLASS_APPLICATION` (StandardDefs.java:287), `CLASS_SPARK_APPLICATION`
/// (StandardDefs.java:296) and `mx.modules:IModule` (the modules package at
/// StandardDefs.java:990 plus `INTERFACE_IMODULE_NO_PACKAGE` at line 220).
const MX_CORE_APPLICATION: &str = "mx.core:Application";
const SPARK_APPLICATION: &str = "spark.components:Application";
const MX_MODULES: &str = "mx.modules";
const IMODULE: &str = "IModule";
/// Base-chain cycle guard, mirroring `setBaseClassInfo` (ClassInfo.java:243-249).
const CHAIN_LIMIT: usize = 64;

/// Inheritance facts for one class after import/package resolution — the
/// port's `ClassInfo`. Names are colon-form QNames, not source text.
#[derive(Clone, Debug, Default)]
pub struct ResolvedClass {
    /// Resolved colon QName of the class itself.
    pub name: String,
    /// Candidate resolved QNames of the `extends` type. A bare name can bind
    /// through an explicit import, any wildcard import, or the same package.
    pub bases: Vec<String>,
    /// Candidate resolved QNames of each `implements` type.
    pub interfaces: Vec<String>,
}

/// `PreLink.checkForModuleOrApplication` (PreLink.java:281-305): a class is a
/// module or application when it implements `mx.modules:IModule` or extends
/// `mx.core:Application` / `spark.components:Application` (PreLink.java:286-291).
/// Both queries walk the base-class chain (ClassInfo.java:217-239), so a
/// subclass of an Application is covered too.
#[must_use]
pub fn is_module_or_application<S: BuildHasher>(
    class: &ResolvedClass,
    classes: &HashMap<String, ResolvedClass, S>,
) -> bool {
    chain_has(&class.name, MX_CORE_APPLICATION, classes)
        || chain_has(&class.name, SPARK_APPLICATION, classes)
        || chain_implements(&class.name, MX_MODULES, IMODULE, classes)
}

/// `ClassInfo.extendsClass(String)` (ClassInfo.java:217-227): self or any base
/// up the chain equals `target`.
fn chain_has<S: BuildHasher>(
    name: &str,
    target: &str,
    classes: &HashMap<String, ResolvedClass, S>,
) -> bool {
    let mut cursor = name.to_string();
    for _ in 0..CHAIN_LIMIT {
        if cursor == target {
            return true;
        }
        let Some(info) = classes.get(&cursor) else {
            return false;
        };
        if info.bases.iter().any(|base| base == target) {
            return true;
        }
        let Some(next) = info.bases.iter().find(|base| classes.contains_key(*base)) else {
            return false;
        };
        cursor = next.clone();
    }
    false
}

/// `ClassInfo.implementsInterface(String, String)` (ClassInfo.java:229-239):
/// an interface declared on the class or on any base up the chain matches.
fn chain_implements<S: BuildHasher>(
    name: &str,
    namespace: &str,
    local: &str,
    classes: &HashMap<String, ResolvedClass, S>,
) -> bool {
    let mut cursor = name.to_string();
    for _ in 0..CHAIN_LIMIT {
        let Some(info) = classes.get(&cursor) else {
            return false;
        };
        for interface in &info.interfaces {
            let qname = ash_ids::QName::parse_any(interface);
            if qname.package().as_str() == namespace && qname.local().as_str() == local {
                return true;
            }
        }
        let Some(next) = info.bases.iter().find(|base| classes.contains_key(*base)) else {
            return false;
        };
        cursor = next.clone();
    }
    false
}

/// Bind a type name the way ASC binds an `extends`/`implements` name: dotted
/// names pass through; a bare name binds to an explicit import first, then to
/// each wildcard import, then to a same-package sibling. The candidate set is
/// what the reference resolves through its symbol table; colon form matches
/// `ClassInfo` QNames (`NameFormatter.toColon`).
fn resolve_candidates(name: &str, imports: &[String], package: Option<&str>) -> Vec<String> {
    let name = name.trim();
    if name.is_empty() || name.contains('*') {
        return Vec::new();
    }
    if name.contains('.') || name.contains(':') {
        return vec![ash_ids::QName::parse_any(name).colon().to_string()];
    }
    if let Some(import) = imports
        .iter()
        .find(|i| !i.contains('*') && i.rsplit('.').next() == Some(name))
    {
        return vec![ash_ids::QName::parse_any(import).colon().to_string()];
    }
    let mut out: Vec<String> = imports
        .iter()
        .filter_map(|i| i.strip_suffix(".*"))
        .map(|prefix| {
            ash_ids::QName::parse_any(&format!("{prefix}.{name}"))
                .colon()
                .to_string()
        })
        .collect();
    if let Some(package) = package.filter(|p| !p.is_empty()) {
        out.push(
            ash_ids::QName::parse_any(&format!("{package}.{name}"))
                .colon()
                .to_string(),
        );
    }
    out
}

/// Build the resolved class table from every parsed source unit.
fn resolved_classes(programs: &[Program]) -> HashMap<String, ResolvedClass> {
    let mut classes = HashMap::new();
    for program in programs {
        for pkg in &program.packages {
            let package = pkg.name.map_or_default(|s| s.to_string());
            let imports: Vec<String> = pkg
                .items
                .iter()
                .filter_map(|item| match item {
                    PackageItem::Import(import) => Some(import.path.to_string()),
                    PackageItem::Stmt(_) => None,
                })
                .collect();
            for item in &pkg.items {
                let PackageItem::Stmt(stmt) = item else {
                    continue;
                };
                let StmtKind::Class(class) = &stmt.as_ref().kind else {
                    continue;
                };
                let name = if package.is_empty() {
                    ash_ids::QName::parse_any(&class.name).colon().to_string()
                } else {
                    ash_ids::QName::parse_any(&format!("{package}.{}", class.name))
                        .colon()
                        .to_string()
                };
                let bases = class
                    .base
                    .iter()
                    .flat_map(|base| resolve_candidates(&base.head(), &imports, Some(&package)))
                    .collect();
                let interfaces = class
                    .interfaces
                    .iter()
                    .flat_map(|i| resolve_candidates(&i.head(), &imports, Some(&package)))
                    .collect();
                classes.insert(
                    name.clone(),
                    ResolvedClass {
                        name,
                        bases,
                        interfaces,
                    },
                );
            }
        }
    }
    classes
}

/// `CompiledAsAComponent` for linked classes that the main definition does
/// not extend: either forced through `-includes` or used as a component tag
/// in the target. The module/application decision uses resolved class facts
/// (see [`is_module_or_application`]), never source-text substrings.
use super::check_validate::ComponentWarningBlock;

#[must_use]
pub(crate) fn compiled_component_warnings(
    target: &str,
    target_text: &str,
    includes: &[String],
) -> Vec<ComponentWarningBlock> {
    let main = std::path::Path::new(target)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(target)
        .to_string();
    let mut wanted: Vec<String> = Vec::new();
    for value in includes {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                wanted.push(piece.rsplit(['.', ':']).next().unwrap_or(piece).to_string());
            }
        }
    }
    let root = std::path::Path::new(target)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(
            || std::path::PathBuf::from("."),
            std::path::Path::to_path_buf,
        );
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    collect_as_files(&root, 0, &mut files);
    files.sort();
    let mut programs: Vec<Program> = Vec::new();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Ok(program) = ash_asc_parser::parser::parse(&text) {
            programs.push(program);
        }
    }
    let classes = resolved_classes(&programs);
    let mut out = Vec::new();
    for program in &programs {
        for pkg in &program.packages {
            let package = pkg.name.map_or_default(|s| s.to_string());
            for item in &pkg.items {
                let PackageItem::Stmt(stmt) = item else {
                    continue;
                };
                let StmtKind::Class(class) = &stmt.as_ref().kind else {
                    continue;
                };
                if (wanted.iter().any(|w| w == class.name)
                    || target_text.contains(&format!("<{}", class.name)))
                    && class.name != main
                {
                    let key = if package.is_empty() {
                        ash_ids::QName::parse_any(&class.name).colon().to_string()
                    } else {
                        ash_ids::QName::parse_any(&format!("{package}.{}", class.name))
                            .colon()
                            .to_string()
                    };
                    if classes
                        .get(&key)
                        .is_some_and(|info| is_module_or_application(info, &classes))
                    {
                        let qname = if package.is_empty() {
                            class.name.to_string()
                        } else {
                            format!("{package}.{}", class.name)
                        };
                        let message = format!(
                            "{qname} is a module or application that is directly referenced. This will cause {qname} and all of its dependencies to be linked in with {main}. Using an interface is the recommended practice to avoid this."
                        );
                        out.push(ComponentWarningBlock::new(message));
                    }
                }
            }
        }
    }
    out
}

/// Recursively collect `.as` files under `dir` (depth-capped).
fn collect_as_files(dir: &std::path::Path, depth: u32, out: &mut Vec<std::path::PathBuf>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_as_files(&path, depth + 1, out);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("as"))
        {
            out.push(path);
        }
    }
}
