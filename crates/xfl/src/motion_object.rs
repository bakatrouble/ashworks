//! Modern motion-object spans (`<motionObjectXML>` +
//! `AnimationCore` property curves): typed parse of the
//! properties/bezier keyframes/TimeMaps/Settings a
//! `tweenType="motion object"` frame carries. Malformed
//! authored forms parse to `None` (lowering gates loudly
//! for motion-object spans without a payload).
//!
//! Shapes follow FFDec's `MotionTweenDetector` writer and
//! the JPEXS schema: `Property` elements (nested in
//! `PropertyContainer`s) with `Keyframe` children whose
//! `anchor`/`previous`/`next` are `"time,value"` points
//! (handles are offsets from the keyframe). Property ids
//! in authored files: Motion_X/Y, Rotation_Z, Skew_X/Y,
//! Scale_X/Y, AdvClr_* color channels, Alpha_Amount,
//! filter properties.

use crate::model::RawAttrs;
use crate::timeline::{attr, child, local};
use roxmltree::Node;

/// One `TimeMap` easing definition (`strength` -100..=100
/// in authored range; `type` names follow FFDec
/// `NativeTimeMap` xml names).
#[derive(Debug, Clone, PartialEq)]
pub struct TimeMap {
    pub strength: i32,
    pub type_name: String,
    /// Bounce interval count (0 for non-bounce types).
    pub intervals: i32,
}

/// `AnimationCore` settings affecting evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MotionSettings {
    pub orient_to_path: f64,
    pub xform_pt_x_offset_pct: f64,
    pub xform_pt_y_offset_pct: f64,
    pub xform_pt_z_offset_px: f64,
}

/// One property keyframe: `time` in AnimationCore time
/// units, `anchor` value, and `previous`/`next` handle
/// points as (time-offset, value) from this keyframe.
/// Color/gradient filter keyframes carry packed
/// `value`/`colors`/`indexes` attrs instead of
/// anchor/handles (FFDec `FilterTweenDetector.write`).
#[derive(Debug, Clone, PartialEq)]
pub struct MotionKeyframe {
    pub time: f64,
    pub anchor: f64,
    pub previous: (f64, f64),
    pub next: (f64, f64),
    /// Packed `0xAARRGGBB` golden (filter color
    /// curves; `None` for numeric curves).
    pub color_value: Option<u32>,
    /// Gradient goldens (`colors`/`indexes` attrs,
    /// FFDec writeGradient form; `None` otherwise).
    pub gradient_colors: Option<Vec<u32>>,
    pub gradient_indexes: Option<Vec<u8>>,
}

/// One animated property (`Motion_X`, `Scale_Y`, ...).
#[derive(Debug, Clone, PartialEq)]
pub struct MotionProperty {
    pub id: String,
    pub enabled: bool,
    pub ignore_time_map: Option<bool>,
    pub time_map_index: Option<usize>,
    pub keyframes: Vec<MotionKeyframe>,
    pub raw_attrs: RawAttrs,
}

/// Parsed `<AnimationCore>` for one motion-object span.
#[derive(Debug, Clone, PartialEq)]
pub struct MotionObject {
    pub time_scale: f64,
    pub duration: f64,
    pub time_maps: Vec<TimeMap>,
    pub settings: MotionSettings,
    pub properties: Vec<MotionProperty>,
}

