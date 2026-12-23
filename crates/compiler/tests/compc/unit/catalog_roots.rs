//! Catalog roots follow `As3Compiler.transferDefinitions`
//! (`As3Compiler.java:1051-1096`): every non-private top-level
//! definition inside a package — class/interface, function, each
//! `var`/`const` binding, and namespace (except config namespaces) —
//! becomes a catalog `<def>` (`Swc.java:206-212`). Probe-measured
//! against reference `compc` 4.16.1: interface/function/var/const/
//! namespace files each yield `probe:<name>`; a config namespace
//! yields none.

use std::path::PathBuf;

use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::compc::config::Config;
use ash_compiler::compc::library;
use ash_compiler::compc::roots::{RootSource, Roots};

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("compc-catroots-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("probe")).unwrap();
    dir
}

/// Build a directory SWC for `(relpath, text, source_name, qname)`
/// roots and return its `catalog.xml`.
fn build_catalog(tag: &str, files: &[(&str, &str, &str, &str)]) -> String {
    let dir = scratch(tag);
    let mut sources = Vec::new();
    for (rel, text, source_name, qname) in files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&path, text).unwrap();
        sources.push(RootSource {
            path,
            qname: (*qname).to_string(),
            source_name: (*source_name).to_string(),
        });
    }
    let out = dir.join("out");
    let args = CompcInvocation {
        output: Some(out.to_string_lossy().into_owned()),
        directory: true,
        ..CompcInvocation::default()
    };
    let config = Config {
        flexlib: dir.join("flexlib").to_string_lossy().into_owned(),
        target_player: "11.1".to_string(),
        locales: Vec::new(),
        library_path: Vec::new(),
        keep_as3_metadata: Vec::new(),
        debug: true,
        omit_trace_statements: true,
        optimize: true,
        strict: true,
        allow_source_path_overlap: false,
        benchmark: false,
        benchmark_compiler_details: 0,
        texts: Vec::new(),
    };
    let roots = Roots {
        sources,
        components: Vec::new(),
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    library::build(&args, &config, &roots, &mut stdout, &mut stderr).unwrap();
    let catalog = std::fs::read_to_string(out.join("catalog.xml")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    catalog
}

/// `<def id="…">` ids of one script, in catalog order.
fn script_defs(catalog: &str, script_name: &str) -> Vec<String> {
    let marker = format!("name=\"{script_name}\"");
    let at = catalog
        .find(&marker)
        .unwrap_or_else(|| panic!("script {script_name:?} not in catalog:\n{catalog}"));
    let rest = &catalog[at..];
    let end = rest.find("</script>").unwrap();
    let block = &rest[..end];
    let mut ids = Vec::new();
    let mut rest = block;
    while let Some(at) = rest.find("<def id=\"") {
        let tail = &rest[at + "<def id=\"".len()..];
        let stop = tail.find('"').unwrap();
        ids.push(tail[..stop].to_string());
        rest = &tail[stop..];
    }
    ids
}

#[test]
fn interface_and_package_function_roots_are_catalog_defs() {
    for (tag, file, text, source_name, qname) in [
        (
            "iface",
            "probe/IFace.as",
            "package probe { public interface IFace { function m():void; } }\n",
            "probe/IFace",
            "probe:IFace",
        ),
        (
            "topfn",
            "probe/topFn.as",
            "package probe { public function topFn(a:int):int { return a; } }\n",
            "probe/topFn",
            "probe:topFn",
        ),
    ] {
        let catalog = build_catalog(tag, &[(file, text, source_name, qname)]);
        assert_eq!(script_defs(&catalog, source_name), [qname]);
    }
}

#[test]
fn package_var_and_const_roots_are_catalog_defs() {
    let catalog = build_catalog(
        "pkgvar",
        &[
            (
                "probe/pkgVar.as",
                "package probe { public var pkgVar:int = 3; }\n",
                "probe/pkgVar",
                "probe:pkgVar",
            ),
            (
                "probe/pkgConst.as",
                "package probe { public const pkgConst:int = 4; }\n",
                "probe/pkgConst",
                "probe:pkgConst",
            ),
        ],
    );
    assert_eq!(script_defs(&catalog, "probe/pkgVar"), ["probe:pkgVar"]);
    assert_eq!(script_defs(&catalog, "probe/pkgConst"), ["probe:pkgConst"]);
}

#[test]
fn package_namespace_root_is_catalog_def() {
    let catalog = build_catalog(
        "pkgns",
        &[(
            "probe/pkgNs.as",
            "package probe { public namespace pkgNs = \"urn:probe:ns\"; }\n",
            "probe/pkgNs",
            "probe:pkgNs",
        )],
    );
    assert_eq!(script_defs(&catalog, "probe/pkgNs"), ["probe:pkgNs"]);
}

#[test]
fn combined_defs_follow_transfer_order() {
    // Source order across all five `transferDefinitions` branches.
    let catalog = build_catalog(
        "combined",
        &[(
            "probe/Combined.as",
            "package probe {\n\
             public class Combined {}\n\
             public interface IFace2 { function m():void; }\n\
             public function topFn2(a:int):int { return a; }\n\
             public var v1:int = 1, v2:int = 2;\n\
             public const c1:int = 2;\n\
             public namespace ns1 = \"urn:probe:ns1\";\n\
             }\n",
            "probe/Combined",
            "probe:Combined",
        )],
    );
    assert_eq!(
        script_defs(&catalog, "probe/Combined"),
        [
            "probe:Combined",
            "probe:IFace2",
            "probe:topFn2",
            "probe:v1",
            "probe:v2",
            "probe:c1",
            "probe:ns1",
        ]
    );
}

#[test]
fn config_namespace_is_not_a_catalog_def() {
    // `transferDefinitions` excludes `ConfigNamespaceDefinitionNode`
    // (`As3Compiler.java:1070`).
    let catalog = build_catalog(
        "cfgns",
        &[(
            "probe/cfgNsHolder.as",
            "package probe { config namespace cfgNs; public class cfgNsHolder {} }\n",
            "probe/cfgNsHolder",
            "probe:cfgNsHolder",
        )],
    );
    assert_eq!(
        script_defs(&catalog, "probe/cfgNsHolder"),
        ["probe:cfgNsHolder"]
    );
}

#[test]
fn default_package_interface_def_is_bare() {
    let catalog = build_catalog(
        "defpkg",
        &[(
            "IFace.as",
            "package { public interface IFace { function m():void; } }\n",
            "IFace",
            "IFace",
        )],
    );
    assert_eq!(script_defs(&catalog, "IFace"), ["IFace"]);
}
