//! MIME types dispatched by `WebTierAPI.getCompilers`, in array
//! order. First `is_supported` match wins in the driver's
//! compiler-slot dispatch. (Moved from `flex-compiler-core`'s
//! `api` module in the FLEX-289 split; the driver re-exports it.)

pub const AS: &str = "text/as";
pub const MXML: &str = "text/mxml";
pub const ABC: &str = "application/x-actionscript-bytecode";
pub const FXG: &str = "text/fxg";
pub const PROPERTIES: &str = "text/properties";
pub const CSS: &str = "text/css";
