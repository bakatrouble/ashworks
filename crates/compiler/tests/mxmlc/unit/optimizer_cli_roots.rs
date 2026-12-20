//! Stage 5b optimizer CLI/link tests: SWF-root tree shaking
//! through `link_movie_reported` and the CLI compile pipeline
//! (positive removal, hazard/loader/unmerged blocks, malformed
//! fallback, gated Ruffle differential). Shared helpers live in
//! `optimizer_cli.rs`. See.

use std::collections::HashSet;

use ash_compiler::mxmlc::movie::link::{link_movie, link_movie_reported};

use super::optimizer_cli::{assert_all_verify, dead_inputs, doabcs};

/// Class local names defined in one ABC payload (test helper,
/// mirrors the abc-crate tree-shaking tests).
fn class_locals(bytes: &[u8]) -> Vec<String> {
    let abc = ash_abc_core::structured::decode_abc(bytes).expect("structured");
    abc.instances
        .iter()
        .map(|i| {
            let mn = &abc.pool.multinames[i.name as usize];
            let name_idx = match mn {
                ash_abc_core::constant_pool::Multiname::QName { name, .. }
                | ash_abc_core::constant_pool::Multiname::QNameA { name, .. }
                | ash_abc_core::constant_pool::Multiname::Multiname { name, .. }
                | ash_abc_core::constant_pool::Multiname::MultinameA { name, .. } => *name,
                other => panic!("unexpected class multiname {other:?}"),
            };
            String::from_utf8_lossy(&abc.pool.strings[name_idx as usize]).into_owned()
        })
        .collect()
}

pub(crate) fn swf_class_locals(swf: &[u8]) -> Vec<String> {
    doabcs(swf)
        .iter()
        .flat_map(|abc| class_locals(abc))
        .collect()
}

/// One public class per file (the frontend rejects more).
pub(crate) const SHAKE_TOP_SRC: &str = "package {\n\
public class Top {\n\
public function Top() { var u:Used = new Used(); u.hello(); }\n\
}\n\
}\n";
pub(crate) const SHAKE_USED_SRC: &str = "package {\n\
public class Used {\n\
public function Used() {}\n\
public function hello():String { return \"hi\"; }\n\
}\n\
}\n";

