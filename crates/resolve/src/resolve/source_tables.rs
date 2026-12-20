//! Source-unit resolution tables: parse + resolve one source
//! unit alone and view its classes/interfaces through the
//! [`ClassView`] facade (split from `abc_tables` for the layout cap).

use ash_asc_semantics::typed::{ClassView, SharedTables};

/// Facade [`ClassView`] for one resolved package-table entry
/// (interface entries carry their extended interfaces as
/// `interfaces` and no base).
fn class_view_of(
    info: &ash_asc_semantics::semantics::ItemInfo,
    is_interface: bool,
    partial_traits: bool,
) -> ClassView {
    let qualified = |tys: &[ash_asc_parser::ast::TypeRef]| {
        tys.iter()
            .map(ash_asc_parser::ast::TypeRef::qualified)
            .collect::<Vec<_>>()
    };
    ClassView {
        qname: info.fqname.clone(),
        base: (!is_interface)
            .then(|| {
                info.base
                    .as_ref()
                    .map(ash_asc_parser::ast::TypeRef::qualified)
            })
            .flatten(),
        interfaces: if is_interface {
            qualified(&info.bases)
        } else {
            qualified(&info.interfaces)
        },
        members: info.sorted_member_names(),
        member_details: info.member_details.clone(),
        is_interface,
        is_final: info.is_final,
        is_dynamic: info.is_dynamic,
        partial_traits,
    }
}

/// Parse + resolve one source unit alone and view its classes/interfaces.
pub(super) fn parse_source_tables(location: &str, canonical: &str) -> Option<SharedTables> {
    // Synthesized `.mxml` views are partial (script/id surface only).
    let partial_traits = location.to_ascii_lowercase().ends_with(".mxml");
    let text = if partial_traits {
        super::mxml_class::mxml_superclass(location, canonical)?.text
    } else {
        std::fs::read_to_string(location).ok()?
    };
    let program = ash_asc_parser::parser::parse(&text).ok()?;
    let mut resolver = ash_asc_semantics::semantics::Resolver::new();
    resolver.add_source(location, &program);
    let resolution = resolver.finish();
    let mut tables = SharedTables::new();
    for symbols in resolution.packages.values() {
        for info in symbols.classes.values() {
            tables.insert(class_view_of(info, false, partial_traits));
        }
        for info in symbols.interfaces.values() {
            tables.insert(class_view_of(info, true, partial_traits));
        }
    }
    Some(tables)
}
