import java.util.ArrayList;

import flash.swf.RandomAccessBuffer;
import flash.swf.tags.ZoneRecord;
import flash.swf.types.ActionList;
import flash.swf.types.ClipActionRecord;
import flash.swf.types.ClipActions;
import flash.swf.types.KerningRecord;
import flash.swf.types.MorphFillStyle;
import flash.swf.types.MorphGradRecord;
import flash.swf.types.MorphLineStyle;

/** Cover residual SWF value-type equals/hasKeyPress and RandomAccessBuffer branches. */
public class SwfValuesProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    public static void main(String[] args) {
        // ---- ClipActionRecord ----
        ClipActionRecord r1 = new ClipActionRecord();
        r1.eventFlags = ClipActionRecord.keyPress | ClipActionRecord.load;
        r1.keyCode = 65;
        r1.actionList = new ActionList();
        ClipActionRecord r2 = new ClipActionRecord();
        r2.eventFlags = r1.eventFlags; r2.keyCode = 65;
        r2.actionList = new ActionList();
        ClipActionRecord r3 = new ClipActionRecord();
        r3.eventFlags = r1.eventFlags; r3.keyCode = 66; // null actionList, differing keyCode
        ClipActionRecord r4 = new ClipActionRecord();
        r4.eventFlags = r1.eventFlags; r4.keyCode = 65; // null actionList vs non-null
        t(() -> r1.equals(r2));
        t(() -> r1.equals(r1));
        t(() -> r3.equals(r4));
        t(() -> r1.equals(r3));
        t(() -> r1.equals(r4));
        t(() -> r1.equals(null));
        t(() -> r1.equals("x"));
        t(() -> r1.hasKeyPress());
        t(() -> new ClipActionRecord().hasKeyPress());

        // ---- ClipActions ----
        ClipActions ca1 = new ClipActions();
        ca1.allEventFlags = 0x0201;
        ca1.clipActionRecords = new ArrayList<Object>();
        ca1.clipActionRecords.add(r1);
        ClipActions ca2 = new ClipActions();
        ca2.allEventFlags = 0x0201;
        ca2.clipActionRecords = new ArrayList<Object>();
        ca2.clipActionRecords.add(r2);
        ClipActions ca3 = new ClipActions();
        ca3.allEventFlags = 0x0201; // null records list
        ClipActions ca4 = new ClipActions();
        ca4.allEventFlags = 0x9999;
        ca4.clipActionRecords = new ArrayList<Object>();
        t(() -> ca1.equals(ca2));
        t(() -> ca3.equals(new ClipActions()));
        t(() -> ca1.equals(ca3));
        t(() -> ca1.equals(ca4));
        t(() -> ca1.equals(null));
        t(() -> ca1.equals("x"));

        // ---- MorphLineStyle (fillType must be non-null to reach the tail) ----
        MorphLineStyle ml1 = new MorphLineStyle();
        ml1.startWidth = 10; ml1.endWidth = 20;
        ml1.startCapsStyle = 1; ml1.jointStyle = 2; ml1.hasFill = true;
        ml1.noHScale = true; ml1.pixelHinting = true; ml1.endCapsStyle = 1; ml1.miterLimit = 4;
        ml1.fillType = new MorphFillStyle();
        ml1.startColor = 0x112233; ml1.endColor = 0x445566;
        MorphLineStyle ml2 = new MorphLineStyle();
        ml2.startWidth = 10; ml2.endWidth = 20;
        ml2.startCapsStyle = 1; ml2.jointStyle = 2; ml2.hasFill = true;
        ml2.noHScale = true; ml2.pixelHinting = true; ml2.endCapsStyle = 1; ml2.miterLimit = 4;
        ml2.fillType = new MorphFillStyle();
        ml2.startColor = 0x112233; ml2.endColor = 0x445566;
        MorphLineStyle ml3 = new MorphLineStyle();
        ml3.startWidth = 99; // differs first, short-circuits
        ml3.fillType = new MorphFillStyle();
        t(() -> ml1.equals(ml2));
        t(() -> ml1.equals(ml3));
        t(() -> ml1.equals(null));
        t(() -> ml1.equals("x"));

