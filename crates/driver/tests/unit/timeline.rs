//! XFL timeline-class generation (`ash_abc_emit::emit_timeline_class`):
//! synthetic inputs replicate the paired sparkle evidence
//! (`timeline-class-evidence.md` §1): frame-0 script with imports,
//! `stop()`/`shineTimer()` statements and the two top-level function
//! declarations, frame-94 script `gotoAndStop(1)`.

use ash_resolve::abc_emit::{
    EmitOptions, FrameScript, InstanceSlot, emit_document_timeline_class, emit_timeline_class,
};

const FRAME0: &str = "import flash.events.Event;\n\
import flash.events.TimerEvent;\n\
stop();\n\
shineTimer();\n\
function shineTimer():void {\n\
    var timer:Timer = new Timer(getRandomInt(20000));\n\
    var afterWaiting:Function = function(event:TimerEvent):void {\n\
       timer.removeEventListener(TimerEvent.TIMER, afterWaiting);\n\
       timer = null;\n\
       gotoAndPlay(2);\n\
    }\n\
    timer.addEventListener(TimerEvent.TIMER, afterWaiting);\n\
    timer.start();\n\
}\n\
function getRandomInt(max) {\n\
  return Math.floor(Math.random() * max);\n\
}";

fn emit_sparkle() -> Vec<u8> {
    emit_timeline_class(
        "sparkle",
        &[
            FrameScript {
                frame_index: 0,
                source: FRAME0,
            },
            FrameScript {
                frame_index: 94,
                source: "gotoAndStop(1);",
            },
        ],
        &EmitOptions::default(),
    )
    .expect("timeline ABC")
}

struct Decoded {
    abc: ash_abc_core::structured::Abc,
}

impl Decoded {
    fn text(&self, idx: u32) -> String {
        self.abc
            .pool
            .strings
            .get(idx as usize)
            .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
    }
    fn multiname(&self, idx: u32) -> String {
        match self.abc.pool.multinames.get(idx as usize) {
            Some(
                ash_abc_core::Multiname::QName { ns, name }
                | ash_abc_core::Multiname::QNameA { ns, name },
            ) => {
                let (kind, uri_idx) = self
                    .abc
                    .pool
                    .namespaces
                    .get(*ns as usize)
                    .copied()
                    .unwrap_or((0, 0));
                format!(
                    "QName{{kind:{kind},{}:{}}}",
                    self.text(uri_idx),
                    self.text(*name)
                )
            }
            Some(ash_abc_core::Multiname::Multiname { name, .. }) => self.text(*name),
            Some(other) => format!("{other:?}"),
            None => format!("mn{idx}"),
        }
    }
    fn body_of(&self, method: u32) -> &ash_abc_core::structured::MethodBody {
        self.abc
            .bodies
            .iter()
            .find(|b| b.method == method)
            .expect("method body")
    }
    /// `(opcode, first_u30_operand)` pairs for a body, multiname
    /// operands rendered.
    fn ops(&self, method: u32) -> Vec<(u8, String)> {
        use ash_abc_core::operands::{PoolDomain, Width, operands_for};
        let code = &self.body_of(method).code;
        let mut pos = 0usize;
        let mut out = Vec::new();
        let read_u30 = |code: &[u8], pos: &mut usize| -> u32 {
            let mut v: u32 = 0;
            let mut shift = 0;
            loop {
                let b = code[*pos];
                *pos += 1;
                v |= u32::from(b & 0x7f) << shift;
                shift += 7;
                if b & 0x80 == 0 {
                    break;
                }
            }
            v
        };
        while pos < code.len() {
            let op = code[pos];
            pos += 1;
            let mut rendered = String::new();
            for def in operands_for(16, op) {
                match def.width {
                    Width::U8 | Width::S8 => {
                        if op == 0x24 {
                            // pushbyte immediate
                            rendered = code[pos].cast_signed().to_string();
                        }
                        pos += 1;
                    }
                    Width::S24 => pos += 3,
                    Width::Cases => {
                        let n = read_u30(code, &mut pos);
                        pos += (n as usize + 1) * 3;
                    }
                    Width::S16 | Width::U30 => {
                        let v = read_u30(code, &mut pos);
                        if def.domain == PoolDomain::Multiname {
                            rendered = self.multiname(v);
                        } else if rendered.is_empty() {
                            rendered = v.to_string();
                        }
                    }
                }
            }
            out.push((op, rendered));
        }
        out
    }
}

