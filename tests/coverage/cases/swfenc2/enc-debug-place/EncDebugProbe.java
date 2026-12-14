import flash.swf.*;
import flash.swf.tags.*;
import flash.swf.types.*;
import java.util.*;

/** Direct TagEncoder probes for the debug-adjust and miscellaneous tag paths. */
public class EncDebugProbe {
  static TagEncoder enc;
  static flash.swf.Dictionary dict;

  static void v(Tag t) { t.visit(enc); }

  static DefineBitsLossless bitmap() {
    DefineBitsLossless b = new DefineBitsLossless(Tag.stagDefineBitsLossless);
    b.format = 3; b.width = 1; b.height = 1;
    b.colorData = new int[]{0}; b.data = new byte[]{0, 0, 0, 0};
    return b;
  }

  static ButtonRecord rec(DefineTag c) {
    ButtonRecord r = new ButtonRecord();
    r.hitTest = true; r.down = true; r.over = true; r.up = true;
    r.characterRef = c;
    r.placeDepth = 1;
    r.placeMatrix = new Matrix(0, 0, 1.0, 1.0);
    r.colorTransform = new CXFormWithAlpha();
    return r;
  }

  static ButtonCondAction cond() {
    ButtonCondAction c = new ButtonCondAction();
    c.keyPress = 1;
    c.overDownToIdle = true;
    c.actionList = new ActionList();
    return c;
  }

  static PlaceObject place3(DefineTag ref) {
    PlaceObject p = new PlaceObject(Tag.stagPlaceObject3);
    p.flags = (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3) | (1 << 4) |
              (1 << 5) | (1 << 6) | (1 << 7);
    p.flags2 = (1 << 0) | (1 << 1);
    p.depth = 3;
    p.ref = ref;
    p.matrix = new Matrix(0, 0, 1.0, 1.0);
    p.colorTransform = new CXFormWithAlpha();
    p.className = "Cls";
    p.ratio = 5;
    p.name = "inst";
    p.clipDepth = 7;
    p.filters = new ArrayList();
    p.blendMode = 1;
    ClipActions ca = new ClipActions();
    ca.allEventFlags = ClipActionRecord.load;
    ca.clipActionRecords = new ArrayList();
    ClipActionRecord car = new ClipActionRecord();
    car.eventFlags = ClipActionRecord.load;
    car.actionList = new ActionList();
    ca.clipActionRecords.add(car);
    p.clipActions = ca;
    return p;
  }

  public static void main(String[] args) throws Exception {
    Header h = new Header();
    h.version = 8; h.compressed = false; h.rate = 0x0C00; h.framecount = 1;
    h.size = new Rect(0, 320, 0, 240); h.length = 0;
    enc = new TagEncoder();
    enc.header(h);
    dict = enc.getDictionary();
    DefineTag bmp = bitmap();
    dict.add(bmp);

    // Non-debug pass: all optional PlaceObject3 fields and generic tags.
    v(place3(bmp));
    GenericTag ssb = new GenericTag(Tag.stagSoundStreamBlock);
    ssb.data = new byte[]{1, 2, 3};
    v(ssb);
    GenericTag jt = new GenericTag(Tag.stagJPEGTables);
    jt.data = new byte[]{4, 5, 6};
    v(jt);
    GenericTag protect = new GenericTag(Tag.stagProtect);
    protect.data = new byte[]{7, 8};
    v(protect);

    // Enable the DebugEncoder: isDebug() branches now run for the tags below.
    v(new DebugID(new FlashUUID()));

    DefineButton b1 = new DefineButton(Tag.stagDefineButton);
    b1.buttonRecords = new ButtonRecord[]{rec(bmp)};
    b1.condActions = new ButtonCondAction[]{cond()};
    v(b1);

    DefineButton b2 = new DefineButton(Tag.stagDefineButton2);
    b2.buttonRecords = new ButtonRecord[]{rec(bmp)};
    b2.condActions = new ButtonCondAction[]{cond()};
    v(b2);

    DoAction da = new DoAction();
    da.actionList = new ActionList();
    v(da);

    DefineSprite sprite = new DefineSprite();
    dict.add(sprite);
    DoInitAction dia = new DoInitAction();
    dia.sprite = sprite;
    dia.actionList = new ActionList();
    v(dia);

    v(place3(bmp));

    enc.setEncoderDictionary(dict);
    enc.finish();
    System.out.println("debug encoded " + enc.toByteArray().length + " bytes");
  }
}
