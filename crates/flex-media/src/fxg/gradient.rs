#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "Java FXGMatrix/TypeHelper port: (int) casts truncate toward zero by design; twip bounds are canvas-bounded"
)]
use super::classify::parse_f32;
use super::tree::FxgNode;

/// Twip bounds as `(x_min, x_max, y_min, y_max)` — Java `Rect` field order.
pub(crate) type TwipBounds = (i32, i32, i32, i32);

const TWIPS_PER_PIXEL: f64 = 20.0;
const GRADIENT_SQUARE: f64 = 32768.0;
const GRADIENT_DIMENSION: f64 = 1638.4;

/// Java `FXGMatrix` (`com.adobe.internal.fxg.types.FXGMatrix`) in f64:
/// `concat` is `this ∘ other` under the (a,b,c,d,tx,ty) layout where
/// `x' = a·x + c·y + tx`, `y' = b·x + d·y + ty`; `translate` adds directly.
#[derive(Debug, Clone, Copy)]
struct FxgMatrix {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    tx: f64,
    ty: f64,
}

impl FxgMatrix {
    fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: 0.0,
            ty: 0.0,
        }
    }

    #[allow(
        clippy::many_single_char_names,
        reason = "Java FXGMatrix field-for-field port (a,b,c,d,tx,ty)"
    )]
    fn concat(&mut self, m: &FxgMatrix) {
        let (a, b, c, d, tx, ty) = (self.a, self.b, self.c, self.d, self.tx, self.ty);
        self.a = a * m.a + b * m.c;
        self.b = a * m.b + b * m.d;
        self.c = c * m.a + d * m.c;
        self.d = c * m.b + d * m.d;
        self.tx = tx * m.a + ty * m.c + m.tx;
        self.ty = tx * m.b + ty * m.d + m.ty;
    }

    fn scale(&mut self, sx: f64, sy: f64) {
        self.concat(&FxgMatrix {
            a: sx,
            b: 0.0,
            c: 0.0,
            d: sy,
            tx: 0.0,
            ty: 0.0,
        });
    }

    fn rotate(&mut self, angle_deg: f64) {
        let rad = angle_deg * std::f64::consts::PI / 180.0;
        let (cos, sin) = (rad.cos(), rad.sin());
        self.concat(&FxgMatrix {
            a: cos,
            b: sin,
            c: -sin,
            d: cos,
            tx: 0.0,
            ty: 0.0,
        });
    }

    fn translate(&mut self, dx: f64, dy: f64) {
        self.tx += dx;
        self.ty += dy;
    }

    /// Java `toSWFMatrix` (`FXGMatrix.java:195-218`): `(int)`
    /// truncation on every component, and the scale section is
    /// omitted when `a == 0 && d == 0` (`hasScale = a != 0 || d != 0`),
    /// which readers decode as the identity scale — emulated here by
    /// emitting `1.0` for a fully zero scale pair.
    fn to_swf(self) -> swf::Matrix {
        let (a, d) = if self.a == 0.0 && self.d == 0.0 {
            (1.0, 1.0)
        } else {
            (self.a, self.d)
        };
        swf::Matrix {
            a: swf::Fixed16::from_f64(a),
            b: swf::Fixed16::from_f64(self.b),
            c: swf::Fixed16::from_f64(self.c),
            d: swf::Fixed16::from_f64(d),
            tx: swf::Twips::new((self.tx * TWIPS_PER_PIXEL) as i32),
            ty: swf::Twips::new((self.ty * TWIPS_PER_PIXEL) as i32),
        }
    }
}

fn opt(node: &FxgNode, name: &str) -> Option<f64> {
    node.attr(name).and_then(|v| v.parse::<f64>().ok())
}

/// `<Matrix>` child coefficients with Java `MatrixNode` defaults
/// (a=d=1, b=c=tx=ty=0).
fn matrix_node(node: &FxgNode) -> Option<FxgMatrix> {
    let m = node.children.iter().find(|c| c.name == "Matrix")?;
    let get = |k: &str, default: f64| opt(m, k).unwrap_or(default);
    Some(FxgMatrix {
        a: get("a", 1.0),
        b: get("b", 0.0),
        c: get("c", 0.0),
        d: get("d", 1.0),
        tx: get("tx", 0.0),
        ty: get("ty", 0.0),
    })
}