#[test]
fn timeline_class_shape_matches_paired_sparkle() {
    let bytes = emit_sparkle();
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    let d = Decoded { abc };
    assert_eq!(d.abc.instances.len(), 1);
    let inst = &d.abc.instances[0];
    // Class identity: default-package `sparkle` extends MovieClip,
    // protected namespace = simple name.
    assert_eq!(
        d.multiname(inst.name),
        "QName{kind:22,:sparkle}",
        "class name"
    );
    assert_eq!(
        d.multiname(inst.super_name),
        "QName{kind:22,flash.display:MovieClip}",
        "superclass"
    );
    assert!(inst.has_protected_ns, "protected ns present");
    let (pkind, puri) = d.abc.pool.namespaces[inst.protected_ns as usize];
    assert_eq!(pkind, ash_abc_core::constant_pool::C_PROTECTED_NS);
    assert_eq!(d.text(puri), "sparkle");

    // Trait order + namespaces: functions (Package) then frames
    // (PackageInternal), all methods.
    let traits: Vec<(String, u8, u8)> = inst
        .traits
        .iter()
        .map(|t| {
            let rendered = d.multiname(t.name);
            let kind: u8 = rendered
                .strip_prefix("QName{kind:")
                .and_then(|r| r.split(',').next())
                .and_then(|k| k.parse().ok())
                .unwrap_or(0);
            (rendered, t.tag(), kind)
        })
        .collect();
    let names: Vec<&str> = traits.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "QName{kind:22,:shineTimer}",
            "QName{kind:22,:getRandomInt}",
            "QName{kind:23,:frame1}",
            "QName{kind:23,:frame95}",
        ],
        "trait order/namespaces: {traits:?}"
    );
    assert!(
        traits.iter().all(|(_, tag, _)| *tag == 1),
        "all method traits"
    );

    // shineTimer needs activation (nested closure over `timer`).
    let shine = &inst.traits[0];
    let method = &d.abc.methods[shine.type_or_target as usize];
    assert_ne!(
        method.flags & 0x02,
        0,
        "shineTimer NEED_ACTIVATION, flags={:#x}",
        method.flags
    );

    // frame1 body: stop(); shineTimer();
    let frame1 = &inst.traits[2];
    let ops1 = d.ops(frame1.type_or_target);
    let calls1: Vec<&str> = ops1
        .iter()
        .filter(|(op, _)| *op == 0x46)
        .map(|(_, r)| r.as_str())
        .collect();
    assert_eq!(
        calls1,
        vec!["QName{kind:22,:stop}", "QName{kind:22,:shineTimer}"],
        "frame1 calls: {ops1:?}"
    );

    // frame95 body: gotoAndStop(1) — pushint 1 before the call.
    let frame95 = &inst.traits[3];
    let ops95 = d.ops(frame95.type_or_target);
    assert!(
        ops95
            .iter()
            .any(|(op, r)| *op == 0x46 && r.contains("gotoAndStop")),
        "frame95 gotoAndStop call: {ops95:?}"
    );

    // iinit: ConstructSuper + addFrameScript(0, frame1, 94, frame95).
    let iinit = d.ops(inst.init_method);
    assert!(
        iinit.iter().any(|(op, _)| *op == 0x49),
        "constructsuper present: {iinit:?}"
    );
    let _reg = iinit
        .iter()
        .find(|(op, r)| *op == 0x46 && r.contains("addFrameScript"))
        .expect("addFrameScript callproperty");
    let int_args: Vec<&str> = iinit
        .iter()
        .filter(|(op, _)| *op == 0x24)
        .map(|(_, r)| r.as_str())
        .collect();
    assert_eq!(int_args, vec!["0", "94"], "frame indices: {iinit:?}");
}