pub(crate) fn emit_abc(src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let mut em = ash_abc_emit::Emitter::new();
    em.set_omit_trace(false);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

pub(crate) const LINK_SHAKE_SRC: &str = "package {\n\
import flash.display.Sprite;\n\
public class ShakeDoc extends Sprite {\n\
public function ShakeDoc() { trace(\"start\"); var u:ShakeUsed = new ShakeUsed(); u.hello(); trace(\"end\"); }\n\
}\n\
public class ShakeUsed extends Sprite {\n\
public function ShakeUsed() {}\n\
public function hello():void { trace(\"used\"); }\n\
}\n\
public class ShakeUnused extends Sprite {\n\
public function ShakeUnused() { trace(\"UNUSED-RAN\"); }\n\
}\n\
}\n";

pub(crate) fn shake_config() -> ash_abc_core::OptimizeConfig {
    ash_abc_core::OptimizeConfig::only(ash_abc_core::OptimizePass::TreeShaking)
}

/// Stage 5b link-level positive: single-frame movie, one unit
/// defining document + used + unused classes. Tree shaking with
/// the extracted SWF roots (`ShakeDoc` document class) removes
/// `ShakeUnused` through the real `link_movie_reported`
/// pipeline; the report records the closed root supply and the
/// emitted SWF verifies with the document `SymbolClass` intact.
#[test]
fn link_tree_shaking_removes_under_swf_roots() {
    let units = vec![ash_linker::LinkUnit::new(
        "ShakeDoc.as",
        &["ShakeDoc"],
        emit_abc(LINK_SHAKE_SRC),
        true,
    )];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = ash_linker::FlexBootstrap::single_frame("ShakeDoc");
    let (on, reports) = link_movie_reported(dead_inputs(
        &units,
        &bootstrap,
        &reachable,
        Some(shake_config()),
    ))
    .expect("link shaken");
    assert_all_verify(&on);
    assert!(
        reports.iter().any(|r| r.classes_removed >= 1),
        "expected real removal: {reports:?}"
    );
    assert!(
        reports.iter().any(|r| {
            r.tree_shaking_roots
                == ash_abc_core::TreeShakeRoots::Closed(vec!["ShakeDoc".to_string()])
        }),
        "expected Closed([ShakeDoc]) supply: {reports:?}"
    );
    let locals = swf_class_locals(&on);
    assert!(
        locals.contains(&"ShakeDoc".to_string()),
        "locals: {locals:?}"
    );
    assert!(
        locals.contains(&"ShakeUsed".to_string()),
        "locals: {locals:?}"
    );
    assert!(
        !locals.contains(&"ShakeUnused".to_string()),
        "ShakeUnused must be removed: {locals:?}"
    );
    // Document-class SymbolClass (id 0) still binds ShakeDoc.
    let buf = swf::decompress_swf(on.as_slice()).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let bound: Vec<String> = movie
        .tags
        .iter()
        .flat_map(|tag| match tag {
            swf::Tag::SymbolClass(symbols) => symbols
                .iter()
                .map(|s| s.class_name.to_string_lossy(swf::UTF_8))
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        })
        .collect();
    assert!(
        bound.iter().any(|n| n == "ShakeDoc"),
        "SymbolClass must bind document class: {bound:?}"
    );
    // Off keeps every class (bytes differ by the removal).
    let off = link_movie(dead_inputs(&units, &bootstrap, &reachable, None)).expect("link off");
    assert_all_verify(&off);
    assert!(
        swf_class_locals(&off).contains(&"ShakeUnused".to_string()),
        "off keeps ShakeUnused"
    );
    // Idempotence at the movie level: re-linking the shaken ABC
    // under the same bootstrap removes nothing more.
    let shaken_abcs = doabcs(&on);
    let units2 = vec![ash_linker::LinkUnit::new(
        "ShakeDoc.as",
        &["ShakeDoc"],
        shaken_abcs[0].clone(),
        true,
    )];
    let (again, reports2) = link_movie_reported(dead_inputs(
        &units2,
        &bootstrap,
        &reachable,
        Some(shake_config()),
    ))
    .expect("relink");
    assert_all_verify(&again);
    assert!(
        reports2.iter().all(|r| r.classes_removed == 0),
        "second run must remove 0: {reports2:?}"
    );
}

/// Stage 5b link-level hazard block: `getDefinitionByName` in
/// the document class is a stage 5 whole-file hazard — roots
/// are passed (Closed supply recorded) but removal declines
/// with the lookup reason and ABC bytes equal the off link.
#[test]
fn link_tree_shaking_hazard_blocks_with_reason() {
    let src = "package {\n\
import flash.display.Sprite;\n\
import flash.utils.getDefinitionByName;\n\
public class HazDoc extends Sprite {\n\
public function HazDoc() { trace(getDefinitionByName(\"HazUnused\")); }\n\
}\n\
public class HazUnused extends Sprite {\n\
public function HazUnused() {}\n\
}\n\
}\n";
    let units = vec![ash_linker::LinkUnit::new(
        "HazDoc.as",
        &["HazDoc"],
        emit_abc(src),
        true,
    )];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = ash_linker::FlexBootstrap::single_frame("HazDoc");
    let (on, reports) = link_movie_reported(dead_inputs(
        &units,
        &bootstrap,
        &reachable,
        Some(shake_config()),
    ))
    .expect("link hazard");
    assert_all_verify(&on);
    assert!(
        reports.iter().all(|r| r.classes_removed == 0),
        "hazard must block removal: {reports:?}"
    );
    assert!(
        reports.iter().any(|r| {
            r.tree_shaking_roots == ash_abc_core::TreeShakeRoots::Closed(vec!["HazDoc".to_string()])
        }),
        "roots were passed: {reports:?}"
    );
    assert!(
        reports.iter().any(|r| {
            r.skipped
                .iter()
                .any(|s| s.to_string().contains("dynamic definition lookup"))
        }),
        "expected lookup skip reason: {reports:?}"
    );
    let off = link_movie(dead_inputs(&units, &bootstrap, &reachable, None)).expect("link off");
    assert_eq!(
        doabcs(&on),
        doabcs(&off),
        "hazard-blocked ABC bytes equal unoptimized link"
    );
}

/// Stage 5b link-level blocked shape: a preloaded (loader-frame)
/// movie is not a closed world — the generated loader lives in
/// a separate ABC unit — so tree shaking records the loader
/// not-closed reason on every unit and removes nothing.
#[test]
fn link_tree_shaking_loader_shape_blocks() {
    let units = vec![ash_linker::LinkUnit::new(
        "ShakeDoc.as",
        &["ShakeDoc"],
        emit_abc(LINK_SHAKE_SRC),
        true,
    )];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = ash_linker::FlexBootstrap::preloaded("ShakeDoc", "ShakeLoader");
    let (on, reports) = link_movie_reported(dead_inputs(
        &units,
        &bootstrap,
        &reachable,
        Some(shake_config()),
    ))
    .expect("link preloaded");
    assert_all_verify(&on);
    assert!(
        reports.iter().all(|r| r.classes_removed == 0),
        "loader shape must not remove: {reports:?}"
    );
    assert!(
        !reports.is_empty()
            && reports.iter().all(|r| {
                r.tree_shaking_roots
                    == ash_abc_core::TreeShakeRoots::NotClosed(
                        ash_abc_core::optimizer::reach::SKIP_NOT_CLOSED_LOADER,
                    )
            }),
        "expected NotClosed(loader) on every unit: {reports:?}"
    );
    assert!(
        swf_class_locals(&on).contains(&"ShakeUnused".to_string()),
        "ShakeUnused kept in loader shape"
    );
    let off = link_movie(dead_inputs(&units, &bootstrap, &reachable, None)).expect("link off");
    assert_eq!(doabcs(&on), doabcs(&off), "blocked bytes equal off link");
}

/// Stage 5b link-level blocked shape: debug/unmerged mode emits
/// per-script ABC units, whose cross-unit references a
/// single-unit analysis cannot see — tree shaking records the
/// multiple-units reason and removes nothing.
#[test]
fn link_tree_shaking_unmerged_blocks() {
    let doc_src = "package {\n\
import flash.display.Sprite;\n\
public class ShakeDoc extends Sprite {\n\
public function ShakeDoc() { trace(\"start\"); }\n\
}\n\
}\n";
    let unused_src = "package {\n\
import flash.display.Sprite;\n\
public class ShakeUnused extends Sprite {\n\
public function ShakeUnused() { trace(\"UNUSED-RAN\"); }\n\
}\n\
}\n";
    let units = vec![
        ash_linker::LinkUnit::new("ShakeDoc.as", &["ShakeDoc"], emit_abc(doc_src), true),
        ash_linker::LinkUnit::new(
            "ShakeUnused.as",
            &["ShakeUnused"],
            emit_abc(unused_src),
            true,
        ),
    ];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = ash_linker::FlexBootstrap::single_frame("ShakeDoc");
    let mut inputs = dead_inputs(&units, &bootstrap, &reachable, Some(shake_config()));
    inputs.debug = true;
    let (on, reports) = link_movie_reported(inputs).expect("link unmerged");
    assert_all_verify(&on);
    assert!(
        reports.iter().all(|r| r.classes_removed == 0),
        "unmerged units must not remove: {reports:?}"
    );
    assert!(
        reports.iter().all(|r| {
            r.tree_shaking_roots
                == ash_abc_core::TreeShakeRoots::NotClosed(
                    ash_abc_core::optimizer::reach::SKIP_NOT_CLOSED_MULTI_UNIT,
                )
        }),
        "expected NotClosed(multi-unit) everywhere: {reports:?}"
    );
    assert!(
        reports.iter().any(|r| {
            r.skipped
                .iter()
                .any(|s| s.to_string().contains("multiple ABC units"))
        }),
        "expected multi-unit skip reason: {reports:?}"
    );
    assert!(
        swf_class_locals(&on).contains(&"ShakeUnused".to_string()),
        "ShakeUnused kept across units"
    );
}
