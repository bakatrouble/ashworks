//! Compact signature checksums against the binary SDK's
//! `SignatureEvaluator` (values lifted from reference `catalog.xml`
//! `signatureChecksum` attributes for the `link-swc` fixtures).

use ash_as3::signature::asc;

const FOO: &str = "package com.acme {
  public class Foo {
    public var label:String = \"foo\";
    public function Foo() {}
    public function hello(name:String):String { return \"hi \" + name + \" \" + label; }
  }
}
";

const BAR: &str = "package com.acme {
  public class Bar {
    public var foo:Foo;
    public function Bar() { foo = new Foo(); }
    public function twice(s:String):String { return foo.hello(s) + foo.hello(s); }
  }
}
";

const ICONED: &str = "package com.ico {
 [IconFile(\"icon.png\")]
 public class Iconed {
  public function Iconed() {}
 }
}
";

const ROOT_NAME: &str =
    "_aac6cb43e3fb6c08003012bc2f731fec77bd80f6ee772b79d00bb429ac61769c_flash_display_Sprite";

fn root_source() -> String {
    format!(
        "package\n{{\n\nimport flash.display.Sprite;\nimport flash.system.Security;\n\n\
/**\n *  @private\n */\n[ExcludeClass]\npublic class {ROOT_NAME}\n    \
extends flash.display.Sprite\n{{\n    public function {ROOT_NAME}()\n    {{\n        super();\n    }}\n\n\
   /*\n    *  Calls Security.allowDomain() for the SWF associated with this RSL\n    \
*  @param a list of domains to trust. This parameter is passed to Security.allowDomain().\n    */\n   \
public function allowDomainInRSL(... domains):void\n   {{\n       Security.allowDomain.apply(null, domains);\n   }}\n\n\
   /*\n    *  Calls Security.allowInsecureDomain() for the SWF associated with this RSL\n    \
*  @param a list of domains to trust. This parameter is passed to Security.allowInsecureDomain().\n    */\n   \
public function allowInsecureDomainInRSL(... domains):void\n   {{\n       Security.allowInsecureDomain.apply(null, domains);\n   }}\n\
}}\n\n}}\n"
    )
}

fn checksum(source: &str) -> u32 {
    let program = ash_asc_parser::parser::parse(source).expect("parse");
    asc::checksum(&program, source)
}

#[test]
fn fixture_checksums_match_reference_catalog() {
    assert_eq!(checksum(FOO), 91_038_962);
    assert_eq!(checksum(BAR), 3_642_302_982);
    assert_eq!(checksum(ICONED), 958_077_907);
}

#[test]
fn generated_sprite_root_checksum_matches_reference() {
    let source = root_source();
    assert_eq!(checksum(&source), 1_498_774_417);
}

#[test]
fn compact_text_order_and_spacing() {
    let program = ash_asc_parser::parser::parse(FOO).expect("parse");
    let sig = asc::signature(&program, FOO);
    assert_eq!(
        sig.text,
        "Pcom.acmeUAS3I __AS3__.vec.Vectorpublic CFoopublicVlabelString=...\
         publicFFoopublicFhelloStringString"
    );
}
