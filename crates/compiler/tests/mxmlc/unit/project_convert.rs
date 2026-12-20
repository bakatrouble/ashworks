//! `--convert-config` converter tests: XML -> TOML mapping, layered
//! (replace/append) semantics, unsupported-element diagnostics, and
//! flat-XML vs converted-project compile equivalence at jobs 1/auto.

use std::path::{Path, PathBuf};

use flex_compiler::mxmlc::cli::project::parse_project_str;

use super::project_toml_run::{run_args, scratch};

const SAMPLE_XML: &str = "\
<flex-config>\n\
<target-player>27.0</target-player><swf-version>38</swf-version>\n\
<default-size><width>800</width><height>600</height></default-size>\n\
<default-frame-rate>30</default-frame-rate>\n\
<default-background-color>0x112233</default-background-color>\n\
<default-script-limits><max-recursion-depth>100</max-recursion-depth><max-execution-time>60</max-execution-time></default-script-limits>\n\
<use-network>false</use-network><warnings>true</warnings>\n\
<static-link-runtime-shared-libraries>false</static-link-runtime-shared-libraries>\n\
<runtime-shared-libraries><url>http://example.com/a.swf</url></runtime-shared-libraries>\n\
<externs><symbol>ExtClass</symbol></externs><includes><symbol>IncClass</symbol></includes>\n\
<frames><frame><label>extra</label><classname>Foo</classname><classname>Bar</classname></frame></frames>\n\
<compiler>\n\
<accessible>true</accessible><strict>false</strict><debug>true</debug><optimize>false</optimize>\n\
<show-actionscript-warnings>false</show-actionscript-warnings>\n\
<show-binding-warnings>false</show-binding-warnings>\n\
<show-deprecation-warnings>true</show-deprecation-warnings>\n\
<keep-generated-actionscript>true</keep-generated-actionscript>\n\
<locale><locale-element>en_US</locale-element><locale-element>de_DE</locale-element></locale>\n\
<source-path><path-element>src</path-element></source-path>\n\
<library-path><path-element>libs</path-element></library-path>\n\
<external-library-path><path-element>extlibs</path-element></external-library-path>\n\
<include-libraries><library>incl.swc</library></include-libraries>\n\
<theme><filename>themes/t.css</filename></theme>\n\
<namespaces><namespace><uri>http://example.com/ns</uri><manifest>manifest.xml</manifest></namespace></namespaces>\n\
<define><name>CONFIG::flag</name><value>true</value></define>\n\
<keep-as3-metadata><name>Bindable</name><name>Transient</name></keep-as3-metadata>\n\
</compiler></flex-config>\n";

fn convert(dir: &Path, args: &[&str]) -> (u8, String, String) {
    let mut owned: Vec<String> = args.iter().map(std::string::ToString::to_string).collect();
    for arg in &mut owned {
        *arg = arg.replace("{DIR}", &dir.to_string_lossy());
    }
    run_args(&owned)
}

pub(crate) fn converted(
    dir: &Path,
    xml_name: &str,
    xml: &str,
    extra: &[&str],
) -> (u8, String, String, PathBuf) {
    std::fs::write(dir.join(xml_name), xml).expect("write xml");
    let out = dir.join("ashworks.toml");
    let mut args = vec![
        format!("--convert-config={}", dir.join(xml_name).to_string_lossy()),
        format!("--output={}", out.to_string_lossy()),
    ];
    args.extend(extra.iter().map(std::string::ToString::to_string));
    let owned: Vec<String> = args;
    let (code, stdout, err) = run_args(&owned);
    (code, stdout, err, out)
}

fn assert_sample_compiler(c: &flex_compiler::mxmlc::cli::project::types::CompilerOptions) {
    assert_eq!(c.target_player.as_deref(), Some("27.0"));
    assert_eq!(c.swf_version, Some(38));
    assert_eq!(c.default_size, Some(vec![800, 600]));
    assert_eq!(c.default_frame_rate, Some(30));
    assert_eq!(c.default_background_color, Some(0x11_22_33));
    assert_eq!(c.default_script_limits, Some(vec![100, 60]));
    assert_eq!(c.use_network, Some(false));
    assert_eq!(c.warnings, Some(true));
    assert_eq!(c.static_link_runtime_shared_libraries, Some(false));
    assert_eq!(
        c.runtime_shared_libraries,
        vec!["http://example.com/a.swf".to_string()]
    );
}

fn assert_sample_compiler_paths(c: &flex_compiler::mxmlc::cli::project::types::CompilerOptions) {
    assert_eq!(c.externs, vec!["ExtClass".to_string()]);
    assert_eq!(c.includes, vec!["IncClass".to_string()]);
    assert_eq!(c.locale, vec!["en_US".to_string(), "de_DE".to_string()]);
    assert_eq!(c.source_path, vec!["src".to_string()]);
    assert_eq!(c.library_path, vec!["libs".to_string()]);
    assert_eq!(c.external_library_path, vec!["extlibs".to_string()]);
    assert_eq!(c.include_libraries, vec!["incl.swc".to_string()]);
    assert_eq!(c.theme, vec!["themes/t.css".to_string()]);
    assert_eq!(
        c.namespace,
        vec!["http://example.com/ns,manifest.xml".to_string()]
    );
    assert_eq!(c.defines, vec!["CONFIG::flag,true".to_string()]);
    assert_eq!(
        c.keep_as3_metadata,
        vec!["Bindable".to_string(), "Transient".to_string()]
    );
}

