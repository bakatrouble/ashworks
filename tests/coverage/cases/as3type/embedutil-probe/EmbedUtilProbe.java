import flex2.compiler.as3.EmbedUtil;
import flex2.compiler.Transcoder;
import java.util.*;

public class EmbedUtilProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }
    public static void main(String[] args) {
        final Transcoder[] none = new Transcoder[0];
        call("getTranscoder-empty", () -> System.out.println("t=" + EmbedUtil.getTranscoder(none, "image/png")));
        call("format", () -> {
            Map<String, Object> attrs = new HashMap<String, Object>();
            attrs.put("source", "missing.png");
            attrs.put("mimeType", "image/png");
            attrs.put("scaleX", 1);
            System.out.println("fmt=" + EmbedUtil.formatTranscodeRequest(attrs));
        });
        call("transcode-url", () -> EmbedUtil.transcode(none, "missing.png",
                new HashMap<String, Object>(), 1, 1, false, null, null));
        call("transcode-unit", () -> EmbedUtil.transcode(none, null, null,
                "missing.png", new HashMap<String, Object>(), 1, 1, false));
        call("logException", () -> EmbedUtil.logTranscoderException(
                new flex2.compiler.TranscoderException(), "missing", 1, 1));
    }
}
