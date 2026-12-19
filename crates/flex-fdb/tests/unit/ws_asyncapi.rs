//! AsyncAPI drift check (FLEX-312): the checked-in
//! `crates/flex-fdb/asyncapi.json` must match the document
//! `oas-forge` generates from the current `ws_*` doc
//! comments at build time. Regenerate with
//! `FLEX_UPDATE_ASYNCAPI=1 cargo nextest run -p flex-fdb
//! ws_asyncapi`.

use std::path::PathBuf;

fn checked_in_spec_path() -> PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let candidate = PathBuf::from(dir).join("asyncapi.json");
        if candidate.is_file() {
            return candidate;
        }
    }
    let cwd = std::env::current_dir().expect("cwd");
    for ancestor in cwd.ancestors() {
        let candidate = ancestor.join("crates/flex-fdb/asyncapi.json");
        if candidate.is_file() {
            return candidate;
        }
        let direct = ancestor.join("asyncapi.json");
        if direct.is_file() && ancestor.ends_with("flex-fdb") {
            return direct;
        }
    }
    panic!(
        "could not locate checked-in asyncapi.json from {}",
        cwd.display()
    );
}

#[test]
fn asyncapi_spec_matches_generated() {
    let path = checked_in_spec_path();
    if std::env::var_os("FLEX_UPDATE_ASYNCAPI").is_some() {
        std::fs::write(&path, flex_fdb::ASYNCAPI_JSON).expect("rewrite asyncapi.json");
        return;
    }
    let checked = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    assert_eq!(
        checked.trim(),
        flex_fdb::ASYNCAPI_JSON.trim(),
        "asyncapi.json drifted from the doc comments; regenerate with \
         FLEX_UPDATE_ASYNCAPI=1 cargo nextest run -p flex-fdb ws_asyncapi"
    );
    let document: serde_json::Value =
        serde_json::from_str(flex_fdb::ASYNCAPI_JSON).expect("generated spec parses as JSON");
    assert_eq!(document["asyncapi"], "3.0.0");
    assert!(
        document["channels"]["debug"].is_object(),
        "debug channel present"
    );
    assert!(
        document["components"]["schemas"]["RequestEnvelope"].is_object(),
        "request envelope schema present"
    );
    assert!(
        document["components"]["schemas"]["SetBreakpointParams"].is_object(),
        "per-method params schemas present"
    );
}
