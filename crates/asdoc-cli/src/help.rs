//! Reference text for `asdoc` (`ASDoc_en.properties`):
//! `StartMessage`, the version banner and the CLI-help suffix.

/// `VersionInfo.buildMessage` for 4.16.1 (`build 20171115`).
pub const VERSION_LINE: &str = "Version 4.16.1 build 20171115\n";

/// `ASDoc.StartMessage` (`ASDoc_en.properties:21`): banner with a
/// trailing blank line, as on the reference config-error path.
pub const START_MESSAGE: &str = "Apache Flex ASDoc \nVersion 4.16.1 build 20171115\nCopyright 2017 The Apache Software Foundation.\n\n";

/// `compiler.CommandLineHelp` suffix on config/CLI errors.
pub const HELP_SUFFIX: &str = "\nUse 'asdoc -help' for information about using the command line.\n";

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
