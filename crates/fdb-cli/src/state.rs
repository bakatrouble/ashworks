//! Client-side fdb session state that does not need a player:
//! convenience `$`-variables, source search directories, the launch
//! target recorded by `file`/`run`, and client-side breakpoint /
//! display tables (mirrors `DebugCLI`'s `m_breakpoints`,
//! `m_displays`, `m_sourceDirectories`).

use std::collections::BTreeMap;

/// Playback/debug endpoints from `DProtocol.java`.
pub const DEBUG_PORT: u16 = 7935;
pub const DEBUG_CONNECT_PORT: u16 = 7936;

/// DebugCLI protocol version string (`VERSION = "82"`).
pub const FDB_VERSION: &str = "82";

/// One client-side breakpoint record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breakpoint {
    /// 1-based breakpoint number (`$bpnum` tracks the last defined).
    pub number: usize,
    /// Location text as typed (`file:line`, `func`, or `#n:line`).
    pub location: String,
    /// Conditional expression from `condition`, if any.
    pub condition: Option<String>,
    /// Commands run when hit (from `commands`), if any.
    pub commands: Vec<String>,
    /// Whether the breakpoint is enabled.
    pub enabled: bool,
    /// Whether the hit should print the stop banner (`silent` first
    /// line in `commands` clears this).
    pub silent: bool,
}

/// One auto-display expression (`display`/`undisplay`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayEntry {
    pub number: usize,
    pub expression: String,
    pub enabled: bool,
}

/// Offline CLI state.
#[derive(Debug)]
pub struct CliState {
    /// Convenience variables (`$name` → value text).
    pub properties: BTreeMap<String, String>,
    /// Source search directories (`directory`/`show directories`).
    pub source_directories: Vec<String>,
    /// Application recorded by `file` (not yet started).
    pub launch_uri: Option<String>,
    /// Port recorded by `-p` or `connect <port>`.
    pub connect_port: Option<u16>,
    /// Working directory captured at startup (`pwd`).
    pub working_directory: String,
    /// Client-side breakpoints, in definition order.
    pub breakpoints: Vec<Breakpoint>,
    /// Client-side auto-display expressions.
    pub displays: Vec<DisplayEntry>,
    /// Whether a player session is attached (false until slice 4
    /// wires the DJAPI transport).
    pub connected: bool,
}

impl CliState {
    #[must_use]
    pub fn new(working_directory: String) -> Self {
        let mut properties = BTreeMap::new();
        for (name, value) in [
            ("listsize", "10"),
            ("columnwrap", "0"),
            ("infostackshowthis", "1"),
            ("invokegetters", "1"),
            ("displayattributes", "0"),
            ("bpnum", "0"),
            ("listline", "0"),
            ("listmodule", ""),
        ] {
            properties.insert(format!("${name}"), value.to_string());
        }
        Self {
            properties,
            source_directories: Vec::new(),
            launch_uri: None,
            connect_port: None,
            working_directory,
            breakpoints: Vec::new(),
            displays: Vec::new(),
            connected: false,
        }
    }

    /// Next breakpoint number (`$bpnum + 1`), updating `$bpnum`.
    pub fn next_breakpoint_number(&mut self) -> usize {
        let number = self
            .properties
            .get("$bpnum")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0)
            + 1;
        self.properties
            .insert("$bpnum".to_string(), number.to_string());
        number
    }
}
