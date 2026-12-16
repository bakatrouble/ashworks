//! Short-class resolution for static-class watcher leaves and
//! evaluation-part statics: script imports (explicit + wildcard),
//! generated-file imports, then the document package.

use super::super::Codegen;

impl Codegen<'_> {
    /// Qualified class name for a short class segment: script
    /// imports (`import a.b.C;`, wildcard packages with a model
    /// hit), generated-file imports, then the document package.
    pub(super) fn short_class_qname(&self, short: &str) -> Option<String> {
        for qualified in self.script_import_qnames() {
            if qualified == short
                || qualified
                    .rsplit('.')
                    .next()
                    .is_some_and(|last| last == short)
            {
                return Some(qualified);
            }
        }
        for imp in &self.imports {
            if imp.rsplit('.').next().is_some_and(|last| last == short) {
                return Some(imp.clone());
            }
        }
        if !self.opts.package.is_empty() {
            let qualified = format!("{}.{}", self.opts.package, short);
            if self.class_known(&qualified) {
                return Some(qualified);
            }
        }
        // Wildcard script imports resolve through the model census.
        for package in self.script_wildcard_packages() {
            let qualified = format!("{package}.{short}");
            if self.class_known(&qualified) {
                return Some(qualified);
            }
        }
        None
    }

    fn class_known(&self, qualified: &str) -> bool {
        match self.opts.component_model.as_ref() {
            Some(model) => {
                model.class_exists(qualified) || model.component_info(qualified).is_some()
            }
            None => false,
        }
    }

    /// Explicit `import a.b.C;` targets in script bodies.
    fn script_import_qnames(&self) -> Vec<String> {
        let mut out = Vec::new();
        for script in &self.scripts {
            for stmt in script.split(';') {
                let t = stmt.trim();
                if let Some(rest) = t.strip_prefix("import ") {
                    let name = rest.trim().trim_end();
                    if !name.ends_with(".*") && !name.is_empty() {
                        out.push(name.to_string());
                    }
                }
            }
        }
        out
    }

    /// Wildcard `import a.b.*;` packages in script bodies.
    fn script_wildcard_packages(&self) -> Vec<String> {
        let mut out = Vec::new();
        for script in &self.scripts {
            for stmt in script.split(';') {
                let t = stmt.trim();
                if let Some(rest) = t.strip_prefix("import ")
                    && let Some(pkg) = rest.trim().strip_suffix(".*")
                {
                    out.push(pkg.to_string());
                }
            }
        }
        out
    }
}
