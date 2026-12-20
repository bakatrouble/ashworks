//! `@inheritDoc` resolution and toplevel.xml ordering checks, mirrored
//! from the reference probes (ClassTable.java:499-585,1598-1683 and
//! the KeyPair TreeMap order at :2044-2068).

use std::process::ExitCode;

fn run_cli(raw_args: &[&str]) -> (ExitCode, String, String) {
    let owned: Vec<String> = raw_args
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = ashworks_compat::asdoc::run(&owned, &mut stdout, &mut stderr);
    (code, stdout, stderr)
}

fn inherit_xml() -> (String, std::path::PathBuf) {
    let out = crate::scratch("inherit-xml");
    let src = crate::fixture("inherit");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-keep-xml=true",
        "-skip-xsl=true",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    (xml, out)
}

#[test]
fn inherit_doc_resolves_members_and_keeps_unresolved_tag() {
    let (xml, out) = inherit_xml();
    // Sub method m inherits description/param/return and drops the tag.
    let m_start = xml
        .find("<method name='m' fullname='com.example:Sub/m'")
        .unwrap();
    let m_end = xml[m_start..].find("</method>").unwrap() + m_start;
    let m = &xml[m_start..m_end];
    assert!(m.contains("<description><![CDATA[Sub method. Base method.]]></description>"));
    assert!(m.contains("<param><![CDATA[x the x]]></param>"));
    assert!(m.contains("<return><![CDATA[base result]]></return>"));
    assert!(!m.contains("<inheritDoc>"));
    // Sub getter and setter inherit the base getter's comment
    // (setter fallback: donor setter has no comment -> getter).
    let get_start = xml
        .find("<method name='g' fullname='com.example:Sub/g/get'")
        .unwrap();
    let get = &xml[get_start..xml[get_start..].find("</method>").unwrap() + get_start];
    assert!(get.contains("Base getter."));
    let set_start = xml
        .find("<method name='g' fullname='com.example:Sub/g/set'")
        .unwrap();
    let set = &xml[set_start..xml[set_start..].find("</method>").unwrap() + set_start];
    assert!(set.contains("Base getter."));
    // extra has no base donor: the unresolved @inheritDoc stays in XML.
    let extra_start = xml
        .find("<method name='extra' fullname='com.example:Sub/extra'")
        .unwrap();
    let extra = &xml[extra_start..xml[extra_start..].find("</method>").unwrap() + extra_start];
    assert!(extra.contains("<description><![CDATA[Own doc.]]></description>"));
    assert!(extra.contains("<inheritDoc><![CDATA[]]></inheritDoc>"));
    assert!(!extra.contains("<param>"));
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn inherit_doc_class_comment_and_resolved_type_refs() {
    let (xml, out) = inherit_xml();
    let class_start = xml.find("<classRec name='Sub'").unwrap();
    let class = &xml[class_start..xml[class_start..].find("</classRec>").unwrap() + class_start];
    assert!(
        class.contains("<description><![CDATA[Sub class doc. Base class doc.]]></description>")
    );
    assert!(!class.contains("<inheritDoc>"));
    assert!(class.contains("baseclass='com.example:Base'"));
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn toplevel_order_matches_reference_keypair_grouping() {
    let (xml, out) = inherit_xml();
    // Class records in file/package order with members grouped
    // functions (by name), getters, setters, fields.
    let base = xml.find("<classRec name='Base'").unwrap();
    let base_h = xml
        .find("<method name='h' fullname='com.example:Base/h'")
        .unwrap();
    let base_m = xml
        .find("<method name='m' fullname='com.example:Base/m'")
        .unwrap();
    let base_get = xml
        .find("<method name='g' fullname='com.example:Base/g/get'")
        .unwrap();
    let base_set = xml
        .find("<method name='g' fullname='com.example:Base/g/set'")
        .unwrap();
    let base_f = xml
        .find("<field name='f' fullname='com.example:Base/f'")
        .unwrap();
    let sub = xml.find("<classRec name='Sub'").unwrap();
    assert!(base < base_h && base_h < base_m && base_m < base_get);
    assert!(base_get < base_set && base_set < base_f && base_f < sub);
    let sub_extra = xml
        .find("<method name='extra' fullname='com.example:Sub/extra'")
        .unwrap();
    let sub_m = xml
        .find("<method name='m' fullname='com.example:Sub/m'")
        .unwrap();
    let sub_get = xml
        .find("<method name='g' fullname='com.example:Sub/g/get'")
        .unwrap();
    let sub_set = xml
        .find("<method name='g' fullname='com.example:Sub/g/set'")
        .unwrap();
    assert!(sub < sub_extra && sub_extra < sub_m && sub_m < sub_get && sub_get < sub_set);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn inherit_resolution_is_deterministic() {
    let (a, out_a) = inherit_xml();
    let (b, out_b) = inherit_xml();
    assert_eq!(a, b);
    let _ = std::fs::remove_dir_all(&out_a);
    let _ = std::fs::remove_dir_all(&out_b);
}
