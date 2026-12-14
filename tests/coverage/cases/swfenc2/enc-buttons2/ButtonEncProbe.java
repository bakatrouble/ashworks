import flash.swf.*;
import flash.swf.tags.*;
import flash.swf.types.*;
import java.util.*;

/** Direct, deterministic exercise of the button-encoding paths of TagEncoder. */
public class ButtonEncProbe {
  static TagEncoder enc;
  static flash.swf.Dictionary dict;

  static void v(Tag t) { t.visit(enc); }

  static DefineTag chr(String name) {
    DefineBitsLossless b = new DefineBitsLossless(Tag.stagDefineBitsLossless);
    b.name = name;
    b.format = 3;
    b.width = 1;
    b.height = 1;
    b.colorData = new int[]{0};
    b.data = new byte[]{0, 0, 0, 0};
    return b;
  }

  static CXFormWithAlpha cxform() {
    CXFormWithAlpha cx = new CXFormWithAlpha();
    cx.hasMult = true;
    cx.hasAdd = true;
    cx.redMultTerm = 1; cx.greenMultTerm = 2; cx.blueMultTerm = 3; cx.alphaMultTerm = 4;
    cx.redAddTerm = 5; cx.greenAddTerm = 6; cx.blueAddTerm = 7; cx.alphaAddTerm = 8;
    return cx;
  }

  static ButtonRecord rec(DefineTag c, boolean withFilters, boolean withBlend) {
    ButtonRecord r = new ButtonRecord();
    r.hitTest = true; r.down = true; r.over = true; r.up = true;
    r.characterRef = c;
    r.placeDepth = 1;
    r.placeMatrix = new Matrix(0, 0, 1.0, 1.0);
    r.colorTransform = cxform();
    if (withFilters) {
      r.filters = new ArrayList();
      DropShadowFilter d = new DropShadowFilter();
      d.color = 0x112233;
      d.blurX = 1; d.blurY = 1; d.angle = 0; d.distance = 0;
      d.strength = 1; d.flags = 0;
      r.filters.add(d);
    }
    if (withBlend) {
      r.blendMode = 1;
    }
    return r;
  }

  static ButtonCondAction cond(int keyPress) {
    ButtonCondAction c = new ButtonCondAction();
    c.keyPress = keyPress;
    c.overDownToIdle = true;
    c.idleToOverDown = true;
    c.outDownToIdle = true;
    c.outDownToOverDown = true;
    c.overDownToOutDown = true;
    c.overDownToOverUp = true;
    c.overUpToOverDown = true;
    c.overUpToIdle = true;
    c.idleToOverUp = true;
    c.actionList = new ActionList();
    return c;
  }

  static DefineSound sound(int seed) {
    DefineSound s = new DefineSound();
    s.format = 0; s.rate = 2; s.size = 1; s.type = 0;
    s.sampleCount = 1;
    s.data = new byte[]{(byte) seed, 2, 3, 4};
    return s;
  }

  static SoundInfo soundInfo(boolean full) {
    SoundInfo si = new SoundInfo();
    si.syncStop = true;
    si.syncNoMultiple = false;
    if (full) {
      si.inPoint = 1;
      si.outPoint = 9;
      si.loopCount = 2;
      si.records = new long[]{1L, 2L};
    } else {
      // records == null and all optional fields UNINITIALIZED
      si.records = null;
    }
    return si;
  }

  public static void main(String[] args) throws Exception {
    Header h = new Header();
    h.version = 8; h.compressed = false; h.rate = 0x0C00; h.framecount = 1;
    h.size = new Rect(0, 320, 0, 240); h.length = 0;
    enc = new TagEncoder();
    enc.header(h);
    dict = enc.getDictionary();

    DefineTag c1 = chr("c1"), c2 = chr("c2");
    dict.add(c1);
    dict.add(c2);

    // DefineButton v1: encodeButtonRecord's non-DefineButton2 branch and
    // defineButton's single-condAction handling.
    DefineButton b1 = new DefineButton(Tag.stagDefineButton);
    b1.buttonRecords = new ButtonRecord[]{rec(c1, false, false)};
    b1.condActions = new ButtonCondAction[]{cond(0)};
    v(b1);

    // DefineButton2: trackAsMenu bit, button records with filter list and
    // blend mode, and two conditional actions so both the last and the
    // non-last encodeButtonCondAction paths run.
    DefineButton b2 = new DefineButton(Tag.stagDefineButton2);
    b2.trackAsMenu = true;
    b2.buttonRecords = new ButtonRecord[]{rec(c1, true, true), rec(c2, false, false)};
    b2.condActions = new ButtonCondAction[]{cond(1), cond(2)};
    v(b2);

    // DefineButtonSound: all four slots populated with distinct SoundInfo
    // shapes (full, no-records, full, no-records).
    DefineButtonSound bs = new DefineButtonSound();
    bs.button = b2;
    DefineSound s0 = sound(1), s1 = sound(2), s2 = sound(3), s3 = sound(4);
    for (DefineSound s : new DefineSound[]{s0, s1, s2, s3}) {
      dict.add(s);
    }
    bs.sound0 = s0; bs.info0 = soundInfo(true);
    bs.sound1 = s1; bs.info1 = soundInfo(false);
    bs.sound2 = s2; bs.info2 = soundInfo(true);
    bs.sound3 = s3; bs.info3 = soundInfo(false);
    v(bs);

    // Same tag with null sound slots, covering the writeUI16(0) else branches.
    DefineButtonSound bs2 = new DefineButtonSound();
    bs2.button = b2;
    v(bs2);

    enc.setEncoderDictionary(dict);
    enc.finish();
    System.out.println("button encoded " + enc.toByteArray().length + " bytes");
  }
}
