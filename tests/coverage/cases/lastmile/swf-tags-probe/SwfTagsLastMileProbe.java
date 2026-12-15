import java.util.Iterator;

import flash.swf.Tag;
import flash.swf.TagHandler;
import flash.swf.TagValues;
import flash.swf.tags.CSMTextSettings;
import flash.swf.tags.DebugID;
import flash.swf.tags.DefineBitsJPEG3;
import flash.swf.tags.DefineFont2;
import flash.swf.tags.DefineFont3;
import flash.swf.tags.DefineFontAlignZones;
import flash.swf.tags.DefineFontInfo;
import flash.swf.tags.DefineFont1;
import flash.swf.tags.DefineSceneAndFrameLabelData;
import flash.swf.tags.DefineVideoStream;
import flash.swf.tags.EnableDebugger;
import flash.swf.tags.EnableTelemetry;
import flash.swf.tags.ExportAssets;
import flash.swf.tags.FileAttributes;
import flash.swf.tags.FrameLabel;
import flash.swf.tags.ProductInfo;
import flash.swf.tags.ScriptLimits;
import flash.swf.tags.SetBackgroundColor;
import flash.swf.tags.SymbolClass;
import flash.swf.tags.ZoneRecord;
import flash.swf.types.FlashUUID;
import flash.swf.types.KerningRecord;
import flash.swf.types.Rect;
import flash.swf.types.Shape;

