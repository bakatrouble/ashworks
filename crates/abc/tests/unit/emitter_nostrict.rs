//! Non-strict member resolution (`-strict=false`): the reference
//! leaves member references unresolved (the expression
//! slot-inheritance gates at `As3Compiler.java:660-663` and
//! `CompilerAPI.java:335-339` do not promote them), so own,
//! inherited, other-receiver and `super` accesses — loads, stores
//! and calls — take scope-set `Multiname` operands over the
//! enclosing class's `used_namespaces` set instead of the resolved
//! `QName`s, and the script-init doubled base resolution re-evaluates
//! the base name over the package scope set. Probe-verified against
//! the reference (`-strict=false` vs `-strict=true` dumps).

use super::emitter_helpers::ruffle_abc;
use abc::Emitter;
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
    let prog = asc_frontend::parser::parse(SRC).expect("fixture must parse");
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