fn assert_sample_compiler_toggles(c: &flex_compiler::mxmlc::cli::project::types::CompilerOptions) {
    assert_eq!(c.accessible, Some(true));
    assert_eq!(c.strict, Some(false));
    assert_eq!(c.debug, Some(true));
    assert_eq!(c.show_deprecation_warnings, Some(true));
    assert_eq!(c.frames.len(), 1);
    assert_eq!(c.frames[0].label, "extra");
    assert_eq!(
        c.frames[0].classes,
        vec!["Foo".to_string(), "Bar".to_string()]
    );
}

#[test]
fn sample_xml_maps_to_toml_compiler_keys() {
    let dir = scratch("conv-sample");
    let previous = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&dir).expect("chdir scratch");
    let (code, _, err, out) = converted(
        &dir,
        "flex-config.xml",
        SAMPLE_XML,
        &["--convert-main=Main.as"],
    );
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(err.is_empty(), "stderr was: {err}");
    let text = std::fs::read_to_string(&out).expect("read toml");
    let file = parse_project_str(&text).expect("converted toml parses");
    assert_sample_compiler(&file.compiler);
    assert_sample_compiler_paths(&file.compiler);
    assert_sample_compiler_toggles(&file.compiler);
    assert_eq!(file.targets.len(), 1);
    assert_eq!(file.targets[0].main, "Main.as");
    // The converted defaults reach the driver argv unchanged.
    let targets = file.resolved_targets(&dir);
    let argv = flex_compiler::mxmlc::cli::project::compile_one_argv(&targets[0]);
    for want in [
        "--compiler.define=CONFIG::flag,true",
        "--default-background-color=1122867",
        "--frames.frame=extra,Foo,Bar",
    ] {
        assert!(argv.iter().any(|a| a == want), "missing {want} in {argv:?}");
    }
    assert!(
        argv.iter()
            .any(|a| a.starts_with("--compiler.include-libraries=") && a.ends_with("/incl.swc")),
        "include-libraries argv missing in {argv:?}"
    );
    std::env::set_current_dir(&previous).expect("restore cwd");
}

#[test]
fn layered_files_replace_unless_append() {
    let dir = scratch("conv-layer");
    std::fs::write(dir.join("a.xml"), SAMPLE_XML).expect("write a");
    let over = "<flex-config><target-player>32.0</target-player><compiler>\
<strict>true</strict><locale><locale-element>fr_FR</locale-element></locale>\
<source-path><path-element>other</path-element></source-path></compiler></flex-config>\n";
    std::fs::write(dir.join("b.xml"), over).expect("write b");
    let out = dir.join("ashworks.toml");
    let args = vec![
        format!("--convert-config={}", dir.join("a.xml").to_string_lossy()),
        format!("--convert-config={}", dir.join("b.xml").to_string_lossy()),
        format!("--output={}", out.to_string_lossy()),
    ];
    let (code, _, err) = run_args(&args);
    assert_eq!(code, 0, "stderr was: {err}");
    let file = parse_project_str(&std::fs::read_to_string(&out).expect("read")).expect("parse");
    assert_eq!(file.compiler.target_player.as_deref(), Some("32.0"));
    assert_eq!(file.compiler.strict, Some(true));
    assert_eq!(file.compiler.locale, vec!["fr_FR".to_string()]);
    assert_eq!(file.compiler.source_path, vec!["other".to_string()]);

    // append="true": lists concatenate (locale new-first, like cfgLocale).
    let over_append = "<flex-config><compiler>\
<locale append=\"true\"><locale-element>fr_FR</locale-element></locale>\
<source-path append=\"true\"><path-element>other</path-element></source-path>\
</compiler></flex-config>\n";
    std::fs::write(dir.join("c.xml"), over_append).expect("write c");
    let args = vec![
        format!("--convert-config={}", dir.join("a.xml").to_string_lossy()),
        format!("--convert-config={}", dir.join("c.xml").to_string_lossy()),
        format!("--output={}", out.to_string_lossy()),
    ];
    let (code, _, err) = run_args(&args);
    assert_eq!(code, 0, "stderr was: {err}");
    let file = parse_project_str(&std::fs::read_to_string(&out).expect("read")).expect("parse");
    assert_eq!(
        file.compiler.locale,
        vec![
            "fr_FR".to_string(),
            "en_US".to_string(),
            "de_DE".to_string()
        ]
    );
    assert_eq!(
        file.compiler.source_path,
        vec!["src".to_string(), "other".to_string()]
    );
}