/// Java `TypeHelper.linearGradientMatrix` (f64 semantics via f32-parsed
/// attributes; `bounds` are twips as in Java `Rect`).
pub(crate) fn linear_gradient_matrix(node: &FxgNode, bounds: &TwipBounds) -> swf::Matrix {
    let (x_min, x_max, y_min, y_max) = *bounds;
    let mut matrix = FxgMatrix::identity();
    if let Some(node_matrix) = matrix_node(node) {
        matrix.translate(GRADIENT_DIMENSION / 2.0, GRADIENT_DIMENSION / 2.0);
        matrix.scale(1.0 / GRADIENT_DIMENSION, 1.0 / GRADIENT_DIMENSION);
        matrix.concat(&node_matrix);
        return matrix.to_swf();
    }
    let width = f64::from(x_max - x_min) / TWIPS_PER_PIXEL;
    let height = f64::from(y_max - y_min) / TWIPS_PER_PIXEL;
    let rotation = opt(node, "rotation").unwrap_or(0.0);
    let mut tx = opt(node, "x").unwrap_or(f64::NAN);
    let mut ty = opt(node, "y").unwrap_or(f64::NAN);
    let mut scale_x = opt(node, "scaleX").unwrap_or(f64::NAN);
    if scale_x.is_nan() {
        if rotation % 90.0 == 0.0 {
            scale_x = if rotation % 180.0 == 0.0 {
                width
            } else {
                height
            };
        } else {
            let mut normalized = rotation % 360.0;
            if normalized < 0.0 {
                normalized += 360.0;
            }
            normalized %= 180.0;
            if normalized > 90.0 {
                normalized = 180.0 - normalized;
            }
            let mut side = width;
            let hypotenuse = (width * width + height * height).sqrt();
            let hypotenuse_angle = (width / hypotenuse).acos() * 180.0 / std::f64::consts::PI;
            if normalized > hypotenuse_angle {
                normalized = 90.0 - normalized;
                side = height;
            }
            scale_x = side / (normalized / 180.0 * std::f64::consts::PI).cos();
        }
    }
    if !tx.is_nan() && ty.is_nan() {
        ty = 0.0;
    }
    if tx.is_nan() && !ty.is_nan() {
        tx = 0.0;
    }
    if !tx.is_nan() && !ty.is_nan() {
        let half = GRADIENT_SQUARE / (2.0 * TWIPS_PER_PIXEL);
        matrix.translate(half, half);
    }
    if scale_x.abs() < 2.0 {
        scale_x = if scale_x < 0.0 { -2.0 } else { 2.0 };
    }
    scale_x = (scale_x * TWIPS_PER_PIXEL) / GRADIENT_SQUARE;
    matrix.scale(scale_x, 1.0);
    matrix.rotate(rotation);
    if tx.is_nan() {
        tx = width / 2.0 + f64::from(x_min) / TWIPS_PER_PIXEL;
    }
    if ty.is_nan() {
        ty = height / 2.0 + f64::from(y_min) / TWIPS_PER_PIXEL;
    }
    matrix.translate(tx, ty);
    matrix.to_swf()
}

/// Java `TypeHelper.radialGradientMatrix`.
pub(crate) fn radial_gradient_matrix(node: &FxgNode, bounds: &TwipBounds) -> swf::Matrix {
    let (x_min, x_max, y_min, y_max) = *bounds;
    if let Some(m) = matrix_node(node) {
        let mut fxg = FxgMatrix {
            tx: 0.0,
            ty: 0.0,
            ..m
        };
        let s = TWIPS_PER_PIXEL / GRADIENT_SQUARE;
        fxg.scale(s, s);
        fxg.translate(m.tx, m.ty);
        return fxg.to_swf();
    }
    let w = opt(node, "scaleX").map_or(f64::from(x_max - x_min), |v| v * TWIPS_PER_PIXEL);
    let h = opt(node, "scaleY").map_or(f64::from(y_max - y_min), |v| v * TWIPS_PER_PIXEL);
    let tx = opt(node, "x").unwrap_or(f64::from(x_max + x_min) / (2.0 * TWIPS_PER_PIXEL));
    let ty = opt(node, "y").unwrap_or(f64::from(y_max + y_min) / (2.0 * TWIPS_PER_PIXEL));
    let mut matrix = FxgMatrix::identity();
    matrix.scale(w / GRADIENT_SQUARE, h / GRADIENT_SQUARE);
    let rotation = opt(node, "rotation").unwrap_or(0.0);
    if rotation != 0.0 {
        matrix.rotate(rotation);
    }
    matrix.translate(tx, ty);
    matrix.to_swf()
}

/// `spreadMethod` (Java `SpreadMethod` ordinals match SWF spread modes).
pub(crate) fn spread_mode(node: &FxgNode) -> swf::GradientSpread {
    match node.attr("spreadMethod") {
        Some("reflect") => swf::GradientSpread::Reflect,
        Some("repeat") => swf::GradientSpread::Repeat,
        _ => swf::GradientSpread::Pad,
    }
}

