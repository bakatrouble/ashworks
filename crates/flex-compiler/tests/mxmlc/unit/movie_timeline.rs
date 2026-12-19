//! §3 timeline registration/defs consumer tests (synthetic records).

use std::collections::HashSet;

use flex_compiler::mxmlc::movie::link::{MovieLinkInputs, link_movie};

use super::movie_link::link_inputs;

/// §3: synthetic timeline registration records move onto the app
/// frame as `SymbolClass` links + unmerged `DoAbc2`, with the
/// document class as the id-0 root (never an extra ABC).
#[test]
fn timeline_registration_records_emit_links_and_root() {
    use flex_linker::{DocumentRegistration, RegistrationRecord, SymbolRegistration};
    let abc = flex_compiler_core::abc_emit::emit_source_abc(
        "package { public class T { public function T() {} } }",
    )
    .expect("unit emits");
    let units = vec![flex_linker::LinkUnit::new("T", &["T"], abc, true)];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = flex_linker::FlexBootstrap::single_frame("T");
    let records = vec![
        RegistrationRecord::Symbol(SymbolRegistration {
            class_name: "Widget".to_string(),
            char_id: 101,
            abc: vec![0x10, 0x20],
        }),
        RegistrationRecord::Document(DocumentRegistration {
            class_name: "RegPkg_fla.MainTimeline".to_string(),
            char_id: 0,
            abc: vec![0x99, 0x88],
        }),
    ];
    let inputs = MovieLinkInputs {
        registration_records: &records,
        ..link_inputs(&units, &bootstrap, &reachable)
    };
    let bytes = link_movie(inputs).expect("link");
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let doabcs: Vec<String> = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DoAbc2(d) => Some(String::from_utf8_lossy(d.name.as_bytes()).into_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(doabcs, vec!["frame1", "Widget"]);
    let links: Vec<(u16, String)> = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::SymbolClass(s) => Some(
                s.iter()
                    .map(|l| {
                        (
                            l.id,
                            String::from_utf8_lossy(l.class_name.as_bytes()).into_owned(),
                        )
                    })
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(
        links,
        vec![
            (101, "Widget".to_string()),
            (0, "RegPkg_fla.MainTimeline".to_string()),
        ]
    );
}

/// §3 defs-tag staging: pre-staged `DefineSprite` ids enter the app
/// frame and match the `SymbolClassLink` of their symbol record.
#[test]
fn timeline_defs_tags_stage_with_matching_symbol_ids() {
    use flex_linker::{RegistrationRecord, SymbolRegistration};
    let abc = flex_compiler_core::abc_emit::emit_source_abc(
        "package { public class T { public function T() {} } }",
    )
    .expect("unit emits");
    let units = vec![flex_linker::LinkUnit::new("T", &["T"], abc, true)];
    let reachable: HashSet<String> = units.iter().map(|u| u.name.clone()).collect();
    let bootstrap = flex_linker::FlexBootstrap::single_frame("T");
    let records = vec![RegistrationRecord::Symbol(SymbolRegistration {
        class_name: "Widget".to_string(),
        char_id: 101,
        abc: vec![1, 2],
    })];
    let defs = vec![swf::Tag::DefineSprite(swf::Sprite {
        id: 101,
        num_frames: 1,
        tags: vec![],
    })];
    let inputs = MovieLinkInputs {
        registration_records: &records,
        defs_tags: defs,
        ..link_inputs(&units, &bootstrap, &reachable)
    };
    let bytes = link_movie(inputs).expect("link");
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let sprite_ids: Vec<u16> = movie
        .tags
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DefineSprite(s) => Some(s.id),
            _ => None,
        })
        .collect();
    assert!(
        sprite_ids.contains(&101),
        "DefineSprite 101 not staged: {sprite_ids:?}"
    );
    let symbol_id = movie.tags.iter().find_map(|tag| match tag {
        swf::Tag::SymbolClass(links) => links
            .iter()
            .find(|l| String::from_utf8_lossy(l.class_name.as_bytes()) == "Widget")
            .map(|l| l.id),
        _ => None,
    });
    assert_eq!(symbol_id, Some(101));
    let define_pos = movie
        .tags
        .iter()
        .position(|t| matches!(t, swf::Tag::DefineSprite(s) if s.id == 101))
        .unwrap();
    let symbol_pos = movie
        .tags
        .iter()
        .position(|t| matches!(t, swf::Tag::SymbolClass(_)))
        .unwrap();
    assert!(define_pos < symbol_pos, "defines must precede SymbolClass");
}
