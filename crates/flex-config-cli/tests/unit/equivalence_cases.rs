//! The argv equivalence matrix: single-dash spellings, `=` forms,
//! space forms, repeatable/list vars, `--check`, diagnostics flags,
//! defaults, shorts, appends and rejection cases — each row must parse
//! identically (values) or reject identically under the current
//! `mxmlc-cli` `Args` and the unified definition.

use super::equivalence::assert_equiv;

#[test]
fn defaults_and_positionals() {
    assert_equiv(&[]);
    assert_equiv(&["Main.mxml"]);
    assert_equiv(&["--", "-weird.mxml"]);
    assert_equiv(&["--", "--locale", "a", "b"]);
}

#[test]
fn output_and_versions() {
    assert_equiv(&["-output=out.swf", "Main.mxml"]);
    assert_equiv(&["--output", "out.swf", "Main.mxml"]);
    assert_equiv(&["-o", "out.swf", "Main.mxml"]);
    assert_equiv(&["-o=out.swf", "Main.mxml"]);
    assert_equiv(&["-target-player", "27.0", "Main.mxml"]);
    assert_equiv(&["--target-player=27.0", "--swf-version=20", "Main.mxml"]);
    assert_equiv(&[
        "--dump-config=dump.xml",
        "--link-report=link.txt",
        "Main.mxml",
    ]);
    assert_equiv(&["--target=src/A.mxml=bin/A.swf", "--target=src/B.mxml"]);
}

#[test]
fn bool_toggles_bare_and_equals() {
    assert_equiv(&["--debug", "Main.mxml"]);
    assert_equiv(&["-debug=false", "Main.mxml"]);
    assert_equiv(&["-compiler.debug", "Main.mxml"]);
    assert_equiv(&["--compiler.optimize=true", "Main.mxml"]);
    assert_equiv(&["-strict=false", "-accessible", "Main.mxml"]);
    assert_equiv(&["--as3", "--es=false", "--warnings=false", "Main.mxml"]);
    assert_equiv(&["--benchmark", "--compiler.mobile=true", "Main.mxml"]);
    assert_equiv(&["-compiler.incremental", "--compiler.doc=false", "Main.mxml"]);
}

#[test]
fn check_and_diagnostics() {
    assert_equiv(&["--check", "Main.mxml"]);
    assert_equiv(&["--check=true", "Main.mxml"]);
    assert_equiv(&["--check=false", "Main.mxml"]);
    // Space form: `require_equals` keeps `false` a positional (both).
    assert_equiv(&["--check", "false", "Main.mxml"]);
    assert_equiv(&[
        "--diagnostics-format=json",
        "--diagnostics-output=out.json",
        "Main.mxml",
    ]);
    assert_equiv(&["-diagnostics-format=sarif", "Main.mxml"]);
    assert_equiv(&["--diagnostics-format=text", "Main.mxml"]);
}

#[test]
fn lists_repeatable_and_comma() {
    assert_equiv(&["--locale=en_US,ja_JP", "--locale=fr_FR", "Main.mxml"]);
    assert_equiv(&["-locale", "en_US", "Main.mxml"]);
    assert_equiv(&["-source-path=a,b", "-source-path", "c", "Main.mxml"]);
    assert_equiv(&["-compiler.source-path=x", "Main.mxml"]);
    assert_equiv(&["--source-path=", "Main.mxml"]);
    assert_equiv(&["--theme=t.css", "-theme", "u.css", "Main.mxml"]);
    assert_equiv(&["-namespace=u,m", "--namespace=u2,m2", "Main.mxml"]);
    assert_equiv(&["--externs=a.B,c.D", "--includes=E", "Main.mxml"]);
    assert_equiv(&[
        "-compiler.library-path=libs",
        "-l",
        "shortlibs",
        "Main.mxml",
    ]);
    assert_equiv(&["--compiler.external-library-path=ext", "Main.mxml"]);
    assert_equiv(&["--compiler.locale=ja_JP", "Main.mxml"]);
    assert_equiv(&["--compiler.keep-as3-metadata=A,B", "Main.mxml"]);
}

