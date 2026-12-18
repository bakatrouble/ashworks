//! Movie-defaults group (defined once via `#[derive(FlexConfig)]`).

use flex_config_derive::FlexConfig;

/// Movie defaults (`-use-network`, `-default-*`).
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct MovieDefaults {
    /// Generate network-accessible SWFs (Java `-use-network`, config
    /// `<use-network>`, default true). `false` clears the
    /// `USE_NETWORK_SANDBOX` `FileAttributes` bit.
    #[flex(compat = "use-network", value_name = "bool")]
    pub use_network: Option<bool>,

    /// Default stage size (Java `-default-size <width> <height>`, config
    /// `<default-size>`); `[SWF(width, height)]` metadata wins over both.
    /// Accepts the `=W,H` comma form and the space-separated form.
    #[flex(compat = "default-size", value_names = ["width", "height"], num_args = "1..=2")]
    pub default_size: Option<Vec<String>>,

    /// Default background color (Java `-default-background-color <int>`,
    /// config `<default-background-color>`); `[SWF(backgroundColor)]` and
    /// the MXML root `backgroundColor` win over it. Accepts `0xRRGGBB`,
    /// `#RRGGBB` or decimal.
    #[flex(compat = "default-background-color", value_name = "int")]
    pub default_background_color: Option<String>,

    /// Default script limits (Java `-default-script-limits
    /// <max-recursion-depth> <max-execution-time>`, config
    /// `<default-script-limits>`); `[SWF]` keys win over both. Accepts the
    /// `=depth,time` comma form and the space-separated form.
    #[flex(compat = "default-script-limits", value_names = ["max-recursion-depth", "max-execution-time"], num_args = "1..=2")]
    pub default_script_limits: Option<Vec<String>>,

    /// Default frame rate (Java `-default-frame-rate <int>`, config
    /// `<default-frame-rate>`); `[SWF(frameRate)]` wins over both.
    #[flex(compat = "default-frame-rate", value_name = "int")]
    pub default_frame_rate: Option<String>,
}
