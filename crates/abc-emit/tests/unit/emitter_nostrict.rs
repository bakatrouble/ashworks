//! Non-strict member resolution (`-strict=false`): the reference
//! leaves member references unresolved (the expression
//! slot-inheritance gates at `As3Compiler.java:660-663` and
//! `CompilerAPI.java:335-339` do not promote them), so own,
//! inherited, other-receiver and `super` accesses — loads, stores
//! and calls — take scope-set `Multiname` operands over the
//! enclosing class's `used_namespaces` set instead of the resolved
//! `QName`s, the script-init doubled base resolution re-evaluates
//! the base name over the package scope set, and bare identifier
//! references (loads, calls, `new`, late `is`/`as` types) resolve
//! over the enclosing scope set plus their explicit import's
//! package (`FlowAnalyzer.java:193-221`). Probe-verified against
//! the reference (`-strict=false` vs `-strict=true` dumps).

use super::emitter_fixtures::ruffle_abc;
use ash_abc_emit::Emitter;
use swf::avm2::types::Index;
use swf::avm2::types::Multiname;

const SRC: &str = "package {\n\
public class Base {\n\
public var pub:int = 1;\n\
public function baseMethod():int { return pub; }\n\
public function getViaOther(o:Base):int { return o.pub; }\n\
public function callViaOther(o:Base):int { return o.baseMethod(); }\n\
public function setViaOther(o:Base, v:int):void { o.pub = v; }\n\
}\n\
public class Child extends Base {\n\
public function getSuperPub():int { return super.pub; }\n\
public function getThisPub():int { return this.pub; }\n\
public function getBarePub():int { return pub; }\n\
public function setBarePub(v:int):void { pub = v; }\n\
}\n\
public class Probe {\n\
private var priv:int = 1;\n\
public function getPriv():int { return priv; }\n\
public function setPriv(v:int):void { priv = v; }\n\
public function getPrivThis():int { return this.priv; }\n\
}\n\
}\n";

fn emit(strict: bool) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(SRC).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.set_strict(strict);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

/// Whether a scope-set `Multiname` (not just the declared-trait
/// `QName`, which every mode interns) exists for `name`.
fn has_scope_multiname(bytes: &[u8], name: &str) -> bool {
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    let name_pos = pool
        .strings
        .iter()
        .position(|b| b.as_slice() == name.as_bytes())
        .expect("name string");
    let name_idx = u32::try_from(name_pos + 1).expect("small pool");
    pool.multinames
        .iter()
        .any(|m| matches!(m, Multiname::Multiname { name: n, .. } if n.0 == name_idx))
}

/// Namespace sets (as `(kind, uri)` pairs) of every `Multiname`
/// interned for `name`.
fn multiname_sets(bytes: &[u8], name: &str) -> Vec<Vec<(String, String)>> {
    use swf::avm2::types::Namespace;
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    let uri_of = |i: Index<String>| -> String {
        if i.0 == 0 {
            "<null>".to_string()
        } else {
            String::from_utf8_lossy(&pool.strings[i.0 as usize - 1]).to_string()
        }
    };
    let describe = |ns: &Namespace| -> (String, String) {
        match ns {
            Namespace::Namespace(i) => ("Namespace".into(), uri_of(*i)),
            Namespace::Package(i) => ("Package".into(), uri_of(*i)),
            Namespace::PackageInternal(i) => ("PackageInternal".into(), uri_of(*i)),
            Namespace::Protected(i) => ("Protected".into(), uri_of(*i)),
            Namespace::Explicit(i) => ("Explicit".into(), uri_of(*i)),
            Namespace::StaticProtected(i) => ("StaticProtected".into(), uri_of(*i)),
            Namespace::Private(i) => ("Private".into(), uri_of(*i)),
        }
    };
    let name_pos = pool
        .strings
        .iter()
        .position(|b| b.as_slice() == name.as_bytes())
        .expect("name string");
    let name_idx = u32::try_from(name_pos + 1).expect("small pool");
    pool.multinames
        .iter()
        .filter_map(|m| match m {
            Multiname::Multiname {
                name: n,
                namespace_set,
            } if n.0 == name_idx => {
                let set = &pool.namespace_sets[(namespace_set.0 - 1) as usize];
                Some(
                    set.iter()
                        .map(|i| describe(&pool.namespaces[i.0 as usize - 1]))
                        .collect(),
                )
            }
            _ => None,
        })
        .collect()
}

