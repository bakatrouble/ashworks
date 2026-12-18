//! Scratch: dump playerglobal class->super chains (deleted after probing).

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let swc = std::env::args().nth(1).unwrap_or_else(|| {
        golden_harness::reference_sdk::reference_sdk_home_lossy()
            .join("frameworks/libs/player/10.2/playerglobal.swc")
            .to_string_lossy()
            .into_owned()
    });
    let f = std::fs::File::open(&swc)?;
    let mut zip = zip::ZipArchive::new(f)?;
    let mut lib: Option<Vec<u8>> = None;
    for i in 0..zip.len() {
        let mut e = zip.by_index(i)?;
        if e.name()?.eq_ignore_ascii_case("library.swf") {
            let mut b = Vec::new();
            std::io::copy(&mut e, &mut b)?;
            lib = Some(b);
        }
    }
    let lib = lib.ok_or("no library.swf in swc")?;
    let dec = swf::decompress_swf(&lib[..])?;
    let movie = swf::parse_swf(&dec)?;
    let mut chains: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for tag in &movie.tags {
        let data: &[u8] = match tag {
            swf::Tag::DoAbc2(b) => b.data,
            swf::Tag::DoAbc(b) => b,
            _ => continue,
        };
        let abc = swf::avm2::read::Reader::new(data).read()?;
        let pool = &abc.constant_pool;
        let at = |i: swf::avm2::types::Index<String>| -> String {
            if i.0 == 0 {
                return String::new();
            }
            String::from_utf8_lossy(&pool.strings[i.0 as usize - 1]).into_owned()
        };
        let ns_at = |i: swf::avm2::types::Index<swf::avm2::types::Namespace>| -> String {
            if i.0 == 0 {
                return String::new();
            }
            match &pool.namespaces[i.0 as usize - 1] {
                swf::avm2::types::Namespace::Package(s)
                | swf::avm2::types::Namespace::Private(s) => at(*s),
                other => format!("{other:?}"),
            }
        };
        let mn_at = |i: swf::avm2::types::Index<swf::avm2::types::Multiname>| -> String {
            if i.0 == 0 {
                return String::new();
            }
            match &pool.multinames[i.0 as usize - 1] {
                swf::avm2::types::Multiname::QName { namespace, name } => {
                    format!("{}.{}", ns_at(*namespace), at(*name))
                }
                other => format!("{other:?}"),
            }
        };
        for inst in &abc.instances {
            chains.insert(
                mn_at(inst.name).trim_matches('.').to_string(),
                mn_at(inst.super_name).trim_matches('.').to_string(),
            );
        }
    }
    println!("classes: {}", chains.len());
    let mut cur = "flash.display.Sprite".to_string();
    let mut depth = 0;
    loop {
        println!("  {cur}");
        match chains.get(&cur) {
            Some(s) if !s.is_empty() && depth < 12 => {
                cur = s.clone();
                depth += 1;
            }
            other => {
                println!("  super={other:?}");
                break;
            }
        }
    }
    let _ = PathBuf::from(".");
    Ok(())
}
