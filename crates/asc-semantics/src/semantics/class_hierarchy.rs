//! Semantics: `ClassHierarchy` over the resolver's own package
//! tables (split out of `core.rs` for the layout cap; behavior
//! unchanged).

use super::core::Resolver;
use super::util::classes_and_interfaces;
use ash_ids::QName;

impl crate::type_lattice::ClassHierarchy for Resolver {
    /// Direct superclass (printed form, dotted when qualified), if the
    /// class is known locally and declares one. Unknown means "no base" or
    /// "off-path" — callers stay conservative either way.
    fn base_of(&self, qname: &str) -> Option<String> {
        let qname = QName::try_parse_dotted(qname)?;
        self.packages
            .get(qname.package().as_str())?
            .classes
            .get(qname.local().as_str())?
            .base
            .as_ref()
            .map(ash_asc_parser::ast::TypeRef::qualified)
    }

    /// Implemented interfaces (classes) or extended interfaces
    /// (interfaces): Java `As3Class.isAssignableTo` recurses through
    /// `getInterfaceNames()` (`As3Class.java:450-481`).
    fn interfaces_of(&self, qname: &str) -> Vec<String> {
        let Some(qname) = QName::try_parse_dotted(qname) else {
            return Vec::new();
        };
        let Some(symbols) = self.packages.get(qname.package().as_str()) else {
            return Vec::new();
        };
        if let Some(class) = symbols.classes.get(qname.local().as_str()) {
            return class
                .interfaces
                .iter()
                .map(ash_asc_parser::ast::TypeRef::qualified)
                .collect();
        }
        symbols
            .interfaces
            .get(qname.local().as_str())
            .map_or_else(Vec::new, |iface| {
                iface
                    .bases
                    .iter()
                    .map(ash_asc_parser::ast::TypeRef::qualified)
                    .collect()
            })
    }

    fn is_known(&self, qname: &str) -> bool {
        QName::try_parse_dotted(qname).is_some_and(|qname| {
            self.packages
                .get(qname.package().as_str())
                .is_some_and(|p| classes_and_interfaces(p, qname.local().as_str()).is_some())
        })
    }
}
