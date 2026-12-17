// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS3 whole-SWF script export tests split
//! from `as3_script_exporter_test` for the
//! layout gate: pack files, duplicate-name
//! suffixes, single-file mode, threads
//! invariance, and dispatch emptiness.

use ffdec_lib::flash::exporters::script::as3_script_exporter::{
    export_action_script, export_action_script3,
};
use ffdec_lib::flash::exporters::settings::script_export_settings::ScriptExportSettings;

use super::as3_script_exporter_test::{
    doabc_tag, file_attributes_as3, fixture_abc, method_trait, script_with, swf_with_tags,
};

#[test]
fn threads_setting_does_not_change_output() {
    let abc = fixture_abc(vec![script_with(vec![
        method_trait(1, 1),
        method_trait(2, 2),
    ])]);
    let swf = swf_with_tags(&[file_attributes_as3(), doabc_tag(&abc)]);
    let run = |threads| {
        export_action_script(
            &swf,
            None,
            &ScriptExportSettings {
                threads,
                ..ScriptExportSettings::default()
            },
        )
    };
    assert_eq!(run(1), run(4), "threads=1 and threads=4 exports must match");
    assert!(!run(1).is_empty(), "packs exported");
}

#[test]
fn whole_swf_export_writes_pack_files() {
    let abc = fixture_abc(vec![script_with(vec![
        method_trait(1, 1),
        method_trait(2, 2),
    ])]);
    let swf = swf_with_tags(&[file_attributes_as3(), doabc_tag(&abc)]);
    assert!(swf.is_as3());
    let files = export_action_script(&swf, None, &ScriptExportSettings::default());
    let names: Vec<&str> = files.iter().map(|f| f.file_name.as_str()).collect();
    assert!(
        names.contains(&"pack/Foo.as"),
        "Foo pack file missing: {names:?}"
    );
    assert!(
        names.contains(&"pack/Main.as"),
        "Main pack file missing: {names:?}"
    );
    assert!(
        names.contains(&"script_0.as"),
        "tail pack file missing: {names:?}"
    );
    let foo = files
        .iter()
        .find(|f| f.file_name == "pack/Foo.as")
        .expect("Foo file");
    let text = String::from_utf8_lossy(&foo.data);
    assert!(text.contains("package pack"), "{text:?}");
    assert!(text.contains("function Foo"), "{text:?}");
}

#[test]
fn duplicate_export_names_get_numeric_suffix() {
    let abc = fixture_abc(vec![
        script_with(vec![method_trait(1, 1)]),
        script_with(vec![method_trait(1, 1)]),
    ]);
    let swf = swf_with_tags(&[file_attributes_as3(), doabc_tag(&abc)]);
    let files = export_action_script3(&swf, None, &ScriptExportSettings::default());
    let names: Vec<&str> = files.iter().map(|f| f.file_name.as_str()).collect();
    assert!(names.contains(&"pack/Foo.as"), "{names:?}");
    assert!(names.contains(&"pack/Foo_2.as"), "{names:?}");
}

#[test]
fn single_file_export_joins_packs() {
    let abc = fixture_abc(vec![script_with(vec![
        method_trait(1, 1),
        method_trait(2, 2),
    ])]);
    let swf = swf_with_tags(&[file_attributes_as3(), doabc_tag(&abc)]);
    let settings = ScriptExportSettings {
        single_file: true,
        ..ScriptExportSettings::default()
    };
    let files = export_action_script3(&swf, None, &settings);
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(files[0].file_name, "");
    let text = String::from_utf8_lossy(&files[0].data);
    assert!(text.contains("function Foo"), "{text:?}");
    assert!(text.contains("function Main"), "{text:?}");
}

#[test]
fn non_as3_swf_exports_nothing() {
    let swf = swf_with_tags(&[]);
    assert!(!swf.is_as3());
    let files = export_action_script(&swf, None, &ScriptExportSettings::default());
    assert!(files.is_empty(), "{files:?}");
}
