// Build script for `flex-fdb`: generates the AsyncAPI 3
// document for `flex debug --ws` (FLEX-312) with oas-forge
// from the `@asyncapi` / `@channel` / `@openapi` doc comments
// on the `ws_*` types, writing `OUT_DIR/asyncapi.json` (the
// library exposes it as `flex_fdb::ASYNCAPI_JSON`).
//
// The published spec is checked in at `asyncapi.json` next to
// this file; `tests/unit/ws_asyncapi.rs` fails on drift
// between the two (regenerate with
// `FLEX_UPDATE_ASYNCAPI=1 cargo nextest run -p flex-fdb
// ws_asyncapi`). Generation errors fail the build.

use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        panic!("flex-fdb AsyncAPI generation failed: {error}");
    }
}

fn run() -> Result<(), String> {
    let out_dir = std::env::var("OUT_DIR").map_err(|error| format!("OUT_DIR: {error}"))?;
    let path = PathBuf::from(out_dir).join("asyncapi.json");
    oas_forge::Generator::new()
        .input("src")
        .output_asyncapi(&path)
        .emit_cargo_directives(true)
        .generate()
        .map_err(|error| error.to_string())?;
    Ok(())
}