const FRAME0_DOC: &str = "var modSettingsLoader:Class;\n\
function helper():void {}\n\
var breathInv:int = 0;\n\
breathInv++;\n";

#[test]
fn document_timeline_class_shape_matches_breath_counter() {
    let bytes = emit_document_timeline_class(
        "BreathCounter_fla",
        &[FrameScript {
            frame_index: 0,
            source: FRAME0_DOC,
        }],
        &[InstanceSlot {
            name: "stats",
            type_qname: "flash.display.MovieClip",
        }],
        &EmitOptions::default(),
    )
    .expect("document timeline ABC");
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    let d = Decoded { abc };
    assert_eq!(d.abc.instances.len(), 1);
    let inst = &d.abc.instances[0];
    // Qualified identity: Package("BreathCounter_fla"):"MainTimeline"
    // extends MovieClip, protected = "BreathCounter_fla:MainTimeline".
    assert_eq!(
        d.multiname(inst.name),
        "QName{kind:22,BreathCounter_fla:MainTimeline}",
        "class name"
    );
    assert_eq!(
        d.multiname(inst.super_name),
        "QName{kind:22,flash.display:MovieClip}",
        "superclass"
    );
    assert!(inst.has_protected_ns, "protected ns present");
    let (pkind, puri) = d.abc.pool.namespaces[inst.protected_ns as usize];
    assert_eq!(pkind, ash_abc_core::constant_pool::C_PROTECTED_NS);
    assert_eq!(d.text(puri), "BreathCounter_fla:MainTimeline");

    // Trait order: instance slot first, then script vars/functions
    // interleaved in declaration order (Package("")), frame method
    // in PackageInternal(document_package).
    let names: Vec<String> = inst.traits.iter().map(|t| d.multiname(t.name)).collect();
    assert_eq!(
        names,
        vec![
            "QName{kind:22,:stats}",
            "QName{kind:22,:modSettingsLoader}",
            "QName{kind:22,:helper}",
            "QName{kind:22,:breathInv}",
            "QName{kind:23,BreathCounter_fla:frame1}",
        ],
        "trait order/namespaces"
    );
    // Slot types come from the declarations / instance-slot mapping.
    assert_eq!(
        d.multiname(inst.traits[0].type_or_target),
        "QName{kind:22,flash.display:MovieClip}",
        "stats slot type"
    );
    assert_eq!(
        d.multiname(inst.traits[3].type_or_target),
        "QName{kind:22,:int}",
        "breathInv slot type"
    );

    // frame1 body: the `breathInv` initializer became an assignment.
    let frame1 = &inst.traits[4];
    let ops = d.ops(frame1.type_or_target);
    assert!(
        ops.iter()
            .any(|(op, r)| (*op == 0x61 || *op == 0x68) && r.contains("breathInv")),
        "frame1 breathInv assignment: {ops:?}"
    );

    // iinit registers addFrameScript(0, frame1).
    let iinit = d.ops(inst.init_method);
    assert!(
        iinit
            .iter()
            .any(|(op, r)| *op == 0x46 && r.contains("addFrameScript")),
        "addFrameScript call: {iinit:?}"
    );
    let int_args: Vec<&str> = iinit
        .iter()
        .filter(|(op, _)| *op == 0x24)
        .map(|(_, r)| r.as_str())
        .collect();
    assert_eq!(int_args, vec!["0"], "frame indices: {iinit:?}");
}

#[test]
fn timeline_class_without_scripts_is_bare() {
    let bytes = emit_timeline_class("bare", &[], &EmitOptions::default()).expect("timeline ABC");
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    let d = Decoded { abc };
    let inst = &d.abc.instances[0];
    assert!(inst.traits.is_empty(), "scriptless twin has no traits");
    let ops = d.ops(inst.init_method);
    assert!(!ops.iter().any(|(_, r)| r.contains("addFrameScript")));
}
