//! Implements-entry ordinal signal (public API only).

use flex_compiler_core::{
    CompilationUnit, CompilerContext, Workflow, fill_implements_entry_ordinals,
    implements_entry_ordinals, implements_interfaces,
};

fn unit(name: &str, defined: &[&str], interfaces: &[flex_ids::Symbol]) -> CompilationUnit {
    CompilationUnit {
        source_name: name.into(),
        unit_id: None,
        resolve_state: flex_compiler_core::UnitResolveState::default(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        bytes: None,
        defs: flex_compiler_core::Defs {
            list: defined
                .iter()
                .map(|d| {
                    flex_compiler_core::Definition::new(
                        flex_ids::QName::from_parts("", d),
                        flex_compiler_core::DefKind::DefinedClass,
                        None,
                    )
                })
                .collect(),
            ..flex_compiler_core::Defs::default()
        },
        deps: flex_compiler_core::Deps {
            implements: interfaces.to_vec(),
            ..flex_compiler_core::Deps::default()
        },
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        generated_text: None,
        diags: flex_compiler_core::Diags::default(),
        resource_bundle_history: Vec::new(),
        licensed_class_reqs: Vec::new(),
        resource_bundles: Vec::new(),
        assets: Vec::new(),
        embeds: Vec::new(),
        embed_classes: Vec::new(),
        mxml_components: Vec::new(),
        parse_probes: Vec::new(),
        file_private_rank: None,
        file_includes: Vec::new(),
        generated_kind: flex_compiler_core::GeneratedKind::None,
    }
}

#[test]
fn two_entry_implements_yields_ordinals_zero_and_one() {
    // `Impl implements IMid, IExtra`: the implements walk keeps both entries
    // in declaration order, so IMid is 0 and IExtra is 1.
    let src = "package { public interface IMid {} public interface IExtra {} \
               public class Impl implements IMid, IExtra {} }";
    let program = asc_frontend::parser::parse(src).expect("fixture must parse");
    let names = implements_interfaces(&program);
    assert_eq!(names, ["IMid", "IExtra"]);

    let ordinals = implements_entry_ordinals(&[unit("Impl.as", &[], &names)]);
    assert_eq!(
        ordinals.get(&flex_ids::Symbol::intern("IMid")),
        None,
        "first entry defaults to 0"
    );
    assert_eq!(ordinals.get(&flex_ids::Symbol::intern("IExtra")), Some(&1));

    let mut units = vec![
        unit("IMid.as", &["IMid"], &[]),
        unit("IExtra.as", &["IExtra"], &[]),
        unit("Impl.as", &[], &names),
    ];
    fill_implements_entry_ordinals(&mut units);
    assert_eq!(units[0].deps.implements_entry_ordinal, 0);
    assert_eq!(units[1].deps.implements_entry_ordinal, 1);
}

#[test]
fn single_implements_stays_zero() {
    let src = "package { public interface P {} public class Impl implements P {} }";
    let program = asc_frontend::parser::parse(src).expect("fixture must parse");
    let names = implements_interfaces(&program);
    assert_eq!(names, ["P"]);
    let mut units = vec![unit("P.as", &["P"], &[]), unit("Impl.as", &[], &names)];
    fill_implements_entry_ordinals(&mut units);
    assert_eq!(units[0].deps.implements_entry_ordinal, 0);
}