#[test]
fn invocation_flags() {
    assert_equiv(&["--version", "Main.mxml"]);
    assert_equiv(&["--help"]);
    assert_equiv(&["--help", "xyz"]);
    assert_equiv(&["-help", "xyz"]);
    assert_equiv(&["--flexlib=/opt/fx", "--configname=flex", "Main.mxml"]);
    assert_equiv(&["+flexlib=/opt/fx", "Main.mxml"]);
    assert_equiv(&["+flexlib", "/opt/fx", "Main.mxml"]);
    assert_equiv(&["+configname=air", "Main.mxml"]);
    assert_equiv(&["--load-config=a.xml", "--load-config=b.xml", "Main.mxml"]);
    assert_equiv(&["-load-config+=a.xml", "Main.mxml"]);
    assert_equiv(&["--project=flex.toml", "Main.mxml"]);
}

#[test]
fn movie_defaults_and_frames() {
    assert_equiv(&["--default-size", "800", "600", "Main.mxml"]);
    assert_equiv(&["--default-size=800,600", "Main.mxml"]);
    assert_equiv(&["-default-size=800,600", "Main.mxml"]);
    assert_equiv(&["--default-script-limits", "2000", "90", "Main.mxml"]);
    assert_equiv(&["-use-network=false", "--default-frame-rate=30", "Main.mxml"]);
    assert_equiv(&["--frames.frame=extra,Foo,Bar", "Main.mxml"]);
    assert_equiv(&["-default-background-color=0xFF0000", "Main.mxml"]);
}

#[test]
fn swc_rsl_and_optimizer() {
    assert_equiv(&["--runtime-shared-library-path=s.swc,u.swf", "Main.mxml"]);
    assert_equiv(&["--runtime-shared-libraries=u1,u2", "Main.mxml"]);
    assert_equiv(&["--static-link-runtime-shared-libraries=false", "Main.mxml"]);
    assert_equiv(&["--compiler.include-libraries=forced.swc", "Main.mxml"]);
    assert_equiv(&["--include-libraries=forced.swc", "Main.mxml"]);
    assert_equiv(&[
        "--include-resource-bundles=b1",
        "--resource-bundle-list=list.txt",
        "Main.mxml",
    ]);
    assert_equiv(&["--include-inheritance-dependencies-only", "Main.mxml"]);
    assert_equiv(&["--rsl-domain=s.swc,app", "Main.mxml"]);
    assert_equiv(&[
        "--optimizer.optimize=true",
        "--optimizer.passes=a,b",
        "Main.mxml",
    ]);
    assert_equiv(&["-optimizer.passes=nop-removal", "Main.mxml"]);
}

#[test]
fn dotted_separate_spellings_mirror() {
    // Slice 1 keeps both spellings as separate fields (identical
    // parse); merging happens in the `*_value` accessors.
    assert_equiv(&[
        "--keep",
        "--compiler.keep-generated-actionscript=true",
        "Main.mxml",
    ]);
    assert_equiv(&["--define=NS::x,1", "--compiler.define=NS::y,2", "Main.mxml"]);
    assert_equiv(&[
        "--metadata.title=Hi",
        "--compiler.context-root=/app",
        "Main.mxml",
    ]);
    assert_equiv(&["--tools-locale=en_US", "--projector=app.exe", "Main.mxml"]);
    assert_equiv(&[
        "--licenses.license=prod,ser",
        "--raw-metadata=<x/>",
        "Main.mxml",
    ]);
    assert_equiv(&["--compiler.mxml.compatibility-version=3.0.0", "Main.mxml"]);
    assert_equiv(&[
        "--show-actionscript-warnings=false",
        "--compiler.show-binding-warnings",
        "Main.mxml",
    ]);
    assert_equiv(&[
        "--show-deprecation-warnings=true",
        "--compiler.show-deprecation-warnings=false",
        "Main.mxml",
    ]);
}

#[test]
fn rejections_match() {
    assert_equiv(&["--nope=1", "Main.mxml"]);
    assert_equiv(&["--output=a", "--output=b", "Main.mxml"]);
    assert_equiv(&["--output"]);
    assert_equiv(&["--debug=maybe", "Main.mxml"]);
    assert_equiv(&["--diagnostics-format=yaml", "Main.mxml"]);
    // Documented quirks: normalized but still unknown (no such field
    // in either definition today).
    assert_equiv(&["-library-path=x", "Main.mxml"]);
    assert_equiv(&["-compiler.theme=x.css", "Main.mxml"]);
}
