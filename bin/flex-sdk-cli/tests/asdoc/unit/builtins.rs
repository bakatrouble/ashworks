//! Builtin-receiver member checks: sealed ASC-context
//! builtins are checked, dynamic playerglobal classes are
//! not, `Function`/`Vector.<T>` are checked special cases,
//! `Class` receivers report plain call errors only. Shapes
//! probed against the binary SDK 4.16.1 (see
//! `docs/workflow/asdoc.md` §7); runtime-loaded SWC tables
//! override the embedded tables per type.

use std::process::ExitCode;

fn run_cli(raw_args: &[&str]) -> (ExitCode, String, String) {
    let owned: Vec<String> = raw_args
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = flex_sdk_cli::asdoc::run(&owned, &mut stdout, &mut stderr);
    (code, stdout, stderr)
}

fn tree(tag: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = crate::scratch(tag);
    for (rel, contents) in files {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, contents).unwrap();
    }
    dir
}

fn cls(name: &str, body: &str) -> String {
    format!("package p\n{{\n    /** Doc. */\n    public class {name}\n    {{\n{body}\n    }}\n}}\n")
}

fn run_one(dir: &std::path::Path, file: &str, tag: &str) -> (ExitCode, String, String) {
    run_cli(&[
        "-doc-sources",
        dir.join(file).to_str().unwrap(),
        "-output",
        dir.join(tag).to_str().unwrap(),
        "-skip-xsl=true",
    ])
}

