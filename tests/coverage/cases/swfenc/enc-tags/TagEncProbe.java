import flash.swf.*;
import flash.swf.tags.*;
import flash.swf.types.*;
import java.util.*;

/** Direct, deterministic exercise of TagEncoder methods that the AS2 decode path cannot reach. */
public class TagEncProbe {
  static TagEncoder enc;
  static flash.swf.Dictionary dict;
  static void v(Tag t) { t.visit(enc); }

  public static void main(String[] args) throws Exception {
    Header h = new Header();
    h.version = 8; h.compressed = false; h.rate = 0x0C00; h.framecount = 1;
    h.size = new Rect(0, 320, 0, 240); h.length = 0;
    enc = new TagEncoder();
    enc.header(h);
    dict = enc.getDictionary();

    // ImportAssets / ImportAssets2
    ImportAssets ia = new ImportAssets(Tag.stagImportAssets);
    ia.url = "lib.swf"; ia.importRecords = new ArrayList<ImportRecord>();
    for (int i = 0; i < 2; i++) { ImportRecord r = new ImportRecord(); r.name = "sym" + i; ia.importRecords.add(r); }
    v(ia);
    ImportAssets ia2 = new ImportAssets(Tag.stagImportAssets2);
    ia2.url = "lib2.swf"; ia2.downloadNow = true; ia2.importRecords = new ArrayList<ImportRecord>();
    ImportRecord r2 = new ImportRecord(); r2.name = "s2"; ia2.importRecords.add(r2);
    v(ia2);

    // SoundStreamHead (PCM + MP3) and SoundStreamHead2
    for (int code : new int[]{Tag.stagSoundStreamHead, Tag.stagSoundStreamHead2}) {
      for (int comp : new int[]{0, SoundStreamHead.sndCompressMP3}) {
        SoundStreamHead sh = new SoundStreamHead(code);
        sh.playbackRate = 2; sh.playbackSize = 1; sh.playbackType = 0;
        sh.compression = comp; sh.streamRate = 2; sh.streamSize = 1; sh.streamType = 0;
        sh.streamSampleCount = 10; sh.latencySeek = 1;
        v(sh);
      }
    }

    // DefineSound + StartSound (soundInfo with all optional fields)
    DefineSound ds = new DefineSound();
    ds.format = 0; ds.rate = 2; ds.size = 1; ds.type = 0; ds.sampleCount = 4; ds.data = new byte[]{1,2,3,4};
    dict.add(ds);
    SoundInfo si = new SoundInfo();
    si.syncStop = true; si.syncNoMultiple = false; si.inPoint = 1; si.outPoint = 9;
    si.loopCount = 2; si.records = new long[]{1L, 2L};
    StartSound ss = new StartSound(); ss.sound = ds; ss.soundInfo = si;
    v(ss);
    SoundInfo si2 = new SoundInfo(); si2.syncStop = true; si2.syncNoMultiple = true;
    StartSound ss2 = new StartSound(); ss2.sound = ds; ss2.soundInfo = si2;
    v(ss2);

    // DefineVideoStream
    DefineVideoStream vs = new DefineVideoStream();
    vs.numFrames = 1; vs.width = 16; vs.height = 16; vs.deblocking = 1; vs.smoothing = true; vs.codecID = 0;
    v(vs);

    // DefineFont4 (with and without data)
    for (boolean data : new boolean[]{false, true}) {
      DefineFont4 f4 = new DefineFont4();
      f4.hasFontData = data; f4.italic = false; f4.bold = true; f4.fontName = "F4";
      f4.data = new byte[]{1,2,3};
      v(f4);
    }

    // DefineBitsLossless formats 3/4/5
    for (int fmt : new int[]{3, 4, 5}) {
      DefineBitsLossless bl = new DefineBitsLossless(Tag.stagDefineBitsLossless);
      bl.format = fmt; bl.width = 2; bl.height = 2;
      bl.colorData = new int[]{0, 0x112233};
      bl.data = new byte[]{0,0,0,0};
      v(bl);
    }

    // DefineBitsJPEG3 with alpha
    DefineBitsJPEG3 j3 = new DefineBitsJPEG3();
    j3.data = new byte[]{(byte)0xff, (byte)0xd8, (byte)0xff, (byte)0xd9};
    j3.alphaData = new byte[]{1,2,3,4};
    v(j3);

    // CSMTextSettings (no reference)
    CSMTextSettings csm = new CSMTextSettings();
    csm.styleFlagsUseSaffron = 1; csm.gridFitType = 2; csm.thickness = 1; csm.sharpness = 2;
    v(csm);

    // DefineScalingGrid
    DefineScalingGrid sg = new DefineScalingGrid();
    sg.rect = new Rect(0, 100, 0, 100);
    v(sg);

    // RemoveObject / RemoveObject2
    RemoveObject ro = new RemoveObject(Tag.stagRemoveObject); ro.ref = ds; ro.depth = 1; v(ro);
    RemoveObject ro2 = new RemoveObject(Tag.stagRemoveObject2); ro2.depth = 2; v(ro2);

    // DefineFontAlignZones (DefineFont3 in dict with one glyph + one zone)
    DefineFont3 f3 = new DefineFont3();
    f3.glyphShapeTable = new flash.swf.types.Shape[]{ new flash.swf.types.Shape() };
    dict.add(f3);
    DefineFontAlignZones zones = new DefineFontAlignZones();
    zones.font = f3; zones.csmTableHint = 2;
    ZoneRecord zr = new ZoneRecord(); zr.numZoneData = 1; zr.zoneData = new long[]{1L}; zr.zoneMask = 1;
    zones.zoneTable = new ZoneRecord[]{ zr };
    v(zones);

    // DoInitAction (sprite in dict)
    DefineSprite sprite = new DefineSprite(); dict.add(sprite);
    DoInitAction dia = new DoInitAction();
    dia.sprite = sprite; dia.actionList = new ActionList();
    v(dia);

    // VideoFrame
    VideoFrame vf = new VideoFrame(); vf.stream = vs; vf.frameNum = 1; vf.videoData = new byte[]{1,2};
    v(vf);

    // PlaceObject (old style) and PlaceObject3 with clip actions + filter list + blend
    PlaceObject po = new PlaceObject(Tag.stagPlaceObject);
    po.ref = ds; po.depth = 1; po.matrix = new Matrix(); v(po);
    PlaceObject po3 = new PlaceObject(Tag.stagPlaceObject3);
    po3.flags = (1 << 7) | (1 << 1) | (1 << 2);   // clipAction | character | matrix
    po3.flags2 = (1 << 0) | (1 << 1);             // filterList | blendMode
    po3.depth = 2; po3.ref = ds; po3.matrix = new Matrix();
    po3.filters = new ArrayList<Filter>(); po3.blendMode = 1;
    ConvolutionFilter conv = new ConvolutionFilter();
    conv.matrixX = 3; conv.matrixY = 3; conv.divisor = 1.0f; conv.bias = 0.0f;
    conv.matrix = new float[9]; conv.color = 0; conv.flags = 0;
    po3.filters.add(conv);
    ClipActions ca = new ClipActions();
    ca.allEventFlags = ClipActionRecord.load | ClipActionRecord.enterFrame;
    ca.clipActionRecords = new ArrayList();
    ClipActionRecord car = new ClipActionRecord();
    car.eventFlags = ClipActionRecord.load; car.actionList = new ActionList();
    ca.clipActionRecords.add(car);
    po3.clipActions = ca;
    v(po3);

    // DefineButtonCxform (button in dict with CXForm)
    DefineButton btn = new DefineButton(Tag.stagDefineButton2); dict.add(btn);
    DefineButtonCxform bc = new DefineButtonCxform();
    bc.button = btn;
    bc.colorTransform = new CXForm();
    bc.colorTransform.hasMult = true; bc.colorTransform.hasAdd = true;
    v(bc);

    // Protect / SetTabIndex / DefineBitsLossless2 (alpha color map)
    GenericTag protect = new GenericTag(Tag.stagProtect);
    protect.data = new byte[]{0, 1, 2}; v(protect);
    v(new SetTabIndex(1, 2));
    DefineBitsLossless bl2 = new DefineBitsLossless(Tag.stagDefineBitsLossless2);
    bl2.format = 3; bl2.width = 2; bl2.height = 2;
    bl2.colorData = new int[]{0, 0x112233}; bl2.data = new byte[]{0,0,0,0};
    v(bl2);

    enc.setEncoderDictionary(dict);
    enc.finish();
    System.out.println("encoded " + enc.toByteArray().length + " bytes");
  }
}
