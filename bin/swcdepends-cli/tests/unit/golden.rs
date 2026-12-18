//! Golden parity tests for the dependency dump against the
//! reference `bin/swcdepends` (harness in `fixtures`):
//! identical fixture SWCs through both tools; exit/stdout/
//! stderr compared byte-exactly (no masks — back-to-back
//! reference runs are deterministic for valid configs; the
//! only proven reference nondeterminism is commit-order for
//! multi-error configs, which these fixtures avoid).

use super::fixtures::{
    catalog_with, cleanup, compare, reference_tool, run_tool, scratch, script, sdk_home,
    write_catalog_swc, write_chain, write_swc,
};

#[test]
fn golden_chain_and_order() {
    let dir = scratch("chain");
    write_chain(&dir);
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=a.swc,b.swc,c.swc"
        ],
        &dir
    ));
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=c.swc,b.swc,a.swc"
        ],
        &dir
    ));
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=a.swc,a.swc,b.swc,c.swc"
        ],
        &dir
    ));
    cleanup(&dir);
}

#[test]
fn golden_show_externs_and_types() {
    let dir = scratch("externs");
    write_chain(&dir);
    let base = [
        "-load-config=empty.xml",
        "-compiler.library-path=a.swc,b.swc,c.swc",
    ];
    assert!(compare(
        &[&base[..], &["-dependency.show-external-classes"]].concat(),
        &dir
    ));
    assert!(compare(
        &[&base[..], &["-dependency.show-types"]].concat(),
        &dir
    ));
    assert!(compare(
        &[&base[..], &["-dependency.types=i"]].concat(),
        &dir
    ));
    assert!(compare(
        &[&base[..], &["-dependency.types=x"]].concat(),
        &dir
    ));
    assert!(compare(
        &[&base[..], &["-dependency.minimize-dependency-set=false"]].concat(),
        &dir
    ));
    assert!(compare(
        &[&base[..], &["-dependency.show-swcs=b.swc"]].concat(),
        &dir
    ));
    cleanup(&dir);
}

#[test]
fn golden_duplicate_defs_minimize() {
    let dir = scratch("dup");
    write_chain(&dir);
    // com.X defined by d.swc (newer mod) and e.swc; a2 depends on it.
    write_swc(&dir, "d.swc", &[script("com/X", 2000, &["com.X"], &[])]);
    write_swc(&dir, "e.swc", &[script("com/X", 1000, &["com.X"], &[])]);
    write_swc(
        &dir,
        "a2.swc",
        &[script("com/A2", 1000, &["com.A2"], &[("com.X", "i")])],
    );
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=a2.swc,d.swc,e.swc"
        ],
        &dir
    ));
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=a2.swc,d.swc,e.swc",
            "-dependency.minimize-dependency-set=false",
        ],
        &dir
    ));
    cleanup(&dir);
}

#[test]
fn golden_signed_digest_original() {
    let dir = scratch("sig");
    write_chain(&dir);
    let signed = catalog_with(
        "<script name=\"S\" mod=\"5000\"><def id=\"com.S\"/></script><digests><digest type=\"SHA-256\" signed=\"true\" value=\"abc\"/></digests>",
    );
    write_catalog_swc(&dir, "sig.swc", &signed);
    write_swc(&dir, "unsig.swc", &[script("S", 5000, &["com.S"], &[])]);
    write_swc(
        &dir,
        "uses.swc",
        &[script("U", 1000, &["com.U"], &[("com.S", "i")])],
    );
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=uses.swc,sig.swc,unsig.swc"
        ],
        &dir
    ));
    cleanup(&dir);
}

#[test]
fn golden_cycle_and_typeless() {
    let dir = scratch("cycle");
    write_chain(&dir);
    write_swc(
        &dir,
        "cx.swc",
        &[script("X", 1000, &["com.X"], &[("com.Y", "i")])],
    );
    write_swc(
        &dir,
        "cy.swc",
        &[script("Y", 1000, &["com.Y"], &[("com.X", "i")])],
    );
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=cx.swc,cy.swc"
        ],
        &dir
    ));
    // Typeless dep on an external script: reference NPEs
    // ("Error: null") unless a type filter excludes it.
    let typeless = catalog_with(
        "<script name=\"T1\" mod=\"1000\"><def id=\"com.T1\"/><dep id=\"com.T2\"/><dep id=\"com.T2\" type=\"i\"/></script>",
    );
    write_catalog_swc(&dir, "t1.swc", &typeless);
    write_swc(&dir, "t2.swc", &[script("T2", 1000, &["com.T2"], &[])]);
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=t1.swc,t2.swc"
        ],
        &dir
    ));
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=t1.swc,t2.swc",
            "-dependency.types=i",
            "-dependency.show-types",
        ],
        &dir
    ));
    cleanup(&dir);
}

