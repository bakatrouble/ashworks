//! External-library superclass chains for reflection augmentation:
//! compiled-library (framework/spark/playerglobal) `dotted -> dotted`
//! superclass maps, cached once per process.

use std::collections::HashMap;
use std::path::PathBuf;

/// Compiled-library `[SkinPart]` members: dotted class → `(name, required)`.
type SkinPartMap = HashMap<String, Vec<(String, bool)>>;

/// [`build_class_infos`](flex_as3::lowering::build_class_infos) plus
/// external-superclass interface knowledge: a class whose (possibly
/// library) superclass chain reaches `flash.events.EventDispatcher`
/// implements `IEventDispatcher` — the Bindable second pass must not
/// re-implement it on e.g. MXML document classes extending
/// `spark.components.Application`. Chains come from the compiled
/// library superclass maps (framework + playerglobal), cached once.
pub(super) fn augmented_types(
    mini: &flex_as3::ast::Program,
) -> HashMap<String, flex_as3::passes::ClassInfo> {
    let mut types = flex_as3::lowering::build_class_infos(mini);
    let Some(map) = external_superclass_map() else {
        return types;
    };
    for class in &mini.classes {
        let Some(info) = types.get_mut(&class.name) else {
            continue;
        };
        append_external_skin_parts(info, class, mini, map);
        if info
            .interfaces
            .iter()
            .any(|i| i == "flash.events.IEventDispatcher")
        {
            continue;
        }
        let mut current = class.super_class.clone();
        for _ in 0..64 {
            let Some(name) = current else { break };
            let Some(dotted) = resolve_dotted(&name, &class.imports, map) else {
                break;
            };
            if dotted == "flash.events.EventDispatcher" {
                info.interfaces.push("flash.events.IEventDispatcher".into());
                break;
            }
            current = map.get(&dotted).cloned();
        }
    }
    types
}

/// Append compiled-library `[SkinPart]` members found along the
/// superclass chain (in-program links skipped — `collect_inherited`
/// already covers them), nearest superclass first.
fn append_external_skin_parts(
    info: &mut flex_as3::passes::ClassInfo,
    class: &flex_as3::ast::ClassDef,
    mini: &flex_as3::ast::Program,
    supers: &HashMap<String, String>,
) {
    let Some(parts_map) = external_skin_part_map() else {
        return;
    };
    let mut current = class.super_class.clone();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for _ in 0..64 {
        let Some(name) = current.clone() else { break };
        if !seen.insert(name.clone()) {
            break;
        }
        let short = name.rsplit('.').next().unwrap_or(&name).to_string();
        if let Some(parent) = mini
            .classes
            .iter()
            .find(|c| c.name == name || c.name == short || dotted_of(c) == name)
        {
            current.clone_from(&parent.super_class);
            continue;
        }
        let Some(dotted) = resolve_dotted(&name, &class.imports, supers) else {
            break;
        };
        if let Some(parts) = parts_map.get(&dotted) {
            for (part_name, required) in parts {
                if !info.skin_parts.iter().any(|p| &p.name == part_name) {
                    info.skin_parts.push(flex_as3::skin_part::SkinPart {
                        name: part_name.clone(),
                        required: *required,
                        ty: "*".to_string(),
                    });
                }
            }
        }
        current = supers.get(&dotted).cloned();
    }
}

fn dotted_of(class: &flex_as3::ast::ClassDef) -> String {
    if class.package.is_empty() {
        class.name.clone()
    } else {
        format!("{}.{}", class.package, class.name)
    }
}

fn resolve_dotted(name: &str, imports: &[String], map: &HashMap<String, String>) -> Option<String> {
    if map.contains_key(name) {
        return Some(name.to_string());
    }
    if !name.contains('.') {
        for imp in imports {
            if imp.rsplit('.').next() == Some(name) && map.contains_key(imp) {
                return Some(imp.clone());
            }
        }
    }
    let suffix = format!(".{name}");
    let mut found: Option<&String> = None;
    for key in map.keys() {
        if key == name || key.ends_with(&suffix) {
            if found.is_some() {
                return None;
            }
            found = Some(key);
        }
    }
    found.cloned()
}

fn external_superclass_map() -> Option<&'static HashMap<String, String>> {
    static MAP: std::sync::OnceLock<Option<HashMap<String, String>>> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let mut merged: HashMap<String, String> = HashMap::new();
        let mut any = false;
        for path in external_swc_candidates() {
            if let Ok(map) = flex_swc::superclass_map_from_swc(&path) {
                flex_swc::merge_superclass_maps(&mut merged, map);
                any = true;
            }
        }
        any.then_some(merged)
    })
    .as_ref()
}

fn external_skin_part_map() -> Option<&'static SkinPartMap> {
    static MAP: std::sync::OnceLock<Option<SkinPartMap>> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let mut merged: SkinPartMap = HashMap::new();
        let mut any = false;
        for path in external_swc_candidates() {
            if let Ok(map) = flex_swc::skin_part_map_from_swc(&path) {
                flex_swc::merge_skin_part_maps(&mut merged, map);
                any = true;
            }
        }
        any.then_some(merged)
    })
    .as_ref()
}

fn external_swc_candidates() -> Vec<PathBuf> {
    // Every top-level library SWC (spark classes live in `spark.swc`,
    // mx core in `framework.swc`/`core.swc`) plus the `libs/mx` scan
    // the reference config's `<library-path>` also lists
    // (`frameworks/flex-config.xml:80-85`; halo classes such as
    // `mx.core:Application` live only in `libs/mx/mx.swc`, so without
    // it superclass walks stop at the mx boundary) plus playerglobal.
    let mut out = Vec::new();
    if let Ok(home) = std::env::var("FLEX_HOME") {
        let libs = PathBuf::from(home).join("frameworks/libs");
        for dir in [libs.clone(), libs.join("mx")] {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().is_some_and(|e| e == "swc") {
                        out.push(path);
                    }
                }
            }
        }
        let player = libs.join("player");
        out.push(player.join("playerglobal.swc"));
        if let Ok(entries) = std::fs::read_dir(&player) {
            for entry in entries.flatten() {
                out.push(entry.path().join("playerglobal.swc"));
            }
        }
    }
    if let Ok(home) = std::env::var("PLAYERGLOBAL_HOME") {
        out.push(PathBuf::from(home).join("playerglobal.swc"));
    }
    out.sort();
    out
}