#[test]
fn sealed_builtins_checked_dynamic_builtins_unchecked() {
    let dir = tree(
        "builtin-boundary",
        &[
            (
                "src/p/BogusChecked.as",
                &cls(
                    "BogusChecked",
                    "        public function m(a:String, b:Number, c:int, d:uint, e:Boolean, f:Namespace, g:QName, h:Math, i:Function, j:Vector.<int>):void {\n            var w1 = a.nosuch; a.nosuchFn();\n            var w2 = b.nosuch; b.nosuchFn();\n            var w3 = c.nosuch; c.nosuchFn();\n            var w4 = d.nosuch; d.nosuchFn();\n            var w5 = e.nosuch; e.nosuchFn();\n            var w6 = f.nosuch; f.nosuchFn();\n            var w7 = g.nosuch; g.nosuchFn();\n            var w8 = h.nosuch; h.nosuchFn();\n            var w9 = i.nosuch; i.nosuchFn();\n            var w10 = j.nosuch; j.nosuchFn();\n        }",
                ),
            ),
            (
                "src/p/DynamicUnchecked.as",
                &cls(
                    "DynamicUnchecked",
                    "        public function m(a:Array, d:Date, e:Error, r:RegExp, x:XML, xl:XMLList, o:Object, v:Vector):void { var w1 = a.nosuchProp; a.nosuchFn(); var w2 = d.nosuch; var w3 = e.nosuch; var w4 = r.nosuch; var w5 = x.nosuch; var w6 = xl.nosuch; var w7 = o.nosuch; var w8 = v.nosuch; }",
                ),
            ),
            (
                "src/p/ValidMembers.as",
                &cls(
                    "ValidMembers",
                    "        public function m(s:String, n:Number, i:int, u:uint, b:Boolean, f:Function, ns:Namespace, q:QName, v:Vector.<int>, h:Math):void { s.length; s.charAt(0); s.concat(\"x\"); s.toString(); s.hasOwnProperty(\"x\"); n.toString(); i.toExponential(2); u.valueOf(); b.valueOf(); f.call(null); f.apply(null, []); ns.uri; q.localName; q.valueOf(); v.length; v.push(1); h.hasOwnProperty(\"PI\"); }",
                ),
            ),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/BogusChecked.as", "o1");
    assert_eq!(code, ExitCode::from(20), "stderr: {stderr}");
    for display in [
        "String",
        "Number",
        "int",
        "uint",
        "Boolean",
        "Namespace",
        "QName",
        "Math",
        "Function",
        "__AS3__.vec:Vector.<int>",
    ] {
        assert!(
            stderr.contains(&format!(
                "Access of possibly undefined property nosuch through a reference with static type {display}."
            )),
            "missing {display}: {stderr}"
        );
        assert!(
            stderr.contains(&format!(
                "Call to a possibly undefined method nosuchFn through a reference with static type {display}."
            )),
            "missing call {display}: {stderr}"
        );
    }

    // Dynamic (unsealed) playerglobal receivers are unchecked.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/DynamicUnchecked.as", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");

    let (code, _stdout, stderr) = run_one(&dir, "src/p/ValidMembers.as", "o3");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn chains_advance_through_return_types() {
    let dir = tree(
        "builtin-chains",
        &[
            (
                "src/p/ChainBad.as",
                &cls(
                    "ChainBad",
                    "        public function m(a:Array, s:String, d:Date):void { var w1 = a.push(1).nosuch; var w2 = s.concat(\"x\").nosuch; var w3 = s.length.nosuch; var w4 = d.getTime().nosuch; var w5 = s.hasOwnProperty(\"x\").nosuch; }",
                ),
            ),
            (
                "src/p/ChainClean.as",
                &cls(
                    "ChainClean",
                    "        public function m(o:Object, a:Array, v:Vector.<String>):void { var w1 = o.toString().nosuch; var w2 = a.pop().nosuch; var w3 = v.pop().nosuch; var w4 = v.shift().nosuch; }",
                ),
            ),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/ChainBad.as", "o1");
    assert_eq!(code, ExitCode::from(5), "stderr: {stderr}");
    for display in ["uint", "String", "int", "Number", "Boolean"] {
        assert!(
            stderr.contains(&format!(
                "nosuch through a reference with static type {display}."
            )),
            "missing {display}: {stderr}"
        );
    }
    // `Object`/`*` results and `Vector$object` template
    // returns (`pop`/`shift` are `*` there) stop the chain.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/ChainClean.as", "o2");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn statics_via_type_and_instance_misuse() {
    let dir = tree(
        "builtin-statics",
        &[
            (
                "src/p/StaticGood.as",
                &cls(
                    "StaticGood",
                    "        public function m():void { var a = String.fromCharCode(65); var b = Math.max(1, 2); var c = Number.NaN; var d = String.length; var e = String.prototype; var f = Date.UTC(2020, 1, 1); }",
                ),
            ),
            (
                "src/p/StaticBad.as",
                &cls(
                    "StaticBad",
                    "        public function m():void { var a = String.nosuchStatic; var b = String.charAt; }",
                ),
            ),
            (
                "src/p/InstanceMisuse.as",
                &cls(
                    "InstanceMisuse",
                    "        public function m(s:String, m:Math):void { var a = s.fromCharCode(65); var b = m.PI; var c = s.length(); var d = m.toString(); }",
                ),
            ),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/StaticGood.as", "o1");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");

    let (code, _stdout, stderr) = run_one(&dir, "src/p/StaticBad.as", "o2");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert_eq!(
        stderr
            .matches("through a reference with static type Class.")
            .count(),
        2,
        "stderr: {stderr}"
    );

    let (code, _stdout, stderr) = run_one(&dir, "src/p/InstanceMisuse.as", "o3");
    assert_eq!(code, ExitCode::from(4), "stderr: {stderr}");
    assert!(stderr.contains(
        "Call to a possibly undefined method fromCharCode through a reference with static type String."
    ));
    assert!(stderr.contains(
        "Access of possibly undefined property PI through a reference with static type Math."
    ));
    assert!(stderr.contains(
        "Attempted access of inaccessible method length through a reference with static type String."
    ));
    assert!(stderr.contains(
        "Call to a possibly undefined method toString through a reference with static type Math."
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn class_receivers_and_literals() {
    let dir = tree(
        "builtin-class-lit",
        &[
            (
                "src/p/ClassRecv.as",
                &cls(
                    "ClassRecv",
                    "        public function m(v:Class):void { var a = v.nosuchProp; v.toString(); }",
                ),
            ),
            (
                "src/p/ClassLength.as",
                &cls(
                    "ClassLength",
                    "        public function m(v:Class):void { var a = v.length.nosuch; }",
                ),
            ),
            (
                "src/p/Literals.as",
                &cls(
                    "Literals",
                    "        public function m():void { var a = \"abc\".nosuch; var b = (42).nosuch; var c = 3.14.nosuch; var d = true.nosuch; var e = null.nosuch; }",
                ),
            ),
            (
                "src/p/LitClean.as",
                &cls(
                    "LitClean",
                    "        public function m():void { var a = undefined.nosuch; var b = undefined.length; var c = [].length; }",
                ),
            ),
            (
                "src/p/FieldInitLit.as",
                &cls("FieldInitLit", "        public var y = \"abc\".nosuch;"),
            ),
        ],
    );
    // Class values: access unchecked, calls plain errors.
    let (code, _stdout, stderr) = run_one(&dir, "src/p/ClassRecv.as", "o1");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("Call to a possibly undefined method toString."));
    assert!(!stderr.contains("through a reference"), "stderr: {stderr}");

    let (code, _stdout, stderr) = run_one(&dir, "src/p/ClassLength.as", "o2");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains(
        "Access of possibly undefined property nosuch through a reference with static type int."
    ));

    let (code, _stdout, stderr) = run_one(&dir, "src/p/Literals.as", "o3");
    assert_eq!(code, ExitCode::from(5), "stderr: {stderr}");
    for display in ["String", "int", "Number", "Boolean", "Null"] {
        assert!(
            stderr.contains(&format!(
                "nosuch through a reference with static type {display}."
            )),
            "missing {display}: {stderr}"
        );
    }

    let (code, _stdout, stderr) = run_one(&dir, "src/p/LitClean.as", "o4");
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");

    // Field initializers report twice (probed).
    let (code, _stdout, stderr) = run_one(&dir, "src/p/FieldInitLit.as", "o5");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn call_result_cast_and_new_receivers() {
    let dir = tree(
        "builtin-callres",
        &[
            (
                "src/p/TopFn.as",
                "package p\n{\n    /** Top. */\n    public function topString():String { return \"x\"; }\n}\n",
            ),
            (
                "src/p/CallResults.as",
                &cls(
                    "CallResults",
                    "        public function sf():String { return \"x\"; }\n        public function m(s:String):void { var a = s.toUpperCase().nosuch; var b = sf().nosuch; var c = new String(\"x\").nosuch; var d = (s as String).nosuch; }",
                ),
            ),
            (
                "src/p/VectorElem.as",
                &cls(
                    "VectorElem",
                    "        public function m(v:Vector.<String>):void { var a = v[0].nosuch; var b = v.push(\"x\").nosuch; }",
                ),
            ),
            (
                "src/p/TopUse.as",
                &cls(
                    "TopUse",
                    "        public function m():void { var a = topString().nosuch; }",
                ),
            ),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/CallResults.as", "o1");
    assert_eq!(code, ExitCode::from(4), "stderr: {stderr}");
    assert_eq!(
        stderr
            .matches("nosuch through a reference with static type String.")
            .count(),
        4,
        "stderr: {stderr}"
    );

    let (code, _stdout, stderr) = run_one(&dir, "src/p/VectorElem.as", "o2");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(stderr.contains("nosuch through a reference with static type String."));
    assert!(stderr.contains("nosuch through a reference with static type uint."));

    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        format!(
            "{},{}",
            dir.join("src/p/TopUse.as").display(),
            dir.join("src/p/TopFn.as").display()
        )
        .as_str(),
        "-output",
        dir.join("o3").to_str().unwrap(),
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("nosuch through a reference with static type String."));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn builtin_param_default_pairs() {
    let dir = tree(
        "builtin-paramdef",
        &[
            (
                "src/p/PDBad.as",
                &cls(
                    "PDBad",
                    "        public function m(s:String = \"abc\".nosuch):void {}",
                ),
            ),
            (
                "src/p/PDGood.as",
                &cls(
                    "PDGood",
                    "        public function m(s:String = \"abc\".length):void {}",
                ),
            ),
        ],
    );
    let (code, _stdout, stderr) = run_one(&dir, "src/p/PDBad.as", "o1");
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    let access = stderr.find("static type String").unwrap();
    let param = stderr.find("Parameter initializer unknown").unwrap();
    assert!(access < param, "stderr: {stderr}");

    let (code, _stdout, stderr) = run_one(&dir, "src/p/PDGood.as", "o2");
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    assert!(stderr.contains("Parameter initializer unknown"));
    assert!(!stderr.contains("possibly undefined"), "stderr: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}
