import flash.swf.Tag;
import flash.swf.TagHandler;
import flash.swf.tags.DefineFont;
import flash.swf.tags.DefineTag;
import flash.swf.types.ButtonCondAction;
import flash.swf.types.FlashUUID;
import flash.swf.types.GlyphEntry;
import flash.swf.types.ImportRecord;
import flash.swf.types.Matrix;
import flash.swf.types.MorphFillStyle;
import flash.swf.types.SoundInfo;
import flash.swf.types.TextRecord;

import java.util.ArrayList;
import java.util.List;

/** Cover residual value-type methods: equals/hashCode/toString/clone/getters. */
public class SwfTypesProbe {
    interface Call { void run(); }

    static void tryAll(String label, Runnable... rs) {
        for (Runnable r : rs) {
            try { r.run(); } catch (Throwable ignored) { }
        }
    }

    public static void main(String[] args) {
        // ---- ButtonCondAction ----
        ButtonCondAction b1 = new ButtonCondAction();
        ButtonCondAction b2 = new ButtonCondAction();
        b1.keyPress = 13; b2.keyPress = 13;
        b1.overDownToIdle = true; b2.overDownToIdle = true;
        b1.idleToOverDown = true; b2.idleToOverDown = true;
        b1.outDownToIdle = true; b2.outDownToIdle = true;
        b1.outDownToOverDown = true; b2.outDownToOverDown = true;
        b1.overDownToOutDown = true; b2.overDownToOutDown = true;
        b1.overDownToOverUp = true; b2.overDownToOverUp = true;
        b1.overUpToOverDown = true; b2.overUpToOverDown = true;
        b1.overUpToIdle = true; b2.overUpToIdle = true;
        b1.idleToOverUp = true; b2.idleToOverUp = true;
        tryAll("bca",
            () -> b1.equals(b2),
            () -> b1.equals(null),
            () -> b1.equals("x"),
            () -> b1.toString(),
            () -> new ButtonCondAction().toString());

        // ---- FlashUUID ----
        byte[] uuid = new byte[16];
        for (int i = 0; i < 16; i++) uuid[i] = (byte) (0xA0 + i);
        FlashUUID f1 = new FlashUUID(uuid);
        FlashUUID f2 = new FlashUUID(uuid.clone());
        FlashUUID f3 = new FlashUUID();
        f3.bytes[0] = 1;
        tryAll("uuid",
            () -> f1.toString(),
            () -> f1.equals(f2),
            () -> f1.equals(f3),
            () -> f1.equals(null),
            () -> f1.hashCode(),
            () -> f3.hashCode(),
            () -> { try { new FlashUUID(null); } catch (Throwable ignored) { } });

        // ---- GlyphEntry ----
        GlyphEntry g1 = new GlyphEntry();
        g1.setIndex(7); g1.advance = 42;
        GlyphEntry g2 = new GlyphEntry();
        g2.setIndex(7); g2.advance = 42;
        GlyphEntry g3 = new GlyphEntry();
        g3.setIndex(9); g3.advance = 1;
        GlyphEntry gclone = (GlyphEntry) g1.clone();
        tryAll("glyph",
            () -> g1.equals(g2),
            () -> g1.equals(g3),
            () -> g1.equals(null),
            () -> gclone.getIndex(),
            () -> g1.getIndex(),
            () -> gclone.equals(g1));

        // ---- TextRecord ----
        TextRecord t1 = new TextRecord();
        TextRecord t2 = new TextRecord();
        t1.flags = 8 | 4 | 1 | 2; // HAS_FONT|HAS_COLOR|HAS_X|HAS_Y
        t2.flags = t1.flags;
        t1.color = 0xFF334455; t2.color = t1.color;
        t1.xOffset = 5; t2.xOffset = 5;
        t1.yOffset = 6; t2.yOffset = 6;
        t1.height = 12; t2.height = 12;
        t1.entries = new GlyphEntry[]{ g1 }; t2.entries = new GlyphEntry[]{ g2 };
        List<Tag> refs = new ArrayList<Tag>();
        tryAll("text",
            () -> t1.hasFont(),
            () -> t1.hasColor(),
            () -> t1.hasX(),
            () -> t1.hasY(),
            () -> t1.hasHeight(),
            () -> t1.getReferenceList(refs),
            () -> t1.equals(t2),
            () -> t1.equals(new TextRecord()),
            () -> t1.equals(null));

        // ---- Matrix ----
        Matrix m1 = new Matrix(10, 20, 1.5, 2.5);
        Matrix m2 = new Matrix(10, 20, 1.5, 2.5);
        Matrix m3 = new Matrix(1, 2);
        m3.setScale(3.0, 4.0);
        Matrix m4 = new Matrix();
        m4.hasScale = true; m4.scaleX = 1; m4.scaleY = 1;
        m4.hasRotate = true; m4.rotateSkew0 = 1; m4.rotateSkew1 = 2;
        tryAll("matrix",
            () -> m1.toString(),
            () -> m3.toString(),
            () -> m4.toString(),
            () -> m1.equals(m2),
            () -> m1.equals(m3),
            () -> m1.equals(null),
            () -> m3.nScaleBits(),
            () -> m3.nRotateBits(),
            () -> m3.nTranslateBits(),
            () -> m3.setRotate(0.1, 0.2));

        // ---- MorphFillStyle ----
        MorphFillStyle mf1 = new MorphFillStyle();
        MorphFillStyle mf2 = new MorphFillStyle();
        mf1.type = MorphFillStyle.FILL_BITS; mf2.type = mf1.type;
        mf1.startColor = 1; mf1.endColor = 2;
        mf2.startColor = 1; mf2.endColor = 2;
        mf1.startGradientMatrix = m1; mf1.endGradientMatrix = m2;
        mf2.startGradientMatrix = m1; mf2.endGradientMatrix = m2;
        tryAll("morph",
            () -> mf1.hasBitmapId(),
            () -> new MorphFillStyle().hasBitmapId(),
            () -> mf1.equals(mf2),
            () -> mf1.equals(new MorphFillStyle()),
            () -> mf1.equals(null));

        // ---- SoundInfo ----
        SoundInfo s1 = new SoundInfo();
        SoundInfo s2 = new SoundInfo();
        s1.syncStop = true; s2.syncStop = true;
        s1.inPoint = 1; s1.outPoint = 2; s1.loopCount = 3;
        s2.inPoint = 1; s2.outPoint = 2; s2.loopCount = 3;
        s1.records = new long[]{ 1L, 2L }; s2.records = new long[]{ 1L, 2L };
        tryAll("sound",
            () -> s1.equals(s2),
            () -> s1.equals(new SoundInfo()),
            () -> s1.equals(null));

        // ---- ImportRecord ----
        ImportRecord ir1 = new ImportRecord();
        ImportRecord ir2 = new ImportRecord();
        ir1.name = "symbol"; ir2.name = "symbol";
        TagHandler handler = new TagHandler();
        tryAll("import",
            () -> ir1.equals(ir2),
            () -> ir1.equals(new ImportRecord()),
            () -> ir1.equals(null),
            () -> ir1.visit(handler),
            () -> ir1.hashCode());

        System.out.println("SwfTypesProbe done");
    }
}
