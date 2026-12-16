import flash.swf.TagEncoder;
import flash.swf.tools.SwfxParser;

/** Core .swfx parse path exercised through the stock SwfxParser class. */
public class SwfxProbe {
    public static void main(String[] args) throws Exception {
        for (String path : args) {
            TagEncoder encoder = new TagEncoder();
            SwfxParser parser = new SwfxParser(encoder, new String[] {"."});
            boolean ok = parser.parse(path);
            System.out.println(path + " parse=" + ok);
            if (ok) {
                java.io.OutputStream out = new java.io.BufferedOutputStream(
                        new java.io.FileOutputStream(path.replaceAll("\\.swfx$", ".swf")));
                try { encoder.writeTo(out); } finally { out.close(); }
            }
        }
    }
}
