//! Reference text for `compc` (`Mxmlc`-style message catalog bytes):
//! `StartMessage`, the version banner and the CLI-help suffix.
//!
//! Captured from the binary SDK 4.16.1 (`bin/compc`), which prints the
//! same three-line banner as mxmlc but with the `compc` program name.

/// `VersionInfo.buildMessage` for 4.16.1 (`build 20171115`).
pub const VERSION_LINE: &str = "Version 4.16.1 build 20171115\n";

/// `Compc.StartMessage` (`Compc_en.properties`, `program=compc`).
/// The reference prints a trailing blank line before the first error.
pub const START_MESSAGE: &str = "Apache Flex compc (Component Compiler)\nVersion 4.16.1 build 20171115\nCopyright 2017 The Apache Software Foundation.\n\n";

/// `compiler.CommandLineHelp` suffix on config/CLI errors.
pub const HELP_SUFFIX: &str = "\nUse 'compc -help' for information about using the command line.\n";

/// `-version` output.
#[must_use]
pub fn version_string() -> String {
    VERSION_LINE.to_string()
}

/// Start message printed to stdout before help and on config errors.
#[must_use]
pub fn start_message() -> String {
    START_MESSAGE.to_string()
}
