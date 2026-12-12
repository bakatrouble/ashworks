//! `PreLink.CompiledAsAComponent` warning (`ls-v-mx-compiled-component`).

/// `PreLink.CompiledAsAComponent`: linked classes that extend an
/// Application class (or implement `IModule`) which the main definition
/// does not extend warn when directly referenced (here: forced via
/// `-includes` or used as a component tag in the target).
#[must_use]
pub(crate) fn compiled_component_warnings(
    target: &str,
    target_text: &str,
    includes: &[String],
) -> Vec<String> {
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
    let mut out = Vec::new();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(program) = asc_frontend::parser::parse(&text) else {
            continue;
        };
        for pkg in &program.packages {
            let package = pkg.name.clone().unwrap_or_default();
            for item in &pkg.items {
                let asc_frontend::ast::PackageItem::Stmt(stmt) = item else {
                    continue;
                };
                let asc_frontend::ast::Stmt::Class(c) = stmt.as_ref() else {
                    continue;
                };
                if (wanted.contains(&c.name) || target_text.contains(&format!("<{}", c.name)))
                    && c.name != main
                    && extends_application(c, &text)
                {
                    let qname = if package.is_empty() {
                        c.name.clone()
                    } else {
                        format!("{package}.{}", c.name)
                    };
                    out.push(format!(
                        "Warning: {qname} is a module or application that is directly referenced. This will cause {qname} and all of its dependencies to be linked in with {main}. Using an interface is the recommended practice to avoid this."
                    ));
                }
            }
        }
    }
    out
}

/// `extends Application` (mx/spark, qualified or imported bare) or
/// `implements IModule` on a class definition.
fn extends_application(c: &asc_frontend::ast::ClassDef, text: &str) -> bool {
    fn simple(s: &str) -> &str {
        s.rsplit(['.', ':']).next().unwrap_or(s)
    }
    if c.interfaces.iter().any(|i| simple(&i.base) == "IModule") {
        return true;
    }
    let Some(base) = &c.base else {
        return false;
    };
    let qualified = base.qualified();
    if simple(&qualified) != "Application" {
        return false;
    }
    qualified == "Application"
        && (text.contains("spark.components.Application")
            || text.contains("mx.core.Application")
            || text.contains("spark.components.*")
            || text.contains("mx.core.*"))
        || qualified == "mx.core.Application"
        || qualified == "spark.components.Application"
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