#[test]
fn golden_sources_and_corrupt() {
    let dir = scratch("sources");
    write_chain(&dir);
    // excluded / included / theme sources
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=a.swc",
            "-compiler.external-library-path=b.swc",
        ],
        &dir
    ));
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=a.swc",
            "-compiler.include-libraries=c.swc",
        ],
        &dir
    ));
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=a.swc",
            "-compiler.theme=b.swc,empty.xml",
        ],
        &dir
    ));
    // directory scan + exploded SWC
    let libs = dir.join("libs");
    std::fs::create_dir(&libs).expect("libs dir");
    for f in ["a.swc", "b.swc", "c.swc"] {
        std::fs::copy(dir.join(f), libs.join(f)).expect("copy swc");
    }
    assert!(compare(
        &["-load-config=empty.xml", "-compiler.library-path=libs"],
        &dir
    ));
    let exploded = dir.join("exploded");
    std::fs::create_dir(&exploded).expect("exploded dir");
    std::fs::write(
        exploded.join("catalog.xml"),
        catalog_with("<script name=\"E\" mod=\"1000\"><def id=\"com.E\"/><dep id=\"com.C\" type=\"n\"/></script>"),
    )
    .expect("exploded catalog");
    std::fs::write(exploded.join("library.swf"), b"x").expect("exploded library");
    assert!(compare(
        &[
            "-load-config=empty.xml",
            "-compiler.library-path=exploded,c.swc"
        ],
        &dir
    ));
    // corrupt inputs
    std::fs::write(dir.join("bad.swc"), b"not a zip").expect("bad");
    std::fs::write(dir.join("garbage.swc"), vec![b'x'; 100]).expect("garbage");
    {
        let path = dir.join("nocat.swc");
        let f = std::fs::File::create(&path).expect("nocat file");
        let mut zip = zip::ZipWriter::new(f);
        zip.start_file("library.swf", zip::write::SimpleFileOptions::default())
            .expect("entry");
        zip.finish().expect("zip");
    }
    write_catalog_swc(&dir, "badxml.swc", "<swc><versions>");
    for f in ["bad.swc", "garbage.swc", "nocat.swc", "badxml.swc"] {
        assert!(
            compare(
                &[
                    "-load-config=empty.xml",
                    &format!("-compiler.library-path={f}")
                ],
                &dir
            ),
            "corrupt {f}"
        );
    }
    cleanup(&dir);
}

#[test]
fn golden_sdk_framework() {
    let Some(home) = sdk_home() else {
        return;
    };
    let Some(reference) = reference_tool() else {
        return;
    };
    let dir = scratch("framework");
    write_chain(&dir);
    let framework = home.join("frameworks/libs/framework.swc");
    let args: Vec<String> = vec![
        "-load-config=empty.xml".to_string(),
        format!("-compiler.library-path={}", framework.display()),
        "-dependency.show-external-classes".to_string(),
    ];
    let owned: Vec<String> = args.clone();
    let expected = run_tool(&reference, &owned, &dir);
    let _ = &owned;
    let actual = run_tool(&super::fixtures::port_tool(), &args, &dir);
    assert_eq!(expected.code, actual.code, "exit codes");
    assert_eq!(expected.stdout, actual.stdout, "stdout");
    assert_eq!(expected.stderr, actual.stderr, "stderr");
    cleanup(&dir);
}

#[test]
fn golden_sdk_noargs() {
    let Some(reference) = reference_tool() else {
        return;
    };
    let dir = scratch("noargs");
    write_chain(&dir);
    let expected = run_tool(&reference, &[], &dir);
    let actual = run_tool(&super::fixtures::port_tool(), &[], &dir);
    assert_eq!(expected.code, actual.code, "exit codes");
    assert_eq!(expected.stdout, actual.stdout, "stdout");
    assert_eq!(expected.stderr, actual.stderr, "stderr");
    cleanup(&dir);
}
