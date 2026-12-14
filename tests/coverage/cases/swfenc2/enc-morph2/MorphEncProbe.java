import flash.swf.*;
import flash.swf.tags.*;
import flash.swf.types.*;
import java.util.*;

/** Direct, deterministic exercise of the morph-shape encoding paths of TagEncoder. */
public class MorphEncProbe {
  static TagEncoder enc;
  static flash.swf.Dictionary dict;

  static void v(Tag t) { t.visit(enc); }

  static DefineBits bitmap(String name) {
    DefineBits b = new DefineBits(Tag.stagDefineBits);
    b.name = name;
    b.data = new byte[]{(byte) 0xff, (byte) 0xd8, (byte) 0xff, (byte) 0xd9};
    return b;
  }

  static MorphGradRecord grad(int startRatio, int endRatio) {
    MorphGradRecord g = new MorphGradRecord();
    g.startRatio = startRatio;
    g.endRatio = endRatio;
    g.startColor = 0x111111;
    g.endColor = 0x222222;
    return g;
  }

  static MorphFillStyle fill(int type, DefineBits bitmap) {
    MorphFillStyle f = new MorphFillStyle();
    f.type = type;
    f.startColor = 0x112233;
    f.endColor = 0x445566;
    switch (type) {
      case FillStyle.FILL_GRADIENT:
      case FillStyle.FILL_RADIAL_GRADIENT:
      case FillStyle.FILL_FOCAL_RADIAL_GRADIENT:
        f.startGradientMatrix = new Matrix(0, 0, 1.0, 1.0);
        f.endGradientMatrix = new Matrix(0, 0, 1.0, 1.0);
        f.gradRecords = new MorphGradRecord[]{grad(0, 0), grad(128, 255)};
        f.ratio1 = 1;
        f.ratio2 = 2;
        break;
      default:
        if ((type & FillStyle.FILL_BITS) != 0) {
          f.bitmap = bitmap;
          f.startBitmapMatrix = new Matrix(0, 0, 1.0, 1.0);
          f.endBitmapMatrix = new Matrix(0, 0, 1.0, 1.0);
        }
        break;
    }
    return f;
  }

  static MorphLineStyle line(int jointStyle, boolean hasFill, MorphFillStyle fill) {
    MorphLineStyle l = new MorphLineStyle();
    l.startWidth = 1;
    l.endWidth = 2;
    l.startCapsStyle = 1;
    l.endCapsStyle = 1;
    l.jointStyle = jointStyle;
    l.hasFill = hasFill;
    l.noHScale = false;
    l.noVScale = false;
    l.pixelHinting = false;
    l.noClose = false;
    l.miterLimit = 4;
    l.startColor = 0x111111;
    l.endColor = 0x222222;
    l.fillType = fill;
    return l;
  }

  static Shape shape() {
    Shape s = new Shape();
    s.shapeRecords = new ArrayList();
    return s;
  }

  static DefineMorphShape morph(int code, MorphFillStyle[] fills, MorphLineStyle[] lines) {
    DefineMorphShape m = new DefineMorphShape(code);
    m.startBounds = new Rect(0, 100, 0, 100);
    m.endBounds = new Rect(0, 100, 0, 100);
    m.startEdgeBounds = new Rect(0, 100, 0, 100);
    m.endEdgeBounds = new Rect(0, 100, 0, 100);
    m.reserved = 0;
    m.usesNonScalingStrokes = true;
    m.usesScalingStrokes = true;
    m.fillStyles = fills;
    m.lineStyles = lines;
    m.startEdges = shape();
    m.endEdges = shape();
    return m;
  }

  public static void main(String[] args) throws Exception {
    Header h = new Header();
    h.version = 8; h.compressed = false; h.rate = 0x0C00; h.framecount = 1;
    h.size = new Rect(0, 320, 0, 240); h.length = 0;
    enc = new TagEncoder();
    enc.header(h);
    dict = enc.getDictionary();

    DefineBits bm1 = bitmap("bm1"), bm2 = bitmap("bm2"), bm3 = bitmap("bm3"), bm4 = bitmap("bm4");
    dict.add(bm1); dict.add(bm2); dict.add(bm3); dict.add(bm4);

    // DefineMorphShape (v1): all fill-style kinds, line styles with and
    // without a fill, plus the miter-limit branch.
    MorphFillStyle solid = fill(FillStyle.FILL_SOLID, null);
    MorphFillStyle focal = fill(FillStyle.FILL_FOCAL_RADIAL_GRADIENT, null);
    MorphFillStyle[] fills1 = new MorphFillStyle[]{
      solid,
      fill(FillStyle.FILL_GRADIENT, null),
      fill(FillStyle.FILL_RADIAL_GRADIENT, null),
      focal,
      fill(FillStyle.FILL_BITS, bm1),
      fill(FillStyle.FILL_BITS | FillStyle.FILL_BITS_CLIP, bm2),
      fill(FillStyle.FILL_BITS | FillStyle.FILL_BITS_NOSMOOTH, bm3),
      fill(FillStyle.FILL_BITS | FillStyle.FILL_BITS_CLIP | FillStyle.FILL_BITS_NOSMOOTH, bm4),
      fill(FillStyle.FILL_VECTOR_PATTERN, null), // unhandled type: assert(false) default arm
    };
    MorphLineStyle[] lines1 = new MorphLineStyle[]{
      line(0, false, null),
      line(2, true, solid),
    };
    v(morph(Tag.stagDefineMorphShape, fills1, lines1));

    // DefineMorphShape2: edge bounds + reserved flags, focal ratio fields,
    // and the morph2 line-style flag block.
    MorphFillStyle[] fills2 = new MorphFillStyle[]{
      focal,
      fill(FillStyle.FILL_BITS | FillStyle.FILL_BITS_CLIP, bm2),
      fill(FillStyle.FILL_BITS | FillStyle.FILL_BITS_NOSMOOTH, bm3),
    };
    MorphLineStyle[] lines2 = new MorphLineStyle[]{
      line(2, true, focal),
      line(0, false, null),
    };
    v(morph(Tag.stagDefineMorphShape2, fills2, lines2));

    // Long style arrays: the count >= 0xFF branches of encodeMorphFillstyles
    // and encodeMorphLinestyles.
    MorphFillStyle[] manyFills = new MorphFillStyle[255];
    for (int i = 0; i < manyFills.length; i++) {
      manyFills[i] = solid;
    }
    MorphLineStyle[] manyLines = new MorphLineStyle[255];
    for (int i = 0; i < manyLines.length; i++) {
      manyLines[i] = line(0, false, null);
    }
    v(morph(Tag.stagDefineMorphShape2, manyFills, manyLines));

    enc.setEncoderDictionary(dict);
    enc.finish();
    System.out.println("morph encoded " + enc.toByteArray().length + " bytes");
  }
}
