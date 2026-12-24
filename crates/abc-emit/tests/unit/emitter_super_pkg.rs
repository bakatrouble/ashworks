//! Bare same-package superclass/interface references qualify with the
//! enclosing package when no census row resolves them.
//!
//! The driver generates root units before PreLink pulls land, so at
//! emit time the cross-unit census may not yet contain a same-package
//! base class defined in a sibling file (`class Sub extends Base`
//! inside `package obj.ui`, no import). The reference joint compile
//! resolves the base through the source path and records the
//! qualified superclass; the public-namespace fallback instead
//! records a superclass no definition satisfies, and ABC
//! verification rejects the whole block (`Class Base could not be
//! found`). A base a census row does resolve — including a found
//! top-level class — keeps its resolved namespace.

use ash_abc_core::UnifiedAbc;
use ash_abc_core::constant_pool::Multiname;
use ash_abc_emit::Emitter;
use ash_abc_emit::emitter::ExternalClasses;

use super::emitter_fixtures::emit_src;

fn string_at(file: &UnifiedAbc, idx: u32) -> String {
    file.pool
        .strings
        .get(usize::try_from(idx).expect("pool fits"))
        .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
}

fn namespace_uri(file: &UnifiedAbc, ns_idx: u32) -> String {
    file.pool
        .namespaces
        .get(usize::try_from(ns_idx).expect("pool fits"))
        .map_or_else(String::new, |&(_, name)| string_at(file, name))
}

/// Dotted rendering of a pool multiname (`pkg.Class`, top-level
/// `Class`); a `Multiname` renders over its first namespace-set entry.
fn dotted_at(file: &UnifiedAbc, mn_idx: u32) -> String {
    let mn = file
        .pool
        .multinames
        .get(usize::try_from(mn_idx).expect("pool fits"))
        .expect("multiname present");
    let (ns_uri, name) = match mn {
        Multiname::QName { ns, name } | Multiname::QNameA { ns, name } => {
            (namespace_uri(file, *ns), string_at(file, *name))
        }
        Multiname::Multiname { name, ns_set } => {
            let first = file
                .pool
                .ns_sets
                .get(usize::try_from(*ns_set).expect("pool fits"))
                .and_then(|set| set.first().copied())
                .unwrap_or(0);
            (namespace_uri(file, first), string_at(file, *name))
        }
        other => panic!("unexpected multiname shape: {other:?}"),
    };
    if ns_uri.is_empty() {
        name
    } else {
        format!("{ns_uri}.{name}")
    }
}

fn super_of(bytes: &[u8], class: &str) -> String {
    let file = UnifiedAbc::decode(bytes).expect("fixture decodes");
    let inst = file
        .instances
        .iter()
        .find(|inst| dotted_at(&file, inst.name.raw()) == class)
        .expect("class instance present");
    dotted_at(&file, inst.super_name.raw())
}

fn interfaces_of(bytes: &[u8], class: &str) -> Vec<String> {
    let file = UnifiedAbc::decode(bytes).expect("fixture decodes");
    let inst = file
        .instances
        .iter()
        .find(|inst| dotted_at(&file, inst.name.raw()) == class)
        .expect("class instance present");
    inst.interfaces
        .iter()
        .map(|iface| dotted_at(&file, iface.raw()))
        .collect()
}

fn emit_with_census(src: &str, ext: ExternalClasses) -> Vec<u8> {
    let program = ash_asc_parser::parser::parse(src).expect("fixture parses");
    let mut emitter = Emitter::new();
    emitter.set_external_classes(std::sync::Arc::new(ext));
    emitter.emit_program(&program).expect("fixture emits");
    emitter.finish()
}

#[test]
fn unresolved_same_package_superclass_takes_enclosing_package() {
    let (bytes, _) = emit_src(
        r"package obj.ui {
            public class Sub extends Base {
                public function Sub() { super(); }
            }
        }",
    );
    assert_eq!(super_of(&bytes, "obj.ui.Sub"), "obj.ui.Base");
}

#[test]
fn unresolved_same_package_interface_takes_enclosing_package() {
    let (bytes, _) = emit_src(
        r"package obj.ui {
            public class Sub implements IFoo {
                public function Sub() { super(); }
            }
        }",
    );
    assert_eq!(interfaces_of(&bytes, "obj.ui.Sub"), vec!["obj.ui.IFoo"]);
}

#[test]
fn language_top_level_superclass_stays_public() {
    let (bytes, _) = emit_src(
        r"package com.example {
            public class Sub extends Error {
                public function Sub() { super(); }
            }
        }",
    );
    assert_eq!(super_of(&bytes, "com.example.Sub"), "Error");
}

#[test]
fn wildcard_imported_superclass_stays_public_without_chains() {
    let (bytes, _) = emit_src(
        r"package com.example {
            import flash.display.*;
            public class Sub extends MovieClip {
                public function Sub() { super(); }
            }
        }",
    );
    assert_eq!(super_of(&bytes, "com.example.Sub"), "MovieClip");
}

#[test]
fn wildcard_referenced_superclass_resolves_via_referenced_census() {
    let mut ext = ExternalClasses::default();
    ext.referenced.insert("flash.display.MovieClip".to_string());
    let bytes = emit_with_census(
        r"package com.example {
            import flash.display.*;
            public class Sub extends MovieClip {
                public function Sub() { super(); }
            }
        }",
        ext,
    );
    assert_eq!(
        super_of(&bytes, "com.example.Sub"),
        "flash.display.MovieClip"
    );
}

/// Two wildcard packages carrying a referenced row for the same
/// bare name are ambiguous merged-census evidence (one row may be a
/// catalog-less harvest guess in a package that does not define the
/// class): resolution must not pick the first by import order.
/// Verified candidates still win through the census/chain arms.
#[test]
fn ambiguous_referenced_wildcard_superclass_does_not_guess_first_package() {
    let mut ext = ExternalClasses::default();
    ext.referenced.insert("flash.display.MovieClip".to_string());
    ext.referenced.insert("flash.events.MovieClip".to_string());
    let bytes = emit_with_census(
        r"package com.example {
            import flash.display.*;
            import flash.events.*;
            public class Sub extends MovieClip {
                public function Sub() { super(); }
            }
        }",
        ext,
    );
    assert_eq!(super_of(&bytes, "com.example.Sub"), "MovieClip");
}

#[test]
fn found_top_level_superclass_stays_public() {
    let mut ext = ExternalClasses::default();
    ext.bases.insert("Base".to_string(), None);
    let bytes = emit_with_census(
        r"package obj.ui {
            public class Sub extends Base {
                public function Sub() { super(); }
            }
        }",
        ext,
    );
    assert_eq!(super_of(&bytes, "obj.ui.Sub"), "Base");
}

#[test]
fn found_top_level_interface_stays_public() {
    let mut ext = ExternalClasses::default();
    ext.interfaces.insert("IFoo".to_string());
    let bytes = emit_with_census(
        r"package obj.ui {
            public class Sub implements IFoo {
                public function Sub() { super(); }
            }
        }",
        ext,
    );
    assert_eq!(interfaces_of(&bytes, "obj.ui.Sub"), vec!["IFoo"]);
}