#[test]
fn unsupported_elements_warn_by_name_and_bad_values_error() {
    let dir = scratch("conv-unsupported");
    let xml = "<flex-config><compiler><fonts><max-cached-fonts>20</max-cached-fonts></fonts>\
<warn-bad-nan-comparison>true</warn-bad-nan-comparison><bogus-thing>x</bogus-thing>\
<as3>true</as3></compiler><metadata><title>T</title></metadata></flex-config>\n";
    let (code, _, err, out) = converted(&dir, "flex-config.xml", xml, &[]);
    assert_eq!(code, 0, "stderr was: {err}");
    for name in [
        "compiler.fonts",
        "compiler.warn-bad-nan-comparison",
        "compiler.bogus-thing",
        "compiler.as3",
        "metadata",
    ] {
        assert!(
            err.contains(&format!("unsupported configuration variable '{name}'")),
            "missing {name} in: {err}"
        );
    }
    let text = std::fs::read_to_string(&out).expect("toml still written");
    assert!(parse_project_str(&text).expect("parse").targets.is_empty());

    // Malformed supported values are hard errors naming the variable,
    // and no output file is written.
    let bad = "<flex-config><compiler><strict>yes</strict></compiler></flex-config>\n";
    std::fs::remove_file(&out).expect("remove first toml");
    let (code, _, err, _) = converted(&dir, "bad.xml", bad, &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("compiler.strict"), "stderr was: {err}");
    assert!(
        err.contains("requires 'true' or 'false'"),
        "stderr was: {err}"
    );
    assert!(!out.is_file(), "failed conversion must not write output");

    // Duplicate scalar in one file is an error (IllegalMultipleSet).
    let dup = "<flex-config><compiler><strict>true</strict><strict>false</strict></compiler></flex-config>\n";
    let (code, _, err, _) = converted(&dir, "dup.xml", dup, &[]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("configuration variable 'compiler.strict' must only be set once"),
        "stderr was: {err}"
    );
}

#[test]
fn defaults_only_output_omission_and_kind_guard() {
    let dir = scratch("conv-defaults");
    let xml = "<flex-config><output>out.swf</output><compiler><debug>true</debug></compiler></flex-config>\n";
    let (code, _, err, out) = converted(&dir, "flex-config.xml", xml, &[]);
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(
        err.contains("configuration variable 'output'"),
        "stderr was: {err}"
    );
    let file = parse_project_str(&std::fs::read_to_string(&out).expect("read")).expect("parse");
    assert!(file.targets.is_empty());
    assert_eq!(file.compiler.debug, Some(true));

    // --convert-kind without any main source is a usage error.
    let (code, _, err, _) = converted(&dir, "flex-config.xml", xml, &["--convert-kind=library"]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("--convert-kind requires a target main source"),
        "stderr was: {err}"
    );
}

#[test]
fn missing_input_and_flag_combinations_error() {
    let dir = scratch("conv-missing");
    let (code, out, err) = convert(&dir, &["--convert-config={DIR}/nope.xml"]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("unable to open"), "stderr was: {err}");
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "stdout was: {out}"
    );

    std::fs::write(dir.join("flex-config.xml"), "<flex-config/>\n").expect("write");
    let (code, _, err) = convert(
        &dir,
        &[
            "--convert-config={DIR}/flex-config.xml",
            "--project={DIR}/ashworks.toml",
        ],
    );
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("--convert-config may not be combined with '--project'"),
        "stderr was: {err}"
    );

    let (code, _, err) = convert(&dir, &["--convert-config={DIR}/flex-config.xml", "Main.as"]);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("may not be combined with file-spec"),
        "stderr was: {err}"
    );
}

#[test]
fn stdout_mode_and_cross_directory_rebase() {
    let dir = scratch("conv-stdout");
    let cfgdir = dir.join("cfg");
    std::fs::create_dir_all(&cfgdir).expect("cfg dir");
    std::fs::write(
        cfgdir.join("flex-config.xml"),
        "<flex-config><compiler><source-path><path-element>src</path-element></source-path>\
<library-path><path-element>../libs</path-element></library-path></compiler></flex-config>\n",
    )
    .expect("write xml");
    let previous = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&dir).expect("chdir scratch");
    let (code, out, err) = convert(
        &dir,
        &[&format!(
            "--convert-config={}",
            cfgdir.join("flex-config.xml").to_string_lossy()
        )],
    );
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(
        out.starts_with("# ashworks.toml generated"),
        "stdout was: {out}"
    );
    let file = parse_project_str(&out).expect("stdout toml parses");
    // Rebased against cwd (the stdout base): cfg/src and libs.
    assert_eq!(file.compiler.source_path, vec!["cfg/src".to_string()]);
    assert_eq!(file.compiler.library_path, vec!["libs".to_string()]);
    std::env::set_current_dir(&previous).expect("restore cwd");
}