const IMPORTED_SRC: &str = "package {\n\
import flash.display.Sprite;\n\
public class Main extends Sprite {\n\
public function Main() { super(); run(); }\n\
public function make():Object { return new Sprite(); }\n\
private function run():void {}\n\
}\n\
}\n";

fn emit_imported(strict: bool) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(IMPORTED_SRC).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.set_strict(strict);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}

#[test]
fn nostrict_imported_base_and_bare_identifiers_carry_import_package() {
    // Reference (`FlowAnalyzer.java:193-221`): an identifier's ref
    // namespaces are the enclosing scope's `used_namespaces` plus
    // its explicit import's package — so the script-init doubled
    // base resolution (package set) and bare `new Sprite()` (class
    // set) both find `flash.display`. Strict keeps bare `QName`s.
    let strict_bytes = emit_imported(true);
    assert!(
        multiname_sets(&strict_bytes, "Sprite").is_empty(),
        "strict resolves Sprite by QName only"
    );
    assert!(
        multiname_sets(&strict_bytes, "run").is_empty(),
        "strict resolves bare own calls by QName only"
    );

    let loose_bytes = emit_imported(false);
    let sprite_sets = multiname_sets(&loose_bytes, "Sprite");
    let has_pkg = |set: &Vec<(String, String)>| {
        set.iter()
            .any(|(k, u)| k == "Package" && u == "flash.display")
    };
    assert!(
        sprite_sets.iter().any(has_pkg),
        "nostrict base/bare Sprite sets carry the imported package: {sprite_sets:?}"
    );
    assert!(
        sprite_sets.iter().any(|set| {
            has_pkg(set)
                && set
                    .iter()
                    .any(|(k, u)| k == "Private" && !u.contains(".as$"))
        }),
        "bare `new Sprite()` uses the class scope set: {sprite_sets:?}"
    );
    assert!(
        !multiname_sets(&loose_bytes, "run").is_empty(),
        "nostrict bare own-method calls use the scope set"
    );
}

const EXTENDS_ONLY_SRC: &str = "package {\n\
import flash.display.Sprite;\n\
public class Main extends Sprite {\n\
}\n\
}\n";

const EXTENDS_DOTTED_SRC: &str = "package {\n\
public class Top extends obj.Base {\n\
}\n\
}\n";

#[test]
fn nostrict_resolved_doubled_base_uses_qname() {
    // The script-init doubled base re-evaluation
    // (`CodeGenerator.java:4366-4378`) re-emits the base
    // identifier: a base resolved to a `QName` (explicit
    // import or dotted path) keeps that `QName`; a
    // scope-set `Multiname` there can match a same-named
    // trait in the wrong namespace and fail the lookup
    // in strict players (#1065). The extends-only
    // sources intern no other scope-set name, so any
    // multiname for the base would come from the doubled
    // resolution.
    for (src, base) in [(EXTENDS_ONLY_SRC, "Sprite"), (EXTENDS_DOTTED_SRC, "Base")] {
        let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
        let mut em = Emitter::new();
        em.set_debug(true);
        em.set_strict(false);
        em.emit_program(&prog).expect("fixture must emit");
        let bytes = em.finish();
        assert!(
            !has_scope_multiname(&bytes, base),
            "resolved doubled base {base} uses QName, not a scope-set multiname"
        );
    }
}

#[test]
fn nostrict_member_accesses_use_scope_set_multinames() {
    let strict_bytes = emit(true);
    for name in ["priv", "pub", "baseMethod"] {
        assert!(
            !has_scope_multiname(&strict_bytes, name),
            "strict keeps resolved QName only for {name}"
        );
    }
    let loose_bytes = emit(false);
    for name in ["priv", "pub", "baseMethod"] {
        assert!(
            has_scope_multiname(&loose_bytes, name),
            "nostrict resolves {name} over the scope set"
        );
    }
}
