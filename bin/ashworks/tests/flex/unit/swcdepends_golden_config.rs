//! Golden parity tests for the configuration surface:
//! help/version, argument forms, config-file layering and
//! errors, commit validations, `-dump-config`.

use super::swcdepends_golden_fixtures::{
    cleanup, compare, compare_all, compare_ran, reference_tool, run_port, run_tool, scratch,
    write_chain,
};

#[test]
fn golden_help_and_version() {
    let dir = scratch("help");
    write_chain(&dir);
    let arg_sets: Vec<Vec<&str>> = vec![
        vec!["-help"],
        vec!["-help", "list"],
        vec!["-help", "advanced", "list"],
        vec!["-help", "syntax"],
        vec!["-help", "advanced", "syntax"],
        vec!["-help", "dependency"],
        vec!["-help", "details", "dependency"],
        vec!["-help", "aliases", "list"],
        vec!["-help", "advanced", "aliases", "list"],
        vec!["-help", "minimum-supported-version"],
        vec!["-help", "compiler"],
        vec!["-help", "zzznomatchword"],
        vec!["-help", "["],
        vec!["-version"],
        vec!["--version"],
        vec!["-unknown-xyz"],
        vec!["somefile.as"],
        vec!["--"],
        vec!["-5"],
    ];
    for (args, ok) in arg_sets.iter().zip(compare_all(&arg_sets, &dir)) {
        assert!(ok, "args {args:?}");
    }
    cleanup(&dir);
}

#[test]
fn golden_arg_forms() {
    let dir = scratch("forms");
    write_chain(&dir);
    let arg_sets: Vec<Vec<&str>> = vec![
        vec![
            "-load-config",
            "empty.xml",
            "-compiler.library-path",
            "a.swc",
        ],
        vec!["--load-config=empty.xml", "--compiler.library-path=a.swc"],
        vec![
            "-load-config=empty.xml",
            "-compiler.library-path=a.swc",
            "-compiler.library-path+=b.swc",
        ],
        vec![
            "-load-config=empty.xml",
            "-compiler.library-path=a.swc",
            "-compiler.library-path=",
        ],
        vec!["-load-config=empty.xml", "-library-path=a.swc"],
        vec!["-load-config=empty.xml", "-l=a.swc"],
        vec![
            "-load-config=empty.xml",
            "+mydir=.",
            "-compiler.library-path=${mydir}/a.swc",
        ],
        vec![
            "-load-config=empty.xml",
            "+mydir",
            ".",
            "-compiler.library-path=${mydir}/a.swc",
        ],
        vec!["-load-config=empty.xml", "+lonely"],
        vec!["-load-config=empty.xml", "-"],
        vec![
            "-load-config=empty.xml",
            "-compiler.as3=true",
            "-compiler.as3=false",
        ],
    ];
    for (args, ok) in arg_sets.iter().zip(compare_all(&arg_sets, &dir)) {
        assert!(ok, "args {args:?}");
    }
    cleanup(&dir);
}

#[test]
fn golden_config_errors() {
    let dir = scratch("cfgerr");
    write_chain(&dir);
    let put = |name: &str, text: &str| {
        std::fs::write(dir.join(name), text).expect("config fixture");
    };
    put("bad1.xml", "<flex-config><compiler>");
    put("empty0.xml", "");
    put("wrong.xml", "<wrong-root></wrong-root>\n");
    put(
        "unk.xml",
        "<flex-config><bogus-var>x</bogus-var></flex-config>\n",
    );
    put(
        "badlib.xml",
        "<flex-config><compiler><library-path><path-element>/nope-x.swc</path-element></library-path></compiler></flex-config>\n",
    );
    put(
        "rsl.xml",
        "<flex-config><static-link-runtime-shared-libraries>true</static-link-runtime-shared-libraries></flex-config>\n",
    );
    let arg_sets: Vec<Vec<&str>> = vec![
        vec!["-load-config=bad1.xml"],
        vec!["-load-config=empty0.xml"],
        vec!["-load-config=wrong.xml"],
        vec!["-load-config=unk.xml"],
        vec!["-load-config=badlib.xml"],
        vec!["-load-config=nonexistent.xml"],
        vec!["-load-config=empty.xml", "-target-player=zz"],
        vec!["-load-config=empty.xml", "-target-player=8.0"],
        vec!["-load-config=empty.xml", "-compiler.define=zz,zz"],
        vec!["-load-config=empty.xml", "-frames.frame=onlylabel"],
        vec![
            "-load-config=empty.xml",
            "-compiler.namespaces.namespace=uri1",
        ],
        vec!["-load-config=empty.xml", "-default-size=0,0"],
        vec!["-load-config=empty.xml", "-default-script-limits=0,10"],
        vec!["-load-config=empty.xml", "-default-size=abc,10"],
        vec!["-load-config=empty.xml", "-compiler.as3=zz"],
        vec!["-load-config=empty.xml", "-tools-locale=zz_ZZ"],
        vec!["-load-config=empty.xml", "-compiler.es=true"],
        vec![
            "-load-config=empty.xml",
            "-compiler.as3=false",
            "-compiler.es=false",
        ],
        vec![
            "-load-config=empty.xml",
            "-compiler.es=true",
            "-compiler.as3=false",
        ],
        vec!["-load-config=empty.xml", "-compiler.fonts.flash-type=true"],
        vec![
            "-load-config=empty.xml",
            "-compiler.library-path=${nosuchtoken}",
        ],
        vec!["-load-config=empty.xml", "-compiler.library-path=${flexlib"],
        vec!["-load-config=empty.xml", "-compiler.source-path=/nope-dir"],
        vec!["-load-config=empty.xml", "-compiler.source-path=empty.xml"],
        vec!["-load-config=empty.xml", "-compiler.theme=/nope.css"],
        vec!["-load-config=empty.xml", "-compiler.services=/nope.xml"],
        vec![
            "-load-config=empty.xml",
            "-compiler.minimum-supported-version=2.0",
        ],
        vec![
            "-load-config=rsl.xml",
            "-compiler.library-path=a.swc",
            "-runtime-shared-library-path=b.swc,http://x/b.swf",
        ],
        vec![
            "-load-config=empty.xml",
            "-runtime-shared-library-path=b.swc",
        ],
        vec!["-load-config=empty.xml", "-file-specs=foo.as"],
    ];
    for (args, ok) in arg_sets.iter().zip(compare_all(&arg_sets, &dir)) {
        assert!(ok, "args {args:?}");
    }
    cleanup(&dir);
}