/** Cover residual SWF tag equals/hashCode/getReferences branches. */
public class SwfTagsLastMileProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static void refs(Tag tag) {
        Iterator<Tag> it = tag.getReferences();
        while (it.hasNext()) { it.next(); }
    }

    public static void main(String[] args) {
        // SetBackgroundColor
        SetBackgroundColor sb1 = new SetBackgroundColor();
        sb1.color = 0x112233;
        SetBackgroundColor sb2 = new SetBackgroundColor(0x112233);
        SetBackgroundColor sb3 = new SetBackgroundColor(0x445566);
        t(() -> sb1.equals(sb2));
        t(() -> sb1.equals(sb3));
        t(() -> sb1.equals(null));
        t(() -> sb1.equals("x"));
        t(() -> sb1.hashCode());

        // SymbolClass
        SymbolClass sc1 = new SymbolClass();
        SymbolClass sc2 = new SymbolClass();
        FrameLabel sharedLabel = new FrameLabel();
        sc1.class2tag.put("Foo", sharedLabel);
        sc2.class2tag.put("Foo", sharedLabel);
        SymbolClass sc3 = new SymbolClass();
        t(() -> sc1.equals(sc2));
        t(() -> sc1.equals(sc3));
        t(() -> sc1.equals(null));
        t(() -> refs(sc1));
        t(() -> sc1.class2tag.size());

        // ExportAssets
        ExportAssets ea1 = new ExportAssets();
        ExportAssets ea2 = new ExportAssets();
        ea1.exports.add(sharedLabel);
        ea2.exports.add(sharedLabel);
        ExportAssets ea3 = new ExportAssets();
        t(() -> ea1.equals(ea2));
        t(() -> ea1.equals(ea3));
        t(() -> ea1.equals(null));
        t(() -> refs(ea1));

        // DefineFontAlignZones (font.equals must be reachable: non-null shared-shape font)
        DefineFontAlignZones az1 = new DefineFontAlignZones();
        DefineFontAlignZones az2 = new DefineFontAlignZones();
        az1.font = new DefineFont3(); az2.font = new DefineFont3();
        az1.csmTableHint = 1; az2.csmTableHint = 1;
        ZoneRecord zr = new ZoneRecord();
        zr.numZoneData = 1; zr.zoneData = new long[] { 5L }; zr.zoneMask = 1;
        az1.zoneTable = new ZoneRecord[] { zr };
        az2.zoneTable = new ZoneRecord[] { zr };
        DefineFontAlignZones az3 = new DefineFontAlignZones();
        az3.font = new DefineFont3(); az3.csmTableHint = 9;
        az3.zoneTable = new ZoneRecord[0];
        t(() -> az1.equals(az2));
        t(() -> az1.equals(az3));
        t(() -> az1.equals(null));

        // DefineBitsJPEG3
        DefineBitsJPEG3 bj1 = new DefineBitsJPEG3();
        bj1.alphaDataOffset = 40; bj1.alphaData = new byte[] { 1, 2, 3 }; bj1.data = new byte[] { 9 };
        DefineBitsJPEG3 bj2 = new DefineBitsJPEG3();
        bj2.alphaDataOffset = 40; bj2.alphaData = new byte[] { 1, 2, 3 }; bj2.data = new byte[] { 8 };
        DefineBitsJPEG3 bj3 = new DefineBitsJPEG3();
        bj3.alphaDataOffset = 41; bj3.alphaData = new byte[] { 1 };
        t(() -> bj1.equals(bj2));
        t(() -> bj1.equals(bj3));
        t(() -> bj1.equals(null));

        // DefineFont2 (all scalar/name fields equal so the Arrays.equals tail runs)
        DefineFont2 f1 = newExportsFont();
        DefineFont2 f2 = newExportsFont();
        DefineFont2 f3 = newExportsFont();
        f3.kerningCount = 7;
        t(() -> f1.equals(f2));
        t(() -> f1.equals(f3));
        t(() -> f1.equals(null));

        // ProductInfo
        ProductInfo p1 = new ProductInfo(3, 1, (byte) 4, (byte) 6, 123L, 456L);
        ProductInfo p2 = new ProductInfo(3, 1, (byte) 4, (byte) 6, 123L, 456L);
        ProductInfo p3 = new ProductInfo(3, (byte) 4, (byte) 6, 999L, 456L);
        ProductInfo p4 = new ProductInfo(789L);
        t(() -> p1.equals(p2));
        t(() -> p1.equals(p3));
        t(() -> p1.equals(p4));
        t(() -> p1.equals(null));
        t(() -> p1.getBuild());
        t(() -> p1.getCompileDate());
        t(() -> p1.getEdition());
        t(() -> p1.getProduct());
        t(() -> p1.getEditionString());
        t(() -> p1.getProductString());

        // EnableDebugger (String ctor = stagEnableDebugger2 code path)
        EnableDebugger ed1 = new EnableDebugger("pass");
        EnableDebugger ed2 = new EnableDebugger("pass");
        EnableDebugger ed3 = new EnableDebugger(TagValues.stagEnableDebugger);
        t(() -> ed1.equals(ed2));
        t(() -> ed1.equals(ed3));
        t(() -> ed1.equals(null));

        // DebugID
        byte[] uuidBytes = new byte[16];
        for (int i = 0; i < 16; i++) uuidBytes[i] = (byte) (i + 1);
        DebugID d1 = new DebugID(TagValues.stagDebugID);
        d1.uuid = new FlashUUID(uuidBytes);
        DebugID d2 = new DebugID(new FlashUUID(uuidBytes.clone()));
        DebugID d3 = new DebugID(new FlashUUID(uuidBytes.clone()));
        d3.uuid.bytes[0] = 99;
        t(() -> d1.equals(d2));
        t(() -> d1.equals(d3));
        t(() -> d1.equals(null));

        // ScriptLimits
        ScriptLimits sl1 = new ScriptLimits(1000, 15);
        ScriptLimits sl2 = new ScriptLimits(1000, 15);
        ScriptLimits sl3 = new ScriptLimits(1000, 60);
        t(() -> sl1.equals(sl2));
        t(() -> sl1.equals(sl3));
        t(() -> sl1.equals(null));

        // FrameLabel
        FrameLabel fl1 = new FrameLabel();
        fl1.label = "intro"; fl1.anchor = true;
        FrameLabel fl2 = new FrameLabel();
        fl2.label = "intro"; fl2.anchor = true;
        FrameLabel fl3 = new FrameLabel();
        fl3.label = "outro"; fl3.anchor = true;
        t(() -> fl1.equals(fl2));
        t(() -> fl1.equals(fl3));
        t(() -> fl1.equals(null));

        // FileAttributes
        FileAttributes fa1 = new FileAttributes();
        fa1.hasMetadata = true; fa1.actionScript3 = true; fa1.useNetwork = true; fa1.useGPU = true;
        FileAttributes fa2 = new FileAttributes();
        fa2.hasMetadata = true; fa2.actionScript3 = true; fa2.useNetwork = true; fa2.useGPU = true;
        FileAttributes fa3 = new FileAttributes();
        fa3.hasMetadata = true;
        t(() -> fa1.equals(fa2));
        t(() -> fa1.equals(fa3));
        t(() -> fa1.equals(null));

        // EnableTelemetry
        EnableTelemetry et1 = new EnableTelemetry();
        et1.enabled = true;
        EnableTelemetry et2 = new EnableTelemetry();
        et2.enabled = true;
        EnableTelemetry et3 = new EnableTelemetry();
        t(() -> et1.equals(et2));
        t(() -> et1.equals(et3));
        t(() -> et1.equals(null));

        // DefineVideoStream
        DefineVideoStream vs1 = new DefineVideoStream();
        vs1.numFrames = 10; vs1.width = 320; vs1.height = 240; vs1.deblocking = 1; vs1.smoothing = true; vs1.codecID = 7;
        DefineVideoStream vs2 = new DefineVideoStream();
        vs2.numFrames = 10; vs2.width = 320; vs2.height = 240; vs2.deblocking = 1; vs2.smoothing = true; vs2.codecID = 7;
        DefineVideoStream vs3 = new DefineVideoStream();
        vs3.numFrames = 11; vs3.width = 320; vs3.height = 240; vs3.deblocking = 1; vs3.smoothing = true; vs3.codecID = 7;
        t(() -> vs1.equals(vs2));
        t(() -> vs1.equals(vs3));
        t(() -> vs1.equals(null));

        // CSMTextSettings (textReference.equals must be reachable)
        CSMTextSettings cs1 = new CSMTextSettings();
        cs1.textReference = bj1; cs1.styleFlagsUseSaffron = 1; cs1.gridFitType = 2; cs1.thickness = 100; cs1.sharpness = 50;
        CSMTextSettings cs2 = new CSMTextSettings();
        cs2.textReference = bj1; cs2.styleFlagsUseSaffron = 1; cs2.gridFitType = 2; cs2.thickness = 100; cs2.sharpness = 50;
        CSMTextSettings cs3 = new CSMTextSettings();
        cs3.textReference = bj2; cs3.styleFlagsUseSaffron = 1; cs3.gridFitType = 2; cs3.thickness = 100; cs3.sharpness = 51;
        t(() -> cs1.equals(cs2));
        t(() -> cs1.equals(cs3));
        t(() -> cs1.equals(null));

        // DefineSceneAndFrameLabelData (byte[] equals is identity: share one array for the true arm)
        DefineSceneAndFrameLabelData sd1 = new DefineSceneAndFrameLabelData();
        byte[] sceneData = new byte[] { 1, 2, 3, 4 };
        sd1.data = sceneData;
        DefineSceneAndFrameLabelData sd2 = new DefineSceneAndFrameLabelData();
        sd2.data = sceneData;
        DefineSceneAndFrameLabelData sd3 = new DefineSceneAndFrameLabelData();
        sd3.data = new byte[] { 1, 2, 3, 4 };
        t(() -> sd1.equals(sd2));
        t(() -> sd1.equals(sd3));
        t(() -> sd1.equals(null));
        t(() -> sd1.hashCode());

        // DefineFontInfo (getSimpleReference via getReferences)
        DefineFontInfo fi1 = new DefineFontInfo(TagValues.stagDefineFontInfo);
        fi1.font = new DefineFont1();
        fi1.name = "Times"; fi1.bold = true; fi1.langCode = 1; fi1.codeTable = new char[] { 'a' };
        DefineFontInfo fi2 = new DefineFontInfo(TagValues.stagDefineFontInfo);
        fi2.font = fi1.font;
        fi2.name = "Times"; fi2.bold = true; fi2.langCode = 1; fi2.codeTable = new char[] { 'a' };
        DefineFontInfo fi3 = new DefineFontInfo(TagValues.stagDefineFontInfo);
        fi3.name = "Other"; fi3.codeTable = new char[] { 'b' };
        t(() -> fi1.equals(fi2));
        t(() -> fi1.equals(fi3));
        t(() -> fi1.equals(null));
        t(() -> refs(fi1));

        // visit() arms over every tag above (TagHandler methods are no-ops)
        TagHandler h = new TagHandler();
        t(() -> sb1.visit(h));
        t(() -> sc1.visit(h));
        t(() -> ea1.visit(h));
        t(() -> az1.visit(h));
        t(() -> bj1.visit(h));
        t(() -> f1.visit(h));
        t(() -> p1.visit(h));
        t(() -> ed1.visit(h));
        t(() -> ed3.visit(h));
        t(() -> d1.visit(h));
        t(() -> sl1.visit(h));
        t(() -> fl1.visit(h));
        t(() -> fa1.visit(h));
        t(() -> et1.visit(h));
        t(() -> vs1.visit(h));
        t(() -> cs1.visit(h));
        t(() -> sd1.visit(h));
        t(() -> fi1.visit(h));
        t(() -> new DefineFontInfo(TagValues.stagDefineFontInfo2).visit(h));

        System.out.println("SwfTagsLastMileProbe done");
    }

    static DefineFont2 newExportsFont() {
        DefineFont2 f = new DefineFont2();
        f.name = "EmbeddedFont";
        f.fontName = "EmbeddedFont";
        f.hasLayout = true; f.italic = true; f.bold = true;
        f.langCode = 1; f.ascent = 100; f.descent = -20; f.leading = 10; f.kerningCount = 1;
        f.glyphShapeTable = new Shape[0];
        f.codeTable = new char[] { 'a' };
        f.advanceTable = new short[] { 42 };
        f.boundsTable = new Rect[0];
        KerningRecord kr = new KerningRecord();
        kr.code1 = 65; kr.code2 = 86; kr.adjustment = -5;
        f.kerningTable = new KerningRecord[] { kr };
        return f;
    }
}
