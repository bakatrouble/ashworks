import flash.graphics.images.ImageUtil;
import flash.util.AbstractCache;
import flash.util.FieldFormat;
import flash.util.Trace;

import java.awt.Image;
import java.awt.image.PixelGrabber;
import java.util.Base64;
import java.util.HashMap;
import java.util.Map;

/** Cover residual flash.util / graphics.image helpers. */
public class UtilProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    static class ProbeCache extends AbstractCache {
        final Map<Object, Object> map = new HashMap<Object, Object>();
        public Object get(Object key) {
            if (!map.containsKey(key)) map.put(key, fetch(key));
            return map.get(key);
        }
        public void remove(Object key) { map.remove(key); }
        public void put(Object key, Object value) { map.put(key, value); }
        public void setSize(int size) { }
        public void clear() { map.clear(); }
    }

    public static void main(String[] args) {
        // Trace's <clinit> reads these properties on first active use; set them
        // before the class is touched to enter the timestamp/caller/stack arms.
        System.setProperty("trace.timeStamp", "1");
        System.setProperty("trace.timeStampMs", "1");
        System.setProperty("trace.timeStampMsRel", "1");
        System.setProperty("trace.caller", "1");
        System.setProperty("trace.stackLines", "3");

        // FieldFormat: alignment / padding / hex / leading-zero branches
        StringBuilder sb = new StringBuilder();
        for (String chars : new String[]{"abc", "x", "longer"})
            for (int align : new int[]{-1, 0, 1})
                t(() -> FieldFormat.format(new StringBuilder(), chars, 8, align, '[', ']'));
        t(() -> FieldFormat.format(sb, "a", 0, 1, ' ', ' '));
        for (long v : new long[]{0L, 7L, 15L, 255L, 4096L, -1L})
            for (boolean lz : new boolean[]{true, false}) {
                t(() -> FieldFormat.formatLong(new StringBuilder(), v, 6, lz));
                t(() -> FieldFormat.formatLongToHex(new StringBuilder(), v, 6, lz));
            }
        t(() -> FieldFormat.formatLongToHex(new StringBuilder(), 0xFFL, 4));
        t(() -> FieldFormat.formatLong(new StringBuilder(), 1L, 4));

        // Trace.trace / resetRel across all enabled branches
        t(() -> Trace.trace("longtail trace"));
        t(() -> Trace.trace(""));
        t(Trace::resetRel);

        // AbstractCache.fetch / fetchSerial
        ProbeCache cache = new ProbeCache();
        t(() -> cache.get("k"));
        t(() -> cache.get("k"));
        t(() -> cache.put("v", 1));
        t(() -> cache.get("v"));
        t(() -> cache.remove("v"));
        t(() -> cache.setSize(2));
        t(() -> cache.clear());

        // ImageUtil.getImage / getPixelGrabber: valid 1x1 PNG and invalid bytes
        byte[] png = Base64.getDecoder().decode(
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==");
        t(() -> {
            Image img = ImageUtil.getImage(png);
            PixelGrabber pg = ImageUtil.getPixelGrabber(img, "png");
            try { pg.grabPixels(); } catch (InterruptedException ie) { }
        });
        t(() -> ImageUtil.getImage(new byte[]{1, 2, 3}));
        t(() -> ImageUtil.getPixelGrabber(null, "null"));

        System.out.println("UtilProbe done");
    }
}