fn num(node: Node, name: &str) -> Option<f64> {
    attr(node, name)?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

fn point(raw: &str) -> Option<(f64, f64)> {
    let (time, value) = raw.split_once(',')?;
    Some((
        time.trim().parse::<f64>().ok().filter(|v| v.is_finite())?,
        value.trim().parse::<f64>().ok().filter(|v| v.is_finite())?,
    ))
}

fn parse_packed_color(raw: &str) -> Option<u32> {
    let hex = raw.trim().strip_prefix("0x")?;
    u32::from_str_radix(hex, 16).ok()
}

fn parse_keyframe(node: Node) -> Option<MotionKeyframe> {
    let time = num(node, "timevalue")?;
    if let (Some(colors), Some(indexes)) = (attr(node, "colors"), attr(node, "indexes")) {
        let gradient_colors = colors
            .split(',')
            .map(|s| parse_packed_color(s.trim()))
            .collect::<Option<Vec<_>>>()?;
        let gradient_indexes = indexes
            .split(',')
            .map(|s| s.trim().parse::<u8>().ok())
            .collect::<Option<Vec<_>>>()?;
        if gradient_colors.len() != gradient_indexes.len() || gradient_colors.is_empty() {
            return None;
        }
        return Some(MotionKeyframe {
            time,
            anchor: 0.0,
            previous: (0.0, 0.0),
            next: (0.0, 0.0),
            color_value: None,
            gradient_colors: Some(gradient_colors),
            gradient_indexes: Some(gradient_indexes),
        });
    }
    if let Some(raw) = attr(node, "value") {
        return Some(MotionKeyframe {
            time,
            anchor: 0.0,
            previous: (0.0, 0.0),
            next: (0.0, 0.0),
            color_value: Some(parse_packed_color(raw)?),
            gradient_colors: None,
            gradient_indexes: None,
        });
    }
    Some(MotionKeyframe {
        time,
        anchor: point(attr(node, "anchor")?)?.1,
        previous: point(attr(node, "previous")?)?,
        next: point(attr(node, "next")?)?,
        color_value: None,
        gradient_colors: None,
        gradient_indexes: None,
    })
}

fn parse_property(node: Node) -> Option<MotionProperty> {
    let ignore_time_map = match attr(node, "ignoreTimeMap") {
        None => None,
        Some("1") => Some(true),
        Some("0") => Some(false),
        Some(_) => return None,
    };
    let time_map_index = match attr(node, "TimeMapIndex") {
        None => None,
        Some(raw) => Some(raw.trim().parse::<usize>().ok()?),
    };
    let mut keyframes = Vec::new();
    for child_node in node.children().filter(|c| local(*c) == "Keyframe") {
        keyframes.push(parse_keyframe(child_node)?);
    }
    Some(MotionProperty {
        id: attr(node, "id")?.to_string(),
        enabled: attr(node, "enabled") != Some("0"),
        ignore_time_map,
        time_map_index,
        keyframes,
        raw_attrs: crate::timeline::raw_attrs(node),
    })
}

/// Parse the frame's `<motionObjectXML><AnimationCore>`
/// payload; `None` when absent or malformed.
pub(crate) fn parse_motion_object(frame: Node) -> Option<MotionObject> {
    let core = child(frame, "motionObjectXML")?;
    let core = child(core, "AnimationCore")?;
    let time_scale = num(core, "TimeScale")?;
    if time_scale <= 0.0 {
        return None;
    }
    let duration = num(core, "duration")?;
    let mut time_maps = Vec::new();
    for node in core.children().filter(|c| local(*c) == "TimeMap") {
        time_maps.push(TimeMap {
            strength: attr(node, "strength")?.trim().parse::<i32>().ok()?,
            type_name: attr(node, "type")?.to_string(),
            intervals: match attr(node, "intervals") {
                None => 0,
                Some(raw) => raw.trim().parse::<i32>().ok()?,
            },
        });
    }
    let mut settings = MotionSettings::default();
    if let Some(meta) = child(core, "metadata")
        && let Some(node) = child(meta, "Settings")
    {
        // Missing attrs default to 0; present-but-unparseable gates.
        let opt = |name: &str| match attr(node, name) {
            None => Some(0.0),
            Some(_) => num(node, name),
        };
        settings = MotionSettings {
            orient_to_path: opt("orientToPath")?,
            xform_pt_x_offset_pct: opt("xformPtXOffsetPct")?,
            xform_pt_y_offset_pct: opt("xformPtYOffsetPct")?,
            xform_pt_z_offset_px: opt("xformPtZOffsetPixels")?,
        };
    }
    let mut properties = Vec::new();
    for node in core.descendants().filter(|n| local(*n) == "Property") {
        properties.push(parse_property(node)?);
    }
    Some(MotionObject {
        time_scale,
        duration,
        time_maps,
        settings,
        properties,
    })
}
