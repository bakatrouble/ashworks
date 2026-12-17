//! Banner + usage text. Option lines mirror the reference tool's
//! help (see `docs/workflow/fontswf.md` §2); the banner identifies
//! this open replacement instead of reproducing the proprietary
//! Adobe version/copyright lines.

/// First line printed by every invocation mode.
pub const BANNER: &str = "fontswf (open replacement for the Adobe Font SWF Conversion Utility)\n";

/// Usage block printed for `-help` and for a missing input path.
/// The `Example:` line is the reference tool's own example.
pub const USAGE: &str = "\
Usage: fontswf [options] <Font File>
options:
  -a, -alias <name>             - set the font alias (defaults to font family name)
  -b, -bold                     - treat the font as bold
  -i, -italic                   - treat the font as italic
  -o, -output <file path>       - specify the SWF output file path
  -u, -unicode-range <range>    - set a unicode character range (default is '*' which includes all characters)
  -3                            - generate DefineFont3 SWF tag
  -4                            - generate DefineFont4 SWF tag (default)
  -aaa, -advanced-anti-aliasing [true|false] - toggle advanced anti-aliasing for DefineFont3 fonts (default is true)

Example:
  fontswf -4 -u U+0020-007F -bold -o C:/temp/myboldfont.swf C:/assets/fonts/myboldfont.ttf
";
