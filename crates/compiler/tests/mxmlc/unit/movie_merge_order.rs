//! Merged-ABC script order for seed-unreached units: a superclass
//! tail-appended behind its subclass in driver order must still
//! merge first (class creation verifies the superclass exists).

use super::movie_assets::{link_inputs_with, reachable_of};
use ash_compiler::mxmlc::movie::link::link_movie;
use swf::avm2::types::ConstantPool;

/// Dotted names of a merged ABC's instances, in instance order.
fn merged_instance_names(bytes: &[u8]) -> Vec<String> {
    use swf::avm2::types::{Multiname, Namespace};
    fn str_at(pool: &ConstantPool, raw: u32) -> String {
        if raw == 0 {
            return String::new();
        }
        pool.strings
            .get(usize::try_from(raw - 1).expect("pool fits"))
            .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
    }
    let buf = swf::decompress_swf(bytes).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let mut names = Vec::new();
    for tag in &movie.tags {
        let swf::Tag::DoAbc2(abc) = tag else {
            continue;
        };
        let file = swf::avm2::read::Reader::new(abc.data)
            .read()
            .expect("abc must parse");
        // The optimized link merges to one blob; assert the first
        // frame ABC carries the order under test.
        if !names.is_empty() {
            break;
        }
        for inst in &file.instances {
            let at = usize::try_from(inst.name.0).expect("pool fits");
            let dotted = file
                .constant_pool
                .multinames
                .get(at.checked_sub(1).unwrap_or(usize::MAX))
                .and_then(|mn| match mn {
                    Multiname::QName { namespace, name } => {
                        let uri = file
                            .constant_pool
                            .namespaces
                            .get(
                                usize::try_from(namespace.0)
                                    .expect("pool fits")
                                    .checked_sub(1)
                                    .unwrap_or(usize::MAX),
                            )
                            .map_or_default(|ns| match ns {
                                Namespace::Package(uri)
                                | Namespace::Namespace(uri)
                                | Namespace::PackageInternal(uri)
                                | Namespace::Protected(uri)
                                | Namespace::StaticProtected(uri)
                                | Namespace::Explicit(uri)
                                | Namespace::Private(uri) => str_at(&file.constant_pool, uri.0),
                            });
                        let local = str_at(&file.constant_pool, name.0);
                        Some(if uri.is_empty() {
                            local
                        } else {
                            format!("{uri}.{local}")
                        })
                    }
                    _ => None,
                })
                .unwrap_or_default();
            names.push(dotted);
        }
    }
    names
}

#[test]
fn unreached_superclass_precedes_subclass_in_merged_abc() {
    // Linkage-only units the frame seeds never reach export in
    // driver order behind the visited segment; a superclass sitting
    // behind its subclass there must still merge first — class
    // creation verifies the superclass exists.
    let mut sub = ash_linker::LinkUnit::new(
        "Sub.as",
        &["com.example.Sub"],
        ash_resolve::abc_emit::emit_source_abc(
            "package com.example { public class Sub extends Base { public function Sub() { super(); } } }",
        )
        .expect("sub abc"),
        false,
    );
    sub.inherits = vec![ash_ids::QName::parse_any("com.example.Base")];
    let units = vec![
        ash_linker::LinkUnit::new("Test", &["Test"], ash_linker::minimal_abc_bytes(), true),
        sub,
        ash_linker::LinkUnit::new(
            "Base.as",
            &["com.example.Base"],
            ash_resolve::abc_emit::emit_source_abc(
                "package com.example { public class Base { public function Base() {} } }",
            )
            .expect("base abc"),
            false,
        ),
    ];
    let bootstrap = ash_linker::FlexBootstrap::single_frame("Test");
    let empty: &[ash_linker::FrameworkScript] = &[];
    let bytes = link_movie(link_inputs_with(
        &units,
        &bootstrap,
        empty,
        &reachable_of(&units),
    ))
    .expect("link");
    let names = merged_instance_names(&bytes);
    let base_at = names
        .iter()
        .position(|n| n == "com.example.Base")
        .unwrap_or_else(|| panic!("base instance merged (none in {names:?})"));
    let sub_at = names
        .iter()
        .position(|n| n == "com.example.Sub")
        .unwrap_or_else(|| panic!("sub instance merged (none in {names:?})"));
    assert!(
        base_at < sub_at,
        "superclass must precede subclass in merged ABC: {names:?}"
    );
}