#[test]
fn golden_dump_config() {
    let Some(reference) = reference_tool() else {
        golden_harness::reference_sdk::log_reference_skip("swcdepends golden_dump_config");
        return;
    };
    let dir = scratch("dump");
    write_chain(&dir);
    for (tag, args) in [
        (
            "empty",
            vec!["-load-config=empty.xml", "-dump-config=dump.xml"],
        ),
        (
            "values",
            vec![
                "-load-config=empty.xml",
                "-compiler.library-path=a.swc",
                "-dependency.show-types",
                "-dump-config=dump.xml",
            ],
        ),
    ] {
        let args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
        let run = |tool: &std::path::Path| {
            let out = run_tool(tool, &args, &dir);
            let dump = std::fs::read_to_string(dir.join("dump.xml")).unwrap_or_default();
            let _ = std::fs::remove_file(dir.join("dump.xml"));
            (out, dump)
        };
        let (expected, expected_dump) = run(&reference);
        let actual_out = run_port(&args, &dir);
        let actual_dump = std::fs::read_to_string(dir.join("dump.xml")).unwrap_or_default();
        let _ = std::fs::remove_file(dir.join("dump.xml"));
        let actual = actual_out;
        assert_eq!(expected.code, actual.code, "{tag} exit");
        assert_eq!(expected.stdout, actual.stdout, "{tag} stdout");
        assert_eq!(expected.stderr, actual.stderr, "{tag} stderr");
        assert_eq!(expected_dump, actual_dump, "{tag} dump bytes");
    }
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-dump-config=/nonexistent-dir-xyz/dump.xml"
        ],
        &dir
    ));
    cleanup(&dir);
}

#[test]
fn golden_project_config_and_dirs() {
    let dir = scratch("proj");
    write_chain(&dir);
    std::fs::write(dir.join("foo.as"), "public class Foo{}\n").expect("foo.as");
    std::fs::write(
        dir.join("foo-config.xml"),
        "<flex-config><compiler><library-path><path-element>b.swc</path-element></library-path></compiler></flex-config>\n",
    )
    .expect("foo-config");
    // Side-effect asserts below depend on a real reference+port
    // run: when the reference is absent the compare skips (None)
    // and the whole dependent block skips too.
    let compared = compare_ran(
        &[
            "-load-config=empty.xml",
            "-file-specs=foo.as",
            "-compiler.library-path=a.swc",
        ],
        &dir,
    );
    let Some(ran) = compared else {
        cleanup(&dir);
        return;
    };
    assert!(ran, "file-specs compare");
    assert!(
        compare_ran(
            &[
                "-load-config=empty.xml",
                "-compiler.keep-generated-actionscript=true",
                "-compiler.library-path=a.swc",
            ],
            &dir,
        )
        .unwrap_or(false),
        "keep-generated-actionscript compare"
    );
    assert!(dir.join("generated").is_dir(), "generated dir created");
    let _ = std::fs::remove_dir_all(dir.join("generated"));
    assert!(
        compare_ran(
            &[
                "-load-config=empty.xml",
                "-compiler.keep-generated-signatures=true",
                "-compiler.library-path=a.swc",
            ],
            &dir,
        )
        .unwrap_or(false),
        "keep-generated-signatures compare"
    );
    assert!(
        dir.join("generated-signatures").is_dir(),
        "signatures dir created"
    );
    cleanup(&dir);
}
