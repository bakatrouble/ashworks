//! `--convert-config` end-to-end tests: flat-XML vs converted-project
//! compile equivalence (jobs 1/auto) and library-target routing.

use std::path::Path;

use flex_sdk_cli::mxmlc::cli::project::{compc_argv, parse_project_str};

use super::project_convert::converted;
use super::project_toml_run::{base_args, decompressed_diff_count, parse_swf, run_args, scratch};

fn swf_version(path: &Path) -> u8 {
    let bytes = std::fs::read(path).expect("read swf");
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
    swf::parse_swf(&buf).expect("parse").header.version()
}

#[test]
fn flat_xml_vs_converted_project_matches_at_jobs_1_and_auto() {
    let dir = scratch("conv-roundtrip");
    std::fs::create_dir_all(dir.join("src").join("helper")).expect("src dirs");
    std::fs::create_dir_all(dir.join("themes")).expect("themes");
    std::fs::create_dir_all(dir.join("libs")).expect("libs");
    std::fs::create_dir_all(dir.join("extlibs")).expect("extlibs");
    std::fs::write(dir.join("themes").join("t.css"), "").expect("theme");
    std::fs::write(
        dir.join("manifest.xml"),
        "<componentPackage></componentPackage>",
    )
    .expect("manifest");
    std::fs::write(
        dir.join("src").join("helper").join("Helper.as"),
        "package helper { public class Helper { public var value:int = 1; } }\n",
    )
    .expect("write Helper");
    std::fs::write(
        dir.join("Main.as"),
        "package { import flash.display.Sprite; import helper.Helper; public class Main extends Sprite { public function Main() { super(); var h:Helper = new Helper(); } } }\n",
    )
    .expect("write Main");
    let xml = "<flex-config>\n\
<target-player>27.0</target-player><swf-version>38</swf-version>\n\
<output>out.swf</output><file-specs><path-element>Main.as</path-element></file-specs>\n\
<default-size><width>800</width><height>600</height></default-size>\n\
<default-frame-rate>30</default-frame-rate><use-network>false</use-network>\n\
<compiler><strict>true</strict><debug>true</debug><accessible>true</accessible>\n\
<show-binding-warnings>false</show-binding-warnings>\n\
<locale><locale-element>en_US</locale-element></locale>\n\
<source-path><path-element>src</path-element></source-path>\n\
<library-path><path-element>libs</path-element></library-path>\n\
<theme><filename>themes/t.css</filename></theme>\n\
<namespaces><namespace><uri>http://example.com/ns</uri><manifest>manifest.xml</manifest></namespace></namespaces>\n\
</compiler></flex-config>\n";
    std::fs::write(dir.join("flex-config.xml"), xml).expect("write xml");

    let previous = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&dir).expect("chdir scratch");
    let (code, _, err, toml_path) = converted(&dir, "flex-config.xml", xml, &[]);
    assert_eq!(code, 0, "convert stderr was: {err}");
    let text = std::fs::read_to_string(&toml_path).expect("read toml");
    let file = parse_project_str(&text).expect("converted parses");
    assert_eq!(file.targets.len(), 1);
    assert_eq!(file.targets[0].main, "Main.as");
    assert_eq!(file.targets[0].output.as_deref(), Some("out.swf"));

    let out_swf = dir.join("out.swf");
    let main_abs = dir.join("Main.as").to_string_lossy().into_owned();
    let mut summaries = Vec::new();
    for jobs in ["1", "auto"] {
        // (a) flat XML config.
        let mut flat = base_args(&dir);
        flat.push(format!(
            "--load-config={}",
            dir.join("flex-config.xml").to_string_lossy()
        ));
        flat.push(format!("--jobs={jobs}"));
        flat.push(format!("--output={}", out_swf.to_string_lossy()));
        flat.push(main_abs.clone());
        let (code, _, err) = run_args(&flat);
        assert_eq!(code, 0, "flat jobs={jobs} stderr was: {err}");
        let (flat_buf, flat_summary) = parse_swf(&out_swf);
        let flat_err = err.clone();
        let flat_version = swf_version(&out_swf);

        // Control: flat-vs-flat decompressed diff (driver nondeterminism).
        let (code, _, err) = run_args(&flat);
        assert_eq!(code, 0, "control jobs={jobs} stderr was: {err}");
        let (control_buf, _) = parse_swf(&out_swf);

        // (b) converted project mode.
        let mut proj = base_args(&dir);
        proj.push(format!("--project={}", toml_path.to_string_lossy()));
        proj.push(format!("--jobs={jobs}"));
        let (code, _, err) = run_args(&proj);
        assert_eq!(code, 0, "project jobs={jobs} stderr was: {err}");
        let (proj_buf, proj_summary) = parse_swf(&out_swf);
        assert_eq!(flat_err, err, "stderr differs at jobs={jobs}");
        assert_eq!(proj_summary, flat_summary, "summary differs at jobs={jobs}");
        assert_eq!(
            swf_version(&out_swf),
            flat_version,
            "swf version differs at jobs={jobs}"
        );
        assert_eq!(proj_buf.len(), flat_buf.len());
        let proj_diffs = decompressed_diff_count(&proj_buf, &flat_buf);
        let control_diffs = decompressed_diff_count(&flat_buf, &control_buf);
        assert!(
            proj_diffs <= control_diffs.max(64),
            "jobs={jobs}: project-vs-flat diffs {proj_diffs}, control {control_diffs}"
        );
        summaries.push(proj_summary);
    }
    std::env::set_current_dir(&previous).expect("restore cwd");
    assert_eq!(summaries[0], (800, 600, 30.0, Some(false)));
}

#[test]
fn library_target_conversion_routes_to_compc() {
    let dir = scratch("conv-library");
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::create_dir_all(dir.join("bin")).expect("bin");
    std::fs::write(
        dir.join("src").join("Lib.as"),
        "package { public class Lib { public var value:int = 1; } }\n",
    )
    .expect("write Lib");
    let xml = "<flex-config><output>bin/Lib.swc</output><compiler>\
<debug>true</debug><source-path><path-element>src</path-element></source-path>\
</compiler></flex-config>\n";
    let previous = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&dir).expect("chdir scratch");
    let (code, _, err, toml_path) = converted(
        &dir,
        "flex-config.xml",
        xml,
        &["--convert-main=src/Lib.as", "--convert-kind=library"],
    );
    assert_eq!(code, 0, "stderr was: {err}");
    let file =
        parse_project_str(&std::fs::read_to_string(&toml_path).expect("read")).expect("parse");
    assert_eq!(file.targets.len(), 1);
    assert_eq!(file.targets[0].kind.as_str(), "library");
    assert_eq!(file.targets[0].main, "src/Lib.as");
    std::env::set_current_dir(&previous).expect("restore cwd");
    let targets = file.resolved_targets(&dir);
    let argv = compc_argv(&targets[0]);
    assert!(
        argv.iter().any(|a| a == "--include-classes=Lib"),
        "{argv:?}"
    );

    let mut cli = base_args(&dir);
    cli.push(format!("--project={}", toml_path.to_string_lossy()));
    let (code, _, err) = run_args(&cli);
    assert_eq!(code, 0, "library project stderr was: {err}");
    assert!(dir.join("bin").join("Lib.swc").is_file(), "swc written");
}
