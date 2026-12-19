//! Semantics: `ClassHierarchy` over the resolver's own package
//! tables (split out of `core.rs` for the layout cap; behavior
//! unchanged).

use super::core::{Resolver, split_dotted};
use super::util::classes_and_interfaces;

impl crate::type_lattice::ClassHierarchy for Resolver {
    /// Direct superclass (printed form, dotted when qualified), if the
    /// class is known locally and declares one. Unknown means "no base" or
    /// "off-path" — callers stay conservative either way.
    fn base_of(&self, qname: &str) -> Option<String> {
        let dotted = qname.replace(':', ".");
        let (pkg, item) = split_dotted(&dotted)?;
        self.packages.get(pkg)?.classes.get(item)?.base.clone()
    }

    /// Implemented interfaces (classes) or extended interfaces
    /// (interfaces): Java `As3Class.isAssignableTo` recurses through
    /// `getInterfaceNames()` (`As3Class.java:450-481`).
    fn interfaces_of(&self, qname: &str) -> Vec<String> {
        let dotted = qname.replace(':', ".");
        let Some((pkg, item)) = split_dotted(&dotted) else {
            return Vec::new();
        };
        let Some(symbols) = self.packages.get(pkg) else {
            return Vec::new();
        };
        if let Some(class) = symbols.classes.get(item) {
            return class.interfaces.clone();
        }
        symbols
            .interfaces
            .get(item)
            .map_or_else(Vec::new, |iface| iface.bases.clone())
    }

    fn is_known(&self, qname: &str) -> bool {
        let dotted = qname.replace(':', ".");
        split_dotted(&dotted).is_some_and(|(pkg, item)| {
            self.packages
                .get(pkg)
                .is_some_and(|p| classes_and_interfaces(p, item).is_some())
        })
    }
}
