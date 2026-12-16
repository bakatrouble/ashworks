import flash.util.SwfImageUtils;
import java.io.*;
import java.util.*;

/** Drive SwfImageUtils.JPEG split/validate/write over a crafted multi-marker JPEG. */
public class JpegProbe {
    private static void addMarker(ByteArrayOutputStream o, int code, int... payload) {
        o.write(0xff); o.write(code);
        int len = payload.length + 2;
        o.write((len >> 8) & 0xff); o.write(len & 0xff);
        for (int p : payload) o.write(p & 0xff);
    }
    private static byte[] jpeg() {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        o.write(0xff); o.write(0xd8);                                  // SOI
        addMarker(o, 0xdb, 0x00, 0x01);                                 // DQT
        addMarker(o, 0xc0, 0x08, 0x00, 0x20, 0x00, 0x20, 0x03,        // SOF0: 32x32
                  0x01, 0x11, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01);
        addMarker(o, 0xc4, 0x00, 0x02);                                 // DHT
        addMarker(o, 0xda, 0x01, 0x00, 0x00, 0x3f, 0x00, 0xd2, 0x8a);  // SOS
        o.write(0x11); o.write(0x22); o.write(0xff); o.write(0x00);    // scan + stuffing
        o.write(0x33);
        o.write(0xff); o.write(0xd9);                                  // EOI
        return o.toByteArray();
    }
    public static void main(String[] args) throws Exception {
        byte[] j = jpeg();
        SwfImageUtils.JPEG split = new SwfImageUtils.JPEG(j, true);
        if (!split.validate()) throw new IllegalStateException("split validate failed");
        if (split.getWidth() != 32 || split.getHeight() != 32)
            throw new IllegalStateException("dimensions");
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        split.write(out);
        if (out.size() == 0) throw new IllegalStateException("no output");

        // non-split JPEG
        SwfImageUtils.JPEG plain = new SwfImageUtils.JPEG(j, false);
        plain.validate();
        plain.write(new ByteArrayOutputStream());

        // table + data constructor
        SwfImageUtils.JPEG fromTable = new SwfImageUtils.JPEG(split.table, split.data);
        fromTable.validate();

        // invalid / degenerate inputs drive reset() and early-exit branches
        try { new SwfImageUtils.JPEG(new byte[]{1, 2, 3}, false).validate(); } catch (Throwable ignored) { }
        try { new SwfImageUtils.JPEG(new byte[]{1, 2, 3}, true); } catch (Throwable ignored) { }
        try { new SwfImageUtils.JPEG(new byte[0], false).validate(); } catch (Throwable ignored) { }
        try { new SwfImageUtils.JPEG(null, split.data).validate(); } catch (Throwable ignored) { }
        SwfImageUtils.jpegDebugSegments(j);

        for (int code : new int[]{0xc0, 0xc4, 0xcc, 0xcf, 0xd0, 0xdb, 0x00})
            SwfImageUtils.JPEG.markerIsSOF((byte) code);

        System.out.println("JpegProbe done: jpeg=" + j.length + " table=" + split.table.length
                           + " data=" + split.data.length);
    }
}
