//! Implements-entry ordinal signal (public API only).

use ash_resolve::implements::{
    fill_implements_entry_ordinals, implements_entry_ordinals, implements_interfaces,
};
use ash_resolve::{CompilationUnit, CompilerContext, Workflow};

fn unit(name: &str, defined: &[&str], interfaces: &[ash_ids::Symbol]) -> CompilationUnit {
    CompilationUnit {
        source_name: name.into(),
        unit_id: None,
        resolve_state: ash_resolve::UnitResolveState::default(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        assets: ash_resolve::Assets::default(),
        defs: ash_resolve::Defs {
            list: defined
                .iter()
                .map(|d| {
                    ash_resolve::Definition::new(
                        ash_ids::QName::from_parts("", d),
                        ash_resolve::DefKind::DefinedClass,
                        None,
                    )
                })
                .collect(),
            ..ash_resolve::Defs::default()
        },
        deps: ash_resolve::Deps {
            implements: interfaces.to_vec(),
            ..ash_resolve::Deps::default()
        },
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        diags: ash_resolve::Diags::default(),
        mxml_components: Vec::new(),
        parse_probes: Vec::new(),
        file_private_rank: None,
        file_includes: Vec::new(),
        generated: ash_resolve::GeneratedArtifact::new(ash_resolve::GeneratedKind::None),
    }
}

#[test]
fn two_entry_implements_yields_ordinals_zero_and_one() {
    // `Impl implements IMid, IExtra`: the implements walk keeps both entries
    // in declaration order, so IMid is 0 and IExtra is 1.
    let src = "package { public interface IMid {} public interface IExtra {} \
               public class Impl implements IMid, IExtra {} }";
    let program = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let names = implements_interfaces(&program);
    assert_eq!(names, ["IMid", "IExtra"]);

    let ordinals = implements_entry_ordinals(&[unit("Impl.as", &[], &names)]);
    assert_eq!(
        ordinals.get(&ash_ids::Symbol::intern("IMid")),
        None,
        "first entry defaults to 0"
    );
    assert_eq!(ordinals.get(&ash_ids::Symbol::intern("IExtra")), Some(&1));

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
    let program = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let names = implements_interfaces(&program);
    assert_eq!(names, ["P"]);
    let mut units = vec![unit("P.as", &["P"], &[]), unit("Impl.as", &[], &names)];
    fill_implements_entry_ordinals(&mut units);
    assert_eq!(units[0].deps.implements_entry_ordinal, 0);
}