/// `interpolationMethod` (`rgb` default, `linearRGB`).
pub(crate) fn interpolation_mode(node: &FxgNode) -> swf::GradientInterpolation {
    match node.attr("interpolationMethod") {
        Some("linearRGB") => swf::GradientInterpolation::LinearRgb,
        _ => swf::GradientInterpolation::Rgb,
    }
}

/// Focal ratio as f32 for the focal-gradient record (Java stores the
/// parsed double into a float field).
pub(crate) fn focal_ratio(node: &FxgNode) -> f32 {
    parse_f32(node.attr("focalPointRatio"), 0.0).clamp(-1.0, 1.0)
}

/// Java `TypeHelper.bitmapFillMatrix` for a `BitmapFill` node:
/// `img_w`/`img_h` are the image size in pixels (`DefineBits` width).
/// In v2 scale mode the unset scale is `pathBounds(twips)/img(px)`;
/// otherwise it is 20 (twips per pixel), scaled by explicit attrs.
pub(crate) fn bitmap_fill_matrix(
    node: &FxgNode,
    img_w: u32,
    img_h: u32,
    bounds: &TwipBounds,
    v1: bool,
) -> swf::Matrix {
    bitmap_fill_fxg(node, img_w, img_h, bounds, v1).to_swf()
}

/// FXG-space `bitmapFillMatrix` (the clip-mask derivation below
/// consumes the unquantized components).
fn bitmap_fill_fxg(
    node: &FxgNode,
    img_w: u32,
    img_h: u32,
    bounds: &TwipBounds,
    v1: bool,
) -> FxgMatrix {
    if let Some(m) = matrix_node(node) {
        let mut fxg = FxgMatrix {
            tx: 0.0,
            ty: 0.0,
            ..m
        };
        fxg.scale(TWIPS_PER_PIXEL, TWIPS_PER_PIXEL);
        fxg.translate(m.tx, m.ty);
        return fxg;
    }
    let (x_min, x_max, y_min, y_max) = *bounds;
    // Java: the scale branch condition is an identity comparison
    // (`fill.getFileVersion() != FXGVersion.v1_0`,
    // `TypeHelper.java:266`); parsed versions are fresh
    // `FXGVersion.newInstance` allocations (`FXGVersion.java:71-74`),
    // never the `v1_0` singleton, and a v1 document's `fillMode`
    // attribute is ignored at parse (`BitmapFillNode.java:156-157`),
    // leaving the SCALE default. Effectively the scale branch runs
    // for every v1 fill and for v2 scale fills.
    let scale_mode = v1 || node.attr("fillMode").unwrap_or("scale") == "scale";
    let tx = opt(node, "x").unwrap_or(f64::from(x_min) / TWIPS_PER_PIXEL);
    let ty = opt(node, "y").unwrap_or(f64::from(y_min) / TWIPS_PER_PIXEL);
    let scale = |attr: &str, span_twips: i32, img_px: u32| match opt(node, attr) {
        Some(v) => TWIPS_PER_PIXEL * v,
        None if scale_mode => f64::from(span_twips) / f64::from(img_px.max(1)),
        None => TWIPS_PER_PIXEL,
    };
    let mut matrix = FxgMatrix::identity();
    matrix.scale(
        scale("scaleX", x_max - x_min, img_w),
        scale("scaleY", y_max - y_min, img_h),
    );
    let mut angle = opt(node, "rotation").unwrap_or(0.0);
    while angle < 0.0 {
        angle += 360.0;
    }
    angle %= 360.0;
    matrix.rotate(angle);
    matrix.translate(tx, ty);
    matrix
}

/// Java clip-mask matrix for a clipped bitmap fill
/// (`FXG2SWFTranscoder.java:925-928`): the `bitmapFillMatrix` linear
/// part scaled by `1/TWIPS_PER_PIXEL`, translation reset to the fill
/// matrix's own. The clip shape (the image-sized rect) is placed with
/// it inside the `BitmapFill_Clip` sprite.
pub(crate) fn bitmap_clip_matrix(
    node: &FxgNode,
    img_w: u32,
    img_h: u32,
    bounds: &TwipBounds,
    v1: bool,
) -> swf::Matrix {
    let bm = bitmap_fill_fxg(node, img_w, img_h, bounds, v1);
    let mut clip = FxgMatrix {
        tx: 0.0,
        ty: 0.0,
        ..bm
    };
    clip.scale(1.0 / TWIPS_PER_PIXEL, 1.0 / TWIPS_PER_PIXEL);
    clip.translate(bm.tx, bm.ty);
    clip.to_swf()
}