        // ---- MorphGradRecord ----
        MorphGradRecord mg1 = new MorphGradRecord();
        mg1.startRatio = 10; mg1.endRatio = 200; mg1.startColor = 1; mg1.endColor = 2;
        MorphGradRecord mg2 = new MorphGradRecord();
        mg2.startRatio = 10; mg2.endRatio = 200; mg2.startColor = 1; mg2.endColor = 2;
        MorphGradRecord mg3 = new MorphGradRecord();
        mg3.startRatio = 10; mg3.endRatio = 201; mg3.startColor = 1; mg3.endColor = 2;
        t(() -> mg1.equals(mg2));
        t(() -> mg1.equals(mg3));
        t(() -> mg1.equals(null));
        t(() -> mg1.equals("x"));

        // ---- KerningRecord ----
        KerningRecord k1 = new KerningRecord();
        k1.code1 = 65; k1.code2 = 86; k1.adjustment = -12;
        KerningRecord k2 = new KerningRecord();
        k2.code1 = 65; k2.code2 = 86; k2.adjustment = -12;
        KerningRecord k3 = new KerningRecord();
        k3.code1 = 65; k3.code2 = 86; k3.adjustment = 0;
        t(() -> k1.equals(k2));
        t(() -> k1.equals(k3));
        t(() -> k1.equals(null));
        t(() -> k1.equals("x"));

        // ---- ZoneRecord (super.equals is Object identity) ----
        ZoneRecord z1 = new ZoneRecord();
        z1.numZoneData = 2; z1.zoneData = new long[] { 11L, 22L }; z1.zoneMask = 3;
        ZoneRecord z2 = new ZoneRecord();
        z2.numZoneData = 2; z2.zoneData = new long[] { 11L, 22L }; z2.zoneMask = 3;
        t(() -> z1.equals(z1));
        t(() -> z1.equals(z2));
        t(() -> z1.equals(null));

        // ---- RandomAccessBuffer ----
        RandomAccessBuffer def = new RandomAccessBuffer();
        RandomAccessBuffer sized = new RandomAccessBuffer(16);
        RandomAccessBuffer big = new RandomAccessBuffer(4096);
        t(() -> def.write(new byte[] { 1, 2, 3 }));
        t(() -> sized.write(new byte[] { 9, 8, 7, 6 }, 1, 2));
        // overlap branch: pos < count, partial overwrite + append remainder
        RandomAccessBuffer ov = new RandomAccessBuffer(64);
        ov.write(new byte[] { 'A', 'B', 'C', 'D' }, 0, 4);
        ov.setPos(1);
        ov.write(new byte[] { 'X', 'Y', 'Z', 'W' }, 0, 4);
        t(ov::getPos);
        t(ov::toByteArray);
        // pos > count branch: zero padding
        RandomAccessBuffer pad = new RandomAccessBuffer(64);
        pad.write(new byte[] { 1, 2 }, 0, 2);
        pad.setPos(6);
        pad.write(new byte[] { 7 }, 0, 1);
        t(pad::toByteArray);
        // toByteArray truncation: count := pos
        RandomAccessBuffer trunc = new RandomAccessBuffer(64);
        trunc.write(new byte[] { 'h', 'e', 'l', 'l', 'o' }, 0, 5);
        trunc.setPos(2);
        t(() -> trunc.toByteArray());
        t(trunc::getByteArray);
        t(() -> {
            RandomAccessBuffer b = new RandomAccessBuffer(32);
            b.write(65);
            b.write(new byte[] { 66, 67 }, 0, 2);
            b.setPos(0);
            byte[] out = new byte[2];
            b.readFully(out);
            b.reset();
            try { b.writeTo(new java.io.ByteArrayOutputStream()); } catch (java.io.IOException ignored) { }
            b.toByteArray();
        });
        t(big::getPos);

        System.out.println("SwfValuesProbe done");
    }
}
